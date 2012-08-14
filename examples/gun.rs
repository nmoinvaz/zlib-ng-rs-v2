/* gun.rs -- simple gunzip to give an example of the use of inflateBack()
 * Copyright (C) 2003, 2005, 2008, 2010, 2012 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
   Version 1.7  12 August 2012  Mark Adler */

/* Version history:
   1.0  16 Feb 2003  First version for testing of inflateBack()
   1.1  21 Feb 2005  Decompress concatenated gzip streams
                     Remove use of "this" variable (C++ keyword)
                     Fix return value for in()
                     Improve allocation failure checking
                     Add typecasting for void * structures
                     Add -h option for command version and usage
                     Add a bunch of comments
   1.2  20 Mar 2005  Add Unix compress (LZW) decompression
                     Copy file attributes from input file to output file
   1.3  12 Jun 2005  Add casts for error messages [Oberhumer]
   1.4   8 Dec 2006  LZW decompression speed improvements
   1.5   9 Feb 2008  Avoid warning in latest version of gcc
   1.6  17 Jan 2010  Avoid signed/unsigned comparison warnings
   1.7  12 Aug 2012  Update for z_const usage in zlib 1.2.8
 */

/*
   gun [ -t ] [ name ... ]

   decompresses the data in the named gzip files.  If no arguments are given,
   gun will decompress from stdin to stdout.  The names must end in .gz, -gz,
   .z, -z, _z, or .Z.  The uncompressed data will be written to a file name
   with the suffix stripped.  On success, the original file is deleted.  On
   failure, the output file is deleted.  For most failures, the command will
   continue to process the remaining names on the command line.  A memory
   allocation failure will abort the command.  If -t is specified, then the
   listed files or stdin will be tested as gzip files for integrity (without
   checking for a proper suffix), no output will be written, and no files
   will be deleted.

   Like gzip, gun allows concatenated gzip streams and will decompress them,
   writing all of the uncompressed data to the output.  Unlike gzip, gun allows
   an empty file on input, and will produce no error writing an empty output
   file.

   gun will also decompress files made by Unix compress, which uses LZW
   compression.  These files are automatically detected by virtue of their
   magic header bytes.  Since the end of Unix compress stream is marked by the
   end-of-file, they cannot be concantenated.  If a Unix compress stream is
   encountered in an input file, it is the last stream in that file.

   Like gunzip and uncompress, the file attributes of the orignal compressed
   file are maintained in the final uncompressed file, to the extent that the
   user permissions allow it.

   On my Mac OS X PowerPC G4, gun is almost twice as fast as gunzip (version
   1.2.4) is on the same file, when gun is linked with zlib 1.2.2.  Also the
   LZW decompression provided by gun is about twice as fast as the standard
   Unix uncompress command.
 */

/* external functions and related types and constants */

use std::ffi::{CStr, OsStr, OsString, c_char, c_int, c_uint, c_ulong, c_ushort, c_void};
use std::fs::{File, FileTimes, OpenOptions, metadata, remove_file, set_permissions};
use std::io::{ErrorKind, Read, Write};
use std::mem::ManuallyDrop;
use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd};
use std::os::unix::fs::{MetadataExt, chown};
use std::process::exit;
use std::ptr::{null, null_mut};
use z::zlib::*;

unsafe extern "C" {
    fn strerror(errnum: c_int) -> *const c_char;
}

/* buffer constants */
const SIZE: usize = 32768;  /* input and output buffer sizes */
const PIECE: usize = 16384; /* limits i/o chunks for 16-bit int case */

/* borrow a file descriptor without closing it */
unsafe fn file(fd: c_int) -> ManuallyDrop<File> {
    ManuallyDrop::new(File::from_raw_fd(fd))
}

/* number of the last i/o error, or 0 */
static mut errno: c_int = 0;

unsafe fn failed(err: std::io::Error) {
    errno = err.raw_os_error().unwrap_or(0);
}

/* structure for infback() to pass to input function in() -- it maintains the
   input file and a buffer of size SIZE */
