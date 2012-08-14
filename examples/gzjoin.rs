/* gzjoin -- command to join gzip files into one gzip file

  Copyright (C) 2004, 2005, 2012 Mark Adler, all rights reserved
  version 1.2, 14 Aug 2012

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
 * 1.0  11 Dec 2004     - First version
 * 1.1  12 Jun 2005     - Changed ssize_t to long for portability
 * 1.2  14 Aug 2012     - Clean up for z_const usage
 */

/*
   gzjoin takes one or more gzip files on the command line and writes out a
   single gzip file that will uncompress to the concatenation of the
   uncompressed data from the individual gzip files.  gzjoin does this without
   having to recompress any of the data and without having to calculate a new
   crc32 for the concatenated uncompressed data.  gzjoin does however have to
   decompress all of the input data in order to find the bits in the compressed
   data that need to be modified to concatenate the streams.

   gzjoin does not do an integrity check on the input gzip files other than
   checking the gzip header and decompressing the compressed data.  They are
   otherwise assumed to be complete and correct.

   Each joint between gzip files removes at least 18 bytes of previous trailer
   and subsequent header, and inserts an average of about three bytes to the
   compressed data in order to connect the streams.  The output gzip file
   has a minimal ten-byte gzip header with no file name or modification time.

   This program was written to illustrate the use of the Z_BLOCK option of
   inflate() and the crc32_combine() function.  gzjoin will not compile with
   versions of zlib earlier than 1.2.3.
 */

use std::ffi::{OsStr, c_int, c_uint, c_ulong};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write, stdout};
use std::process::exit;
use z::zlib::*;

/* exit with an error (return a value to allow use in an expression) */
fn bail(why1: impl AsRef<OsStr>, why2: impl AsRef<OsStr>) -> ! {
    eprintln!("gzjoin error: {}{}, output incomplete",
              why1.as_ref().to_string_lossy(), why2.as_ref().to_string_lossy());
    exit(1);
}

/* -- simple buffered file input with access to the buffer -- */

const CHUNK: c_uint = 32768; /* must be a power of two and fit in unsigned */

/* bin buffered input file type */
struct bin<'a> {
    name: &'a OsStr, /* name of file for error messages */
    fd: File,        /* file descriptor */
    left: c_uint,    /* bytes remaining at next */
    next: *mut u8,   /* next byte to read */
    buf: Vec<u8>,    /* allocated buffer of length CHUNK */
}

/* open a buffered file for input, return a pointer to type bin, or NULL on
   failure */
fn bopen(name: &OsStr) -> Option<bin<'_>> {
    let mut buf = vec![0; CHUNK as usize];
    let fd = File::open(name).ok()?;

    Some(bin { name, fd, left: 0, next: buf.as_mut_ptr(), buf })
}

/* load buffer from file, return -1 on read error, 0 or 1 on success, with
   1 indicating that end-of-file was reached */
fn bload(r#in: &mut bin) -> c_int {
    let mut len: usize;

    if r#in.left != 0 {
        return 0;
    }
    r#in.next = r#in.buf.as_mut_ptr();
    loop {
        len = match r#in.fd.read(&mut r#in.buf[r#in.left as usize..]) {
            Ok(len) => len,
            Err(_) => return -1,
        };
        r#in.left += len as c_uint;
        if !(len != 0 && r#in.left < CHUNK) {
            break;
        }
    }
    if len == 0 { 1 } else { 0 }
}

/* get a byte from the file, bail if end of file */
unsafe fn bget(r#in: &mut bin) -> u8 {
    if r#in.left == 0 {
        bload(r#in);
    }
    if r#in.left == 0 {
        bail("unexpected end of file on ", r#in.name);
    }
    r#in.left -= 1;
    r#in.next = r#in.next.add(1);
    *r#in.next.sub(1)
}

