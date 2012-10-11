/* gzappend -- command to append to a gzip file

  Copyright (C) 2003, 2012 Mark Adler, all rights reserved
  version 1.2, 11 Oct 2012

  This software is provided 'as-is', without any express or implied
  warranty.  In no event will the author be held liable for any damages
  arising from the use of this software.

  Permission is granted to anyone to use this software for any purpose,
  including commercial applications, and to alter it and redistribute it
  freely, subject to the following restrictions:

  1. The origin of this software must not be misrepresented; you must not
     claim that you wrote the original software. If you use this software
     in a product, an acknowledgment in the product documentation would be
     appreciated but is not required.
  2. Altered source versions must be plainly marked as such, and must not be
     misrepresented as being the original software.
  3. This notice may not be removed or altered from any source distribution.

  Mark Adler    madler@alumni.caltech.edu
 */

/*
 * Change history:
 *
 * 1.0  19 Oct 2003     - First version
 * 1.1   4 Nov 2003     - Expand and clarify some comments and notes
 *                      - Add version and copyright to help
 *                      - Send help to stdout instead of stderr
 *                      - Add some preemptive typecasts
 *                      - Add L to constants in lseek() calls
 *                      - Remove some debugging information in error messages
 *                      - Use new data_type definition for zlib 1.2.1
 *                      - Simplfy and unify file operations
 *                      - Finish off gzip file in gztack()
 *                      - Use deflatePrime() instead of adding empty blocks
 *                      - Keep gzip file clean on appended file read errors
 *                      - Use in-place rotate instead of auxiliary buffer
 *                        (Why you ask?  Because it was fun to write!)
 * 1.2  11 Oct 2012     - Fix for proper z_const usage
 *                      - Check for input buffer malloc failure
 */

/*
   gzappend takes a gzip file and appends to it, compressing files from the
   command line or data from stdin.  The gzip file is written to directly, to
   avoid copying that file, in case it's large.  Note that this results in the
   unfriendly behavior that if gzappend fails, the gzip file is corrupted.

   This program was written to illustrate the use of the new Z_BLOCK option of
   zlib 1.2.x's inflate() function.  This option returns from inflate() at each
   block boundary to facilitate locating and modifying the last block bit at
   the start of the final deflate block.  Also whether using Z_BLOCK or not,
   another required feature of zlib 1.2.x is that inflate() now provides the
   number of unusued bits in the last input byte used.  gzappend will not work
   with versions of zlib earlier than 1.2.1.

   gzappend first decompresses the gzip file internally, discarding all but
   the last 32K of uncompressed data, and noting the location of the last block
   bit and the number of unused bits in the last byte of the compressed data.
   The gzip trailer containing the CRC-32 and length of the uncompressed data
   is verified.  This trailer will be later overwritten.

   Then the last block bit is cleared by seeking back in the file and rewriting
   the byte that contains it.  Seeking forward, the last byte of the compressed
   data is saved along with the number of unused bits to initialize deflate.

   A deflate process is initialized, using the last 32K of the uncompressed
   data from the gzip file to initialize the dictionary.  If the total
   uncompressed data was less than 32K, then all of it is used to initialize
   the dictionary.  The deflate output bit buffer is also initialized with the
   last bits from the original deflate stream.  From here on, the data to
   append is simply compressed using deflate, and written to the gzip file.
   When that is complete, the new CRC-32 and uncompressed length are written
   as the trailer of the gzip file.
 */

use std::ffi::{OsStr, OsString, c_int, c_uint, c_ulong};
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write, stdin};
use std::process::exit;
use z::zlib::*;

const LGCHUNK: c_int = 14;
const CHUNK: c_uint = 1 << LGCHUNK;
const DSIZE: c_uint = 32768;

/* print an error message and terminate with extreme prejudice */
fn bye(msg1: impl AsRef<OsStr>, msg2: impl AsRef<OsStr>) -> ! {
    eprintln!("gzappend error: {}{}", msg1.as_ref().to_string_lossy(), msg2.as_ref().to_string_lossy());
    exit(1);
}

/* return the greatest common divisor of a and b using Euclid's algorithm,
   modified to be fast when one argument much greater than the other, and
   coded to avoid unnecessary swapping */
fn gcd(mut a: c_uint, mut b: c_uint) -> c_uint {
    let mut c: c_uint;

    while a != 0 && b != 0 {
        if a > b {
            c = b;
            while a - c >= c {
                c <<= 1;
            }
            a -= c;
        } else {
            c = a;
            while b - c >= c {
                c <<= 1;
            }
            b -= c;
        }
    }
    a + b
}