struct ind {
    infile: c_int,
    inbuf: *mut u8,
}

/* Load input buffer, assumed to be empty, and return bytes loaded and a
   pointer to them.  read() is called until the buffer is full, or until it
   returns end-of-file or error.  Return 0 on error. */
unsafe extern "C" fn r#in(in_desc: *mut c_void, buf: *mut *mut u8) -> c_uint {
    let mut ret: usize;
    let mut len: usize;
    let mut next: *mut u8;
    let me = in_desc as *mut ind;

    next = (*me).inbuf;
    *buf = next;
    len = 0;
    loop {
        ret = PIECE;
        if ret > SIZE - len {
            ret = SIZE - len;
        }
        ret = match file((*me).infile).read(std::slice::from_raw_parts_mut(next, ret)) {
            Ok(ret) => ret,
            Err(err) => {
                failed(err);
                len = 0;
                break;
            }
        };
        next = next.add(ret);
        len += ret;
        if !(ret != 0 && len < SIZE) {
            break;
        }
    }
    len as c_uint
}

/* structure for infback() to pass to output function out() -- it maintains the
   output file, a running CRC-32 check on the output and the total number of
   bytes output, both for checking against the gzip trailer.  (The length in
   the gzip trailer is stored modulo 2^32, so it's ok if a long is 32 bits and
   the output is greater than 4 GB.) */
struct outd {
    outfile: c_int,
    check: bool, /* true if checking crc and total */
    crc: c_ulong,
    total: c_ulong,
}

/* Write output buffer and update the CRC-32 and total bytes written.  write()
   is called until all of the output is written or an error is encountered.
   On success out() returns 0.  For a write failure, out() returns 1.  If the
   output file descriptor is -1, then nothing is written.
 */
unsafe extern "C" fn out(out_desc: *mut c_void, mut buf: *mut u8, mut len: c_uint) -> c_int {
    let mut ret: usize;
    let me = out_desc as *mut outd;

    if (*me).check {
        (*me).crc = crc32((*me).crc, buf, len);
        (*me).total = (*me).total.wrapping_add(len as c_ulong);
    }
    if (*me).outfile != -1 {
        loop {
            ret = PIECE;
            if ret > len as usize {
                ret = len as usize;
            }
            ret = match file((*me).outfile).write(std::slice::from_raw_parts(buf, ret)) {
                Ok(ret) => ret,
                Err(err) => {
                    failed(err);
                    return 1;
                }
            };
            buf = buf.add(ret);
            len -= ret as c_uint;
            if len == 0 {
                break;
            }
        }
    }
    0
}

/* next input byte macro for use inside lunpipe() and gunpipe() */
macro_rules! NEXT {
    ($have:ident, $next:ident, $last:ident, $indp:expr) => {{
        if $have == 0 {
            $have = r#in($indp as *mut c_void, &mut $next);
        }
        $last = if $have != 0 {
            $have -= 1;
            $next = $next.add(1);
            *$next.sub(1) as c_int
        } else {
            -1
        };
        $last
    }};
}

/* memory for gunpipe() and lunpipe() --
   the first 256 entries of prefix[] and suffix[] are never used, could
   have offset the index, but it's faster to waste the memory */
static mut inbuf: [u8; SIZE] = [0; SIZE];         /* input buffer */
static mut outbuf: [u8; SIZE] = [0; SIZE];        /* output buffer */
static mut prefix: [c_ushort; 65536] = [0; 65536]; /* index to LZW prefix string */
static mut suffix: [u8; 65536] = [0; 65536];      /* one-character LZW suffix */
static mut r#match: [u8; 65280 + 2] = [0; 65280 + 2]; /* buffer for reversed match or gzip
                                                         32K sliding window */

/* throw out what's left in the current bits byte buffer (this is a vestigial
   aspect of the compressed data format derived from an implementation that
   made use of a special VAX machine instruction!) */