/* get a four-byte little-endian unsigned integer from file */
unsafe fn bget4(r#in: &mut bin) -> c_ulong {
    let mut val: c_ulong;

    val = bget(r#in) as c_ulong;
    val += (bget(r#in) as c_ulong) << 8;
    val += (bget(r#in) as c_ulong) << 16;
    val += (bget(r#in) as c_ulong) << 24;
    val
}

/* skip bytes in file */
unsafe fn bskip(r#in: &mut bin, mut skip: c_uint) {
    /* easy case -- skip bytes in buffer */
    if skip <= r#in.left {
        r#in.left -= skip;
        r#in.next = r#in.next.add(skip as usize);
        return;
    }

    /* skip what's in buffer, discard buffer contents */
    skip -= r#in.left;
    r#in.left = 0;

    /* seek past multiples of CHUNK bytes */
    if skip > CHUNK {
        let left: c_uint;

        left = skip & (CHUNK - 1);
        if left == 0 {
            /* exact number of chunks: seek all the way minus one byte to check
               for end-of-file with a read */
            let _ = r#in.fd.seek(SeekFrom::Current(skip as i64 - 1));
            if !matches!(r#in.fd.read(&mut r#in.buf[..1]), Ok(1)) {
                bail("unexpected end of file on ", r#in.name);
            }
            return;
        }

        /* skip the integral chunks, update skip with remainder */
        let _ = r#in.fd.seek(SeekFrom::Current((skip - left) as i64));
        skip = left;
    }

    /* read more input and skip remainder */
    bload(r#in);
    if skip > r#in.left {
        bail("unexpected end of file on ", r#in.name);
    }
    r#in.left -= skip;
    r#in.next = r#in.next.add(skip as usize);
}

/* -- end of buffered input functions -- */

/* skip the gzip header from file in */
unsafe fn gzhead(r#in: &mut bin) {
    let flags: u8;

    /* verify gzip magic header and compression method */
    if bget(r#in) != 0x1f || bget(r#in) != 0x8b || bget(r#in) != 8 {
        bail(r#in.name, " is not a valid gzip file");
    }

    /* get and verify flags */
    flags = bget(r#in);
    if (flags & 0xe0) != 0 {
        bail("unknown reserved bits set in ", r#in.name);
    }

    /* skip modification time, extra flags, and os */
    bskip(r#in, 6);

    /* skip extra field if present */
    if flags & 4 != 0 {
        let mut len: c_uint;

        len = bget(r#in) as c_uint;
        len += (bget(r#in) as c_uint) << 8;
        bskip(r#in, len);
    }

    /* skip file name if present */
    if flags & 8 != 0 {
        while bget(r#in) != 0 {}
    }

    /* skip comment if present */
    if flags & 16 != 0 {
        while bget(r#in) != 0 {}
    }

    /* skip header crc if present */
    if flags & 2 != 0 {
        bskip(r#in, 2);
    }
}

fn putc(c: c_int, out: &mut impl Write) {
    let _ = out.write_all(&[c as u8]);
}

unsafe fn fwrite(ptr: *const u8, len: usize, out: &mut impl Write) {
    let _ = out.write_all(std::slice::from_raw_parts(ptr, len));
}

/* write a four-byte little-endian unsigned integer to out */
fn put4(val: c_ulong, out: &mut impl Write) {
    let _ = out.write_all(&(val as u32).to_le_bytes());
}

/* Load up zlib stream from buffered input, bail if end of file */
fn zpull(strm: &mut z_stream, r#in: &mut bin) {
    if r#in.left == 0 {
        bload(r#in);
    }
    if r#in.left == 0 {
        bail("unexpected end of file on ", r#in.name);
    }
    strm.avail_in = r#in.left;
    strm.next_in = r#in.next;
}

/* Write header for gzip file to out and initialize trailer. */
unsafe fn gzinit(crc: &mut c_ulong, tot: &mut c_ulong, out: &mut impl Write) {
    let _ = out.write_all(b"\x1f\x8b\x08\0\0\0\0\0\0\xff");
    *crc = crc32(0, std::ptr::null(), 0);
    *tot = 0;
}

/* Copy the compressed data from name, zeroing the last block bit of the last
   block if clr is true, and adding empty blocks as needed to get to a byte
   boundary.  If clr is false, then the last block becomes the last block of
   the output, and the gzip trailer is written.  crc and tot maintains the
   crc and length (modulo 2^32) of the output for the trailer.  The resulting
   gzip file is written to out.  gzinit() must be called before the first call
   of gzcopy() to write the gzip header and to initialize crc and tot. */
unsafe fn gzcopy(name: &OsStr, clr: bool, crc: &mut c_ulong, tot: &mut c_ulong, out: &mut impl Write) {
    let mut ret: c_int;         /* return value from zlib functions */
    let mut pos: c_int;         /* where the "last block" bit is in byte */
    let mut last: c_int;        /* true if processing the last block */
    let mut r#in: bin;          /* buffered input file */
    let mut start: *mut u8;     /* start of compressed data in buffer */
    let mut junk: Vec<u8>;      /* buffer for uncompressed data -- discarded */
    let mut len: z_off_t;       /* length of uncompressed data (support > 4 GB) */
    let mut strm: z_stream = std::mem::zeroed(); /* zlib inflate stream */

    /* open gzip file and skip header */
    r#in = match bopen(name) {
        Some(r#in) => r#in,
        None => bail("could not open ", name),
    };
    gzhead(&mut r#in);

    /* allocate buffer for uncompressed data and initialize raw inflate
       stream */
    junk = vec![0; CHUNK as usize];
    strm.zalloc = None;
    strm.zfree = None;
    strm.opaque = std::ptr::null_mut();
    strm.avail_in = 0;
    strm.next_in = std::ptr::null_mut();
    ret = inflateInit2(&mut strm, -15);
    if ret != Z_OK {
        bail("out of memory", "");
    }

    /* inflate and copy compressed data, clear last-block bit if requested */
    len = 0;
    zpull(&mut strm, &mut r#in);
    start = strm.next_in;
    last = (*start & 1) as c_int;
    if last != 0 && clr {
        *start &= !1;
    }
    strm.avail_out = 0;
    loop {
        /* if input used and output done, write used input and get more */
        if strm.avail_in == 0 && strm.avail_out != 0 {
            fwrite(start, strm.next_in.offset_from(start) as usize, out);
            start = r#in.buf.as_mut_ptr();
            r#in.left = 0;
            zpull(&mut strm, &mut r#in);
        }

        /* decompress -- return early when end-of-block reached */
        strm.avail_out = CHUNK;
        strm.next_out = junk.as_mut_ptr();
        ret = inflate(&mut strm, Z_BLOCK);
        match ret {
            Z_MEM_ERROR => bail("out of memory", ""),
            Z_DATA_ERROR => bail("invalid compressed data in ", r#in.name),
            _ => {}
        }

        /* update length of uncompressed data */
        len += (CHUNK - strm.avail_out) as z_off_t;

        /* check for block boundary (only get this when block copied out) */
        if strm.data_type & 128 != 0 {
            /* if that was the last block, then done */
            if last != 0 {
                break;
            }

            /* number of unused bits in last byte */
            pos = strm.data_type & 7;

            /* find the next last-block bit */
            if pos != 0 {
                /* next last-block bit is in last used byte */
                pos = 0x100 >> pos;
                last = *strm.next_in.sub(1) as c_int & pos;
                if last != 0 && clr {
                    *strm.next_in.sub(1) &= !pos as u8;
                }
            } else {
                /* next last-block bit is in next unused byte */
                if strm.avail_in == 0 {
                    /* don't have that byte yet -- get it */
                    fwrite(start, strm.next_in.offset_from(start) as usize, out);
                    start = r#in.buf.as_mut_ptr();
                    r#in.left = 0;
                    zpull(&mut strm, &mut r#in);
                }
                last = (*strm.next_in & 1) as c_int;
                if last != 0 && clr {
                    *strm.next_in &= !1;
                }
            }
        }
    }

    /* update buffer with unused input */
    r#in.left = strm.avail_in;
    r#in.next = strm.next_in;

    /* copy used input, write empty blocks to get to byte boundary */
    pos = strm.data_type & 7;
    fwrite(start, r#in.next.offset_from(start) as usize - 1, out);
    last = *r#in.next.sub(1) as c_int;
    if pos == 0 || !clr {
        /* already at byte boundary, or last file: write last byte */
        putc(last, out);
    } else {
        /* append empty blocks to last byte */
        last &= (0x100 >> pos) - 1; /* assure unused bits are zero */
        if pos & 1 != 0 {
            /* odd -- append an empty stored block */
            putc(last, out);
            if pos == 1 {
                putc(0, out); /* two more bits in block header */
            }
            let _ = out.write_all(b"\0\0\xff\xff");
        } else {
            /* even -- append 1, 2, or 3 empty fixed blocks */
            if pos == 6 {
                putc(last | 8, out);
                last = 0;
            }
            if pos >= 4 {
                putc(last | 0x20, out);
                last = 0;
            }
            putc(last | 0x80, out);
            putc(0, out);
        }
    }

    /* update crc and tot */
    *crc = crc32_combine(*crc, bget4(&mut r#in), len);
    *tot = tot.wrapping_add(len as c_ulong);

    /* clean up */
    inflateEnd(&mut strm);

    /* write trailer if this is the last gzip file */
    if !clr {
        put4(*crc, out);
        put4(*tot, out);
    }
}

/* join the gzip files on the command line, write result to stdout */
fn main() {
    let mut crc: c_ulong = 0; /* running crc and total uncompressed length */
    let mut tot: c_ulong = 0;

    /* skip command name */
    let mut argv = std::env::args_os().skip(1).peekable();

    /* show usage if no arguments */
    if argv.peek().is_none() {
        eprintln!("gzjoin usage: gzjoin f1.gz [f2.gz [f3.gz ...]] > fjoin.gz");
        return;
    }

    /* join gzip files on command line and write to stdout */
    unsafe {
        gzinit(&mut crc, &mut tot, &mut stdout());
        while let Some(arg) = argv.next() {
            gzcopy(&arg, argv.peek().is_some(), &mut crc, &mut tot, &mut stdout());
        }
    }
}