/* rotate list[0..len-1] left by rot positions, in place */
fn rotate(list: &mut [u8], mut rot: c_uint) {
    let len = list.len() as c_uint;
    let tmp: u8;
    let mut cycles: c_uint;
    let (mut start, last, mut to, mut from): (usize, usize, usize, usize);

    /* normalize rot and handle degenerate cases */
    if len < 2 {
        return;
    }
    if rot >= len {
        rot %= len;
    }
    if rot == 0 {
        return;
    }

    /* pointer to last entry in list */
    last = len as usize - 1;

    /* do simple left shift by one */
    if rot == 1 {
        tmp = list[0];
        list.copy_within(1.., 0);
        list[last] = tmp;
        return;
    }

    /* do simple right shift by one */
    if rot == len - 1 {
        tmp = list[last];
        list.copy_within(..last, 1);
        list[0] = tmp;
        return;
    }

    /* otherwise do rotate as a set of cycles in place */
    cycles = gcd(len, rot); /* number of cycles */
    loop {
        from = cycles as usize; /* start index is arbitrary */
        start = from;
        let tmp = list[from]; /* save entry to be overwritten */
        loop {
            to = from; /* next step in cycle */
            from += rot as usize; /* go right rot positions */
            if from > last {
                from -= len as usize; /* (pointer better not wrap) */
            }
            if from == start {
                break; /* all but one shifted */
            }
            list[to] = list[from]; /* shift left */
        }
        list[to] = tmp; /* complete the circle */
        cycles -= 1;
        if cycles == 0 {
            break;
        }
    }
}

/* structure for gzip file read operations */
struct file<'a> {
    fd: File,        /* file descriptor */
    size: c_int,     /* 1 << size is bytes in buf */
    left: c_uint,    /* bytes available at next */
    buf: Vec<u8>,    /* buffer */
    next: usize,     /* next byte in buffer */
    name: &'a OsStr, /* file name for error messages */
}

/* reload buffer */
fn readin(r#in: &mut file) -> c_int {
    let len: usize;

    len = match r#in.fd.read(&mut r#in.buf[..1 << r#in.size]) {
        Ok(len) => len,
        Err(_) => bye("error reading ", r#in.name),
    };
    r#in.left = len as c_uint;
    r#in.next = 0;
    len as c_int
}