macro_rules! FLUSHCODE {
    ($chunk:ident, $left:ident, $rem:ident, $have:ident, $next:ident, $last:ident, $indp:expr) => {
        loop {
            $left = 0;
            $rem = 0;
            if $chunk > $have {
                $chunk -= $have;
                $have = 0;
                if NEXT!($have, $next, $last, $indp) == -1 {
                    break;
                }
                $chunk -= 1;
                if $chunk > $have {
                    $chunk = 0;
                    $have = 0;
                    break;
                }
            }
            $have -= $chunk;
            $next = $next.add($chunk as usize);
            $chunk = 0;
            break;
        }
    };
}

/* Decompress a compress (LZW) file from indp to outfile.  The compress magic
   header (two bytes) has already been read and verified.  There are have bytes
   of buffered input at next.  strm is used for passing error information back
   to gunpipe().

   lunpipe() will return Z_OK on success, Z_BUF_ERROR for an unexpected end of
   file, read error, or write error (a write error indicated by strm->next_in
   not equal to Z_NULL), or Z_DATA_ERROR for invalid input.
 */
unsafe fn lunpipe(mut have: c_uint, mut next: *mut u8, indp: *mut ind,
                  outfile: c_int, strm: *mut z_stream) -> c_int {
    let mut last: c_int;     /* last byte read by NEXT(), or -1 if EOF */
    let mut chunk: c_uint;   /* bytes left in current chunk */
    let mut left: c_int;     /* bits left in rem */
    let mut rem: c_uint;     /* unused bits from input */
    let mut bits: c_int;     /* current bits per code */
    let mut code: c_uint;    /* code, table traversal index */
    let mut mask: c_uint;    /* mask for current bits codes */
    let mut max: c_int;      /* maximum bits per code for this stream */
    let mut flags: c_uint;   /* compress flags, then block compress flag */
    let mut end: c_uint;     /* last valid entry in prefix/suffix tables */
    let mut temp: c_uint;    /* current code */
    let mut prev: c_uint;    /* previous code */
    let mut r#final: c_uint; /* last character written for previous code */
    let mut stack: usize;    /* next position for reversed string */
    let mut outcnt: usize;   /* bytes in output buffer */
    let mut outd: outd;      /* output structure */
    let mut p: *mut u8;

    /* set up output */
    outd = outd { outfile, check: false, crc: 0, total: 0 };

    /* process remainder of compress header -- a flags byte */
    flags = NEXT!(have, next, last, indp) as c_uint;
    if last == -1 {
        return Z_BUF_ERROR;
    }
    if flags & 0x60 != 0 {
        (*strm).msg = c"unknown lzw flags set".as_ptr().cast_mut();
        return Z_DATA_ERROR;
    }
    max = (flags & 0x1f) as c_int;
    if max < 9 || max > 16 {
        (*strm).msg = c"lzw bits out of range".as_ptr().cast_mut();
        return Z_DATA_ERROR;
    }
    if max == 9 { /* 9 doesn't really mean 9 */
        max = 10;
    }
    flags &= 0x80; /* true if block compress */

    /* clear table */
    bits = 9;
    mask = 0x1ff;
    end = if flags != 0 { 256 } else { 255 };

    /* set up: get first 9-bit code, which is the first decompressed byte, but
       don't create a table entry until the next code */
    if NEXT!(have, next, last, indp) == -1 { /* no compressed data is ok */
        return Z_OK;
    }
    prev = last as c_uint; /* low 8 bits of code */
    r#final = prev;
    if NEXT!(have, next, last, indp) == -1 { /* missing a bit */
        return Z_BUF_ERROR;
    }
    if last & 1 != 0 { /* code must be < 256 */
        (*strm).msg = c"invalid lzw code".as_ptr().cast_mut();
        return Z_DATA_ERROR;
    }
    rem = last as c_uint >> 1; /* remaining 7 bits */
    left = 7;
    chunk = bits as c_uint - 2; /* 7 bytes left in this chunk */
    outbuf[0] = r#final as u8; /* write first decompressed byte */
    outcnt = 1;

    /* decode codes */
    stack = 0;
    loop {
        /* if the table will be full after this, increment the code size */
        if end >= mask && bits < max {
            FLUSHCODE!(chunk, left, rem, have, next, last, indp);
            bits += 1;
            mask <<= 1;
            mask += 1;
        }

        /* get a code of length bits */
        if chunk == 0 { /* decrement chunk modulo bits */
            chunk = bits as c_uint;
        }
        code = rem; /* low bits of code */
        if NEXT!(have, next, last, indp) == -1 { /* EOF is end of compressed data */
            /* write remaining buffered output */
            if outcnt != 0 && out(&raw mut outd as *mut c_void, &raw mut outbuf as *mut u8, outcnt as c_uint) != 0 {
                (*strm).next_in = &raw mut outbuf as *mut u8; /* signal write error */
                return Z_BUF_ERROR;
            }
            return Z_OK;
        }
        code += (last as c_uint) << left; /* middle (or high) bits of code */
        left += 8;
        chunk = chunk.wrapping_sub(1);
        if bits > left { /* need more bits */
            if NEXT!(have, next, last, indp) == -1 { /* can't end in middle of code */
                return Z_BUF_ERROR;
            }
            code += (last as c_uint) << left; /* high bits of code */
            left += 8;
            chunk = chunk.wrapping_sub(1);
        }
        code &= mask; /* mask to current code length */
        left -= bits; /* number of unused bits */
        rem = last as c_uint >> (8 - left); /* unused bits from last byte */

        /* process clear code (256) */
        if code == 256 && flags != 0 {
            FLUSHCODE!(chunk, left, rem, have, next, last, indp);
            bits = 9; /* initialize bits and mask */
            mask = 0x1ff;
            end = 255; /* empty table */
            continue; /* get next code */
        }

        /* special code to reuse last match */
        temp = code; /* save the current code */
        if code > end {
            /* Be picky on the allowed code here, and make sure that the code
                           we drop through (prev) will be a valid index so that random
                           input does not cause an exception.  The code != end + 1 check is
                           empirically derived, and not checked in the original uncompress
                           code.  If this ever causes a problem, that check could be safely
                           removed.  Leaving this check in greatly improves gun's ability
                           to detect random or corrupted input after a compress header.
                           In any case, the prev > end check must be retained. */
            if code != end + 1 || prev > end {
                (*strm).msg = c"invalid lzw code".as_ptr().cast_mut();
                return Z_DATA_ERROR;
            }
            r#match[stack] = r#final as u8;
            stack += 1;
            code = prev;
        }

        /* walk through linked list to generate output in reverse order */
        p = (&raw mut r#match as *mut u8).add(stack);
        while code >= 256 {
            *p = suffix[code as usize];
            p = p.add(1);
            code = prefix[code as usize] as c_uint;
        }
        stack = p.offset_from(&raw const r#match as *const u8) as usize;
        r#match[stack] = code as u8;
        stack += 1;
        r#final = code;

        /* link new table entry */
        if end < mask {
            end += 1;
            prefix[end as usize] = prev as c_ushort;
            suffix[end as usize] = r#final as u8;
        }

        /* set previous code for next iteration */
        prev = temp;

        /* write output in forward order */
        while stack > SIZE - outcnt {
            while outcnt < SIZE {
                stack -= 1;
                outbuf[outcnt] = r#match[stack];
                outcnt += 1;
            }
            if out(&raw mut outd as *mut c_void, &raw mut outbuf as *mut u8, outcnt as c_uint) != 0 {
                (*strm).next_in = &raw mut outbuf as *mut u8; /* signal write error */
                return Z_BUF_ERROR;
            }
            outcnt = 0;
        }
        p = (&raw mut r#match as *mut u8).add(stack);
        loop {
            p = p.sub(1);
            outbuf[outcnt] = *p;
            outcnt += 1;
            if p <= &raw mut r#match as *mut u8 {
                break;
            }
        }
        stack = 0;

        /* loop for next code with final and prev as the last match, rem and
           left provide the first 0..7 bits of the next code, end is the last
           valid table entry */
    }
}

/* Decompress a gzip file from infile to outfile.  strm is assumed to have been
   successfully initialized with inflateBackInit().  The input file may consist
   of a series of gzip streams, in which case all of them will be decompressed
   to the output file.  If outfile is -1, then the gzip stream(s) integrity is
   checked and nothing is written.

   The return value is a zlib error code: Z_MEM_ERROR if out of memory,
   Z_DATA_ERROR if the header or the compressed data is invalid, or if the
   trailer CRC-32 check or length doesn't match, Z_BUF_ERROR if the input ends
   prematurely or a write error occurs, or Z_ERRNO if junk (not a another gzip
   stream) follows a valid gzip stream.
 */
unsafe fn gunpipe(strm: *mut z_stream, infile: c_int, outfile: c_int) -> c_int {
    let mut ret: c_int;
    let mut first: bool;
    let mut last: c_int;
    let (mut have, mut flags, mut len): (c_uint, c_uint, c_uint);
    let mut next: *mut u8 = null_mut();
    let mut ind: ind;
    let indp: *mut ind;
    let mut outd: outd;

    /* setup input buffer */
    ind = ind { infile, inbuf: &raw mut inbuf as *mut u8 };
    indp = &raw mut ind;

    /* decompress concatenated gzip streams */
    have = 0; /* no input data read in yet */
    first = true; /* looking for first gzip header */
    (*strm).next_in = null_mut(); /* so Z_BUF_ERROR means EOF */
    loop {
        /* look for the two magic header bytes for a gzip stream */
        if NEXT!(have, next, last, indp) == -1 {
            ret = Z_OK;
            break; /* empty gzip stream is ok */
        }
        if last != 31 || (NEXT!(have, next, last, indp) != 139 && last != 157) {
            (*strm).msg = c"incorrect header check".as_ptr().cast_mut();
            ret = if first { Z_DATA_ERROR } else { Z_ERRNO };
            break; /* not a gzip or compress header */
        }
        first = false; /* next non-header is junk */

        /* process a compress (LZW) file -- can't be concatenated after this */
        if last == 157 {
            ret = lunpipe(have, next, indp, outfile, strm);
            break;
        }

        /* process remainder of gzip header */
        ret = Z_BUF_ERROR;
        if NEXT!(have, next, last, indp) != 8 { /* only deflate method allowed */
            if last == -1 {
                break;
            }
            (*strm).msg = c"unknown compression method".as_ptr().cast_mut();
            ret = Z_DATA_ERROR;
            break;
        }
        flags = NEXT!(have, next, last, indp) as c_uint; /* header flags */
        for _ in 0..6 { /* discard mod time, xflgs, os */
            NEXT!(have, next, last, indp);
        }
        if last == -1 {
            break;
        }
        if flags & 0xe0 != 0 {
            (*strm).msg = c"unknown header flags set".as_ptr().cast_mut();
            ret = Z_DATA_ERROR;
            break;
        }
        if flags & 4 != 0 { /* extra field */
            len = NEXT!(have, next, last, indp) as c_uint;
            len = len.wrapping_add((NEXT!(have, next, last, indp) as c_uint) << 8);
            if last == -1 {
                break;
            }
            while len > have {
                len -= have;
                have = 0;
                if NEXT!(have, next, last, indp) == -1 {
                    break;
                }
                len -= 1;
            }
            if last == -1 {
                break;
            }
            have -= len;
            next = next.add(len as usize);
        }
        if flags & 8 != 0 { /* file name */
            while NEXT!(have, next, last, indp) != 0 && last != -1 {}
        }
        if flags & 16 != 0 { /* comment */
            while NEXT!(have, next, last, indp) != 0 && last != -1 {}
        }
        if flags & 2 != 0 { /* header crc */
            NEXT!(have, next, last, indp);
            NEXT!(have, next, last, indp);
        }
        if last == -1 {
            break;
        }

        /* set up output */
        outd = outd { outfile, check: true, crc: crc32(0, null(), 0), total: 0 };

        /* decompress data to output */
        (*strm).next_in = next;
        (*strm).avail_in = have;
        ret = inflateBack(strm, Some(r#in), indp as *mut c_void, Some(out), &raw mut outd as *mut c_void);
        if ret != Z_STREAM_END {
            break;
        }
        next = (*strm).next_in;
        have = (*strm).avail_in;
        (*strm).next_in = null_mut(); /* so Z_BUF_ERROR means EOF */

        /* check trailer */
        ret = Z_BUF_ERROR;
        if (0..4).any(|i| NEXT!(have, next, last, indp) != (outd.crc >> (8 * i)) as c_int & 0xff) {
            /* crc error */
            if last != -1 {
                (*strm).msg = c"incorrect data check".as_ptr().cast_mut();
                ret = Z_DATA_ERROR;
            }
            break;
        }
        if (0..4).any(|i| NEXT!(have, next, last, indp) != (outd.total >> (8 * i)) as c_int & 0xff) {
            /* length error */
            if last != -1 {
                (*strm).msg = c"incorrect length check".as_ptr().cast_mut();
                ret = Z_DATA_ERROR;
            }
            break;
        }

        /* go back and look for another gzip stream */
    }

    /* clean up and return */
    ret
}

/* Copy file attributes, from -> to, as best we can.  This is best effort, so
   no errors are reported.  The mode bits, including suid, sgid, and the sticky
   bit are copied (if allowed), the owner's user id and group id are copied
   (again if allowed), and the access and modify times are copied. */
fn copymeta(from: &OsStr, to: &OsStr) {
    /* get all of from's Unix meta data, return if not a regular file */
    let was = match metadata(from) {
        Ok(was) if was.is_file() => was,
        _ => return,
    };

    /* set to's mode bits, ignore errors */
    let _ = set_permissions(to, was.permissions());

    /* copy owner's user and group, ignore errors */
    let _ = chown(to, Some(was.uid()), Some(was.gid()));

    /* copy access and modify times, ignore errors */
    let seconds = |s: i64| std::time::UNIX_EPOCH + std::time::Duration::from_secs(s.max(0) as u64);
    let when = FileTimes::new().set_accessed(seconds(was.atime())).set_modified(seconds(was.mtime()));
    let _ = File::open(to).and_then(|to| to.set_times(when));
}

/* Decompress the file inname to the file outnname, of if test is true, just
   decompress without writing and check the gzip trailer for integrity.  If
   inname is NULL or an empty string, read from stdin.  If outname is NULL or
   an empty string, write to stdout.  strm is a pre-initialized inflateBack
   structure.  When appropriate, copy the file attributes from inname to
   outname.

   gunzip() returns 1 if there is an out-of-memory error or an unexpected
   return code from gunpipe().  Otherwise it returns 0.
 */
unsafe fn gunzip(strm: *mut z_stream, mut inname: &OsStr, mut outname: &OsStr, test: bool) -> c_int {
    let ret: c_int;
    let (infile, outfile): (c_int, c_int);

    /* open files */
    if inname.is_empty() {
        inname = OsStr::new("-");
        infile = 0; /* stdin */
    } else {
        infile = match File::open(inname) {
            Ok(infile) => infile.into_raw_fd(),
            Err(_) => {
                eprintln!("gun cannot open {}", inname.to_string_lossy());
                return 0;
            }
        };
    }
    if test {
        outfile = -1;
    } else if outname.is_empty() {
        outname = OsStr::new("-");
        outfile = 1; /* stdout */
    } else {
        outfile = match OpenOptions::new().create(true).truncate(true).write(true).open(outname) {
            Ok(outfile) => outfile.into_raw_fd(),
            Err(_) => {
                drop(File::from_raw_fd(infile));
                eprintln!("gun cannot create {}", outname.to_string_lossy());
                return 0;
            }
        };
    }
    errno = 0;

    /* decompress */
    ret = gunpipe(strm, infile, outfile);
    if outfile > 2 {
        drop(File::from_raw_fd(outfile));
    }
    if infile > 2 {
        drop(File::from_raw_fd(infile));
    }

    /* interpret result */
    match ret {
        Z_OK | Z_ERRNO => {
            if infile > 2 && outfile > 2 {
                copymeta(inname, outname); /* copy attributes */
                let _ = remove_file(inname);
            }
            if ret == Z_ERRNO {
                eprintln!("gun warning: trailing garbage ignored in {}",
                          inname.to_string_lossy());
            }
        }
        Z_DATA_ERROR => {
            if outfile > 2 {
                let _ = remove_file(outname);
            }
            eprintln!("gun data error on {}: {}", inname.to_string_lossy(),
                      CStr::from_ptr((*strm).msg).to_string_lossy());
        }
        Z_MEM_ERROR => {
            if outfile > 2 {
                let _ = remove_file(outname);
            }
            eprintln!("gun out of memory error--aborting");
            return 1;
        }
        Z_BUF_ERROR => {
            if outfile > 2 {
                let _ = remove_file(outname);
            }
            if !(*strm).next_in.is_null() {
                eprintln!("gun write error on {}: {}",
                          outname.to_string_lossy(), CStr::from_ptr(strerror(errno)).to_string_lossy());
            } else if errno != 0 {
                eprintln!("gun read error on {}: {}",
                          inname.to_string_lossy(), CStr::from_ptr(strerror(errno)).to_string_lossy());
            } else {
                eprintln!("gun unexpected end of file on {}",
                          inname.to_string_lossy());
            }
        }
        _ => {
            if outfile > 2 {
                let _ = remove_file(outname);
            }
            eprintln!("gun internal error--aborting");
            return 1;
        }
    }
    0
}

/* Process the gun command line arguments.  See the command syntax near the
   beginning of this source file. */
fn main() {
    let mut ret: c_int;
    let mut len: usize;
    let mut test: bool;
    let mut outname: OsString;
    let window: *mut u8;

    unsafe {
        let mut strm: z_stream = std::mem::zeroed();

        /* initialize inflateBack state for repeated use */
        window = &raw mut r#match as *mut u8; /* reuse LZW match buffer */
        strm.zalloc = None;
        strm.zfree = None;
        strm.opaque = null_mut();
        ret = inflateBackInit(&mut strm, 15, window);
        if ret != Z_OK {
            eprintln!("gun out of memory error--aborting");
            exit(1);
        }

        /* decompress each file to the same name with the suffix removed */
        let mut argv = std::env::args_os().skip(1).peekable();
        test = false;
        if argv.peek().is_some_and(|arg| arg == "-h") {
            eprintln!("gun 1.6 (17 Jan 2010)");
            eprintln!("Copyright (C) 2003-2010 Mark Adler");
            eprintln!("usage: gun [-t] [file1.gz [file2.Z ...]]");
            return;
        }
        if argv.peek().is_some_and(|arg| arg == "-t") {
            test = true;
            argv.next();
        }
        if argv.peek().is_some() {
            for arg in argv {
                if test {
                    outname = OsString::new();
                } else {
                    let name = arg.as_encoded_bytes();
                    len = name.len();
                    if name.ends_with(b".gz") ||
                        name.ends_with(b"-gz") {
                        len -= 3;
                    } else if name.ends_with(b".z") ||
                        name.ends_with(b"-z") ||
                        name.ends_with(b"_z") ||
                        name.ends_with(b".Z") {
                        len -= 2;
                    } else {
                        eprintln!("gun error: no gz type on {}--skipping",
                                  arg.to_string_lossy());
                        continue;
                    }
                    outname = OsString::from_encoded_bytes_unchecked(name[..len].to_vec());
                }
                ret = gunzip(&mut strm, &arg, &outname, test);
                if ret != 0 {
                    break;
                }
            }
        } else {
            ret = gunzip(&mut strm, OsStr::new(""), OsStr::new(""), test);
        }

        /* clean up */
        inflateBackEnd(&mut strm);
    }
    exit(ret);
}