/* read from file in, exit if end-of-file */
fn readmore(r#in: &mut file) -> c_int {
    if readin(r#in) == 0 {
        bye("unexpected end of ", r#in.name);
    }
    0
}

fn read1(r#in: &mut file) -> u8 {
    if r#in.left == 0 {
        readmore(r#in);
    }
    r#in.left -= 1;
    r#in.next += 1;
    r#in.buf[r#in.next - 1]
}

/* skip over n bytes of in */
fn skip(r#in: &mut file, mut n: c_uint) {
    let bypass: c_uint;

    if n > r#in.left {
        n -= r#in.left;
        bypass = n & !((1 << r#in.size) - 1);
        if bypass != 0 {
            if r#in.fd.seek(SeekFrom::Current(bypass as i64)).is_err() {
                bye("seeking ", r#in.name);
            }
            n -= bypass;
        }
        readmore(r#in);
        if n > r#in.left {
            bye("unexpected end of ", r#in.name);
        }
    }
    r#in.left -= n;
    r#in.next += n as usize;
}

/* read a four-byte unsigned integer, little-endian, from in */
fn read4(r#in: &mut file) -> c_ulong {
    let mut val: c_ulong;

    val = read1(r#in) as c_ulong;
    val += (read1(r#in) as c_ulong) << 8;
    val += (read1(r#in) as c_ulong) << 16;
    val += (read1(r#in) as c_ulong) << 24;
    val
}

/* skip over gzip header */
fn gzheader(r#in: &mut file) {
    let flags: u8;
    let mut n: c_uint;

    if read1(r#in) != 31 || read1(r#in) != 139 {
        bye(r#in.name, " not a gzip file");
    }
    if read1(r#in) != 8 {
        bye("unknown compression method in", r#in.name);
    }
    flags = read1(r#in);
    if flags & 0xe0 != 0 {
        bye("unknown header flags set in", r#in.name);
    }
    skip(r#in, 6);
    if flags & 4 != 0 {
        n = read1(r#in) as c_uint;
        n += (read1(r#in) as c_uint) << 8;
        skip(r#in, n);
    }
    if flags & 8 != 0 {
        while read1(r#in) != 0 {}
    }
    if flags & 16 != 0 {
        while read1(r#in) != 0 {}
    }
    if flags & 2 != 0 {
        skip(r#in, 2);
    }
}

fn position(fd: &mut File) -> i64 {
    fd.stream_position().map_or(-1, |at| at as i64)
}

/* decompress gzip file "name", return strm with a deflate stream ready to
   continue compression of the data in the gzip file, and return a file
   descriptor pointing to where to write the compressed data -- the deflate
   stream is initialized to compress using level "level" */
unsafe fn gzscan(name: &OsStr, strm: &mut z_stream, level: c_int) -> File {
    let mut ret: c_int;
    let (mut lastbit, mut left, mut full): (c_int, c_int, bool);
    let mut have: c_uint;
    let (mut crc, tot): (c_ulong, c_ulong);
    let mut window: Vec<u8>;
    let (mut lastoff, mut end): (i64, i64);
    let mut gz: file;

    /* open gzip file */
    gz = file {
        fd: match OpenOptions::new().read(true).write(true).open(name) {
            Ok(fd) => fd,
            Err(_) => bye("cannot open ", name),
        },
        size: LGCHUNK,
        left: 0,
        buf: vec![0; CHUNK as usize],
        next: 0,
        name,
    };

    /* skip gzip header */
    gzheader(&mut gz);

    /* prepare to decompress */
    window = vec![0; DSIZE as usize];
    strm.zalloc = None;
    strm.zfree = None;
    strm.opaque = std::ptr::null_mut();
    ret = inflateInit2(strm, -15);
    if ret != Z_OK {
        bye("out of memory", " or library mismatch");
    }

    /* decompress the deflate stream, saving append information */
    lastbit = 0;
    lastoff = position(&mut gz.fd) - gz.left as i64;
    left = 0;
    strm.avail_in = gz.left;
    strm.next_in = gz.buf.as_mut_ptr().add(gz.next);
    crc = crc32(0, std::ptr::null(), 0);
    have = 0;
    full = false;
    loop {
        /* if needed, get more input */
        if strm.avail_in == 0 {
            readmore(&mut gz);
            strm.avail_in = gz.left;
            strm.next_in = gz.buf.as_mut_ptr().add(gz.next);
        }

        /* set up output to next available section of sliding window */
        strm.avail_out = DSIZE - have;
        strm.next_out = window.as_mut_ptr().add(have as usize);

        /* inflate and check for errors */
        ret = inflate(strm, Z_BLOCK);
        if ret == Z_STREAM_ERROR {
            bye("internal stream error!", "");
        }
        if ret == Z_MEM_ERROR {
            bye("out of memory", "");
        }
        if ret == Z_DATA_ERROR {
            bye("invalid compressed data--format violated in", name);
        }

        /* update crc and sliding window pointer */
        crc = crc32(crc, window.as_ptr().add(have as usize), DSIZE - have - strm.avail_out);
        if strm.avail_out != 0 {
            have = DSIZE - strm.avail_out;
        } else {
            have = 0;
            full = true;
        }

        /* process end of block */
        if strm.data_type & 128 != 0 {
            if strm.data_type & 64 != 0 {
                left = strm.data_type & 0x1f;
            } else {
                lastbit = strm.data_type & 0x1f;
                lastoff = position(&mut gz.fd) - strm.avail_in as i64;
            }
        }
        if ret == Z_STREAM_END {
            break;
        }
    }
    inflateEnd(strm);
    gz.left = strm.avail_in;
    gz.next = strm.next_in.offset_from(gz.buf.as_ptr()) as usize;

    /* save the location of the end of the compressed data */
    end = position(&mut gz.fd) - gz.left as i64;

    /* check gzip trailer and save total for deflate */
    if crc != read4(&mut gz) {
        bye("invalid compressed data--crc mismatch in ", name);
    }
    tot = strm.total_out;
    if (tot & 0xffffffff) != read4(&mut gz) {
        bye("invalid compressed data--length mismatch in", name);
    }

    /* if not at end of file, warn */
    if gz.left != 0 || readin(&mut gz) != 0 {
        eprintln!("gzappend warning: junk at end of gzip file overwritten");
    }

    /* clear last block bit */
    let _ = gz.fd.seek(SeekFrom::Start((lastoff - (lastbit != 0) as i64) as u64));
    if !matches!(gz.fd.read(&mut gz.buf[..1]), Ok(1)) {
        bye("reading after seek on ", name);
    }
    gz.buf[0] ^= 1 << ((8 - lastbit) & 7);
    let _ = gz.fd.seek(SeekFrom::Current(-1));
    if !matches!(gz.fd.write(&gz.buf[..1]), Ok(1)) {
        bye("writing after seek to ", name);
    }

    /* if window wrapped, build dictionary from window by rotating */
    if full {
        rotate(&mut window, have);
        have = DSIZE;
    }

    /* set up deflate stream with window, crc, total_in, and leftover bits */
    ret = deflateInit2(strm, level, Z_DEFLATED, -15, 8, Z_DEFAULT_STRATEGY);
    if ret != Z_OK {
        bye("out of memory", "");
    }
    deflateSetDictionary(strm, window.as_ptr(), have);
    strm.adler = crc;
    strm.total_in = tot;
    if left != 0 {
        end -= 1;
        let _ = gz.fd.seek(SeekFrom::Start(end as u64));
        if !matches!(gz.fd.read(&mut gz.buf[..1]), Ok(1)) {
            bye("reading after seek on ", name);
        }
        deflatePrime(strm, 8 - left, gz.buf[0] as c_int);
    }
    let _ = gz.fd.seek(SeekFrom::Start(end as u64));

    /* clean up and return */
    gz.fd
}

/* append file "name" to gzip file gd using deflate stream strm -- if last
   is true, then finish off the deflate stream at the end */
unsafe fn gztack(name: Option<&OsStr>, gd: &mut File, strm: &mut z_stream, last: bool) {
    let mut fd: Option<Box<dyn Read>>;
    let mut len: usize;
    let mut ret: c_int;
    let mut left: usize;
    let mut r#in: Vec<u8>;
    let mut out: Vec<u8>;

    /* open file to compress and append */
    fd = Some(Box::new(stdin().lock()));
    if let Some(name) = name {
        fd = match File::open(name) {
            Ok(fd) => Some(Box::new(fd)),
            Err(_) => {
                eprintln!("gzappend warning: {} not found, skipping ...", name.to_string_lossy());
                None
            }
        };
    }

    /* allocate buffers */
    r#in = vec![0; CHUNK as usize];
    out = vec![0; CHUNK as usize];

    /* compress input file and append to gzip file */
    loop {
        /* get more input */
        len = match fd.as_mut().map_or(Err(ErrorKind::InvalidInput.into()), |fd| fd.read(&mut r#in)) {
            Ok(len) => len,
            Err(_) => {
                eprintln!("gzappend warning: error reading {}, skipping rest ...",
                          name.unwrap_or(OsStr::new("(null)")).to_string_lossy());
                0
            }
        };
        strm.avail_in = len as c_uint;
        strm.next_in = r#in.as_mut_ptr();
        if len != 0 {
            strm.adler = crc32(strm.adler, r#in.as_ptr(), len as c_uint);
        }

        /* compress and write all available output */
        loop {
            strm.avail_out = CHUNK;
            strm.next_out = out.as_mut_ptr();
            ret = deflate(strm, if last && len == 0 { Z_FINISH } else { Z_NO_FLUSH });
            left = (CHUNK - strm.avail_out) as usize;
            while left != 0 {
                let end = (CHUNK - strm.avail_out) as usize;
                len = match gd.write(&out[end - left..end]) {
                    Ok(len) => len,
                    Err(_) => bye("writing gzip file", ""),
                };
                left -= len;
            }
            if !(strm.avail_out == 0 && ret != Z_STREAM_END) {
                break;
            }
        }
        if len == 0 {
            break;
        }
    }

    /* write trailer after last entry */
    if last {
        deflateEnd(strm);
        out[..4].copy_from_slice(&(strm.adler as u32).to_le_bytes());
        out[4..8].copy_from_slice(&(strm.total_in as u32).to_le_bytes());
        len = 8;
        loop {
            len -= match gd.write(&out[8 - len..8]) {
                Ok(n) => n,
                Err(_) => bye("writing gzip file", ""),
            };
            if len == 0 {
                break;
            }
        }
    }
}

/* process the compression level option if present, scan the gzip file, and
   append the specified files, or append the data from stdin if no other file
   names are provided on the command line -- the gzip file must be writable
   and seekable */
fn main() {
    let mut level: c_int;
    let mut gd: File;

    /* ignore command name */
    let mut argv = std::env::args_os().skip(1).peekable();

    /* provide usage if no arguments */
    let Some(mut arg): Option<OsString> = argv.next() else {
        println!("gzappend 1.2 (11 Oct 2012) Copyright (C) 2003, 2012 Mark Adler");
        println!("usage: gzappend [-level] file.gz [ addthis [ andthis ... ]]");
        return;
    };

    /* set compression level */
    level = Z_DEFAULT_COMPRESSION;
    if arg.as_encoded_bytes().first() == Some(&b'-') {
        let option = arg.as_encoded_bytes();
        if option.len() != 2 || !option[1].is_ascii_digit() {
            bye("invalid compression level", "");
        }
        level = (option[1] - b'0') as c_int;
        arg = match argv.next() {
            Some(arg) => arg,
            None => bye("no gzip file name after options", ""),
        };
    }

    unsafe {
        let mut strm: z_stream = std::mem::zeroed();

        /* prepare to append to gzip file */
        gd = gzscan(&arg, &mut strm, level);

        /* append files on command line, or from stdin if none */
        if argv.peek().is_none() {
            gztack(None, &mut gd, &mut strm, true);
        } else {
            while let Some(arg) = argv.next() {
                gztack(Some(&arg), &mut gd, &mut strm, argv.peek().is_none());
            }
        }
    }
}
