/* gzio.rs -- IO on .gz files
 * Copyright (C) 1995 Jean-loup Gailly.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* $Id: gzio.c,v 1.8 1995/05/03 17:27:09 jloup Exp $ */

use crate::zutil::*;
use core::ffi::{c_char, c_int, c_long, c_uint};
use core::ptr::null_mut;

#[repr(C)]
struct FILE {
    _opaque: [u8; 0],
}

const EOF: c_int = -1;

unsafe extern "C" {
    fn fclose(file: *mut FILE) -> c_int;
    #[cfg_attr(windows, link_name = "_fdopen")]
    fn fdopen(fd: c_int, mode: *const c_char) -> *mut FILE;
    fn feof(file: *mut FILE) -> c_int;
    fn fflush(file: *mut FILE) -> c_int;
    fn fopen(path: *const c_char, mode: *const c_char) -> *mut FILE;
    fn fprintf(file: *mut FILE, format: *const c_char, ...) -> c_int;
    fn fputc(c: c_int, file: *mut FILE) -> c_int;
    fn fread(ptr: voidp, size: usize, nitems: usize, file: *mut FILE) -> usize;
    fn fscanf(file: *mut FILE, format: *const c_char, ...) -> c_int;
    fn free(ptr: voidp);
    fn fseek(file: *mut FILE, offset: c_long, whence: c_int) -> c_int;
    fn fwrite(ptr: voidp, size: usize, nitems: usize, file: *mut FILE) -> usize;
    fn getc(file: *mut FILE) -> c_int;
    fn malloc(size: usize) -> voidp;
    fn sprintf(s: *mut c_char, format: *const c_char, ...) -> c_int;
    fn strcat(dest: *mut c_char, source: *const c_char) -> *mut c_char;
    fn strcpy(dest: *mut c_char, source: *const c_char) -> *mut c_char;
    fn strlen(s: *const c_char) -> usize;
}

const Z_BUFSIZE: uInt = 4096;

macro_rules! ALLOC {
    ($size:expr) => {
        malloc($size as usize)
    };
}
macro_rules! TRYFREE {
    ($p:expr) => {
        if !$p.is_null() {
            free($p as voidp);
        }
    };
}

const GZ_MAGIC_1: c_int = 0x1f;
const GZ_MAGIC_2: c_int = 0x8b;

/* gzip flag byte */
const ASCII_FLAG: Byte = 0x01;  /* bit 0 set: file probably ascii text */
const HEAD_CRC: Byte = 0x02;    /* bit 1 set: header CRC present */
const EXTRA_FIELD: Byte = 0x04; /* bit 2 set: extra field present */
const ORIG_NAME: Byte = 0x08;   /* bit 3 set: original file name present */
const COMMENT: Byte = 0x10;     /* bit 4 set: file comment present */
const RESERVED: Byte = 0xE0;    /* bits 5..7: reserved */

const SEEK_CUR: c_int = 1;

#[repr(C)]
struct gz_stream {
    stream: z_stream,
    z_err: c_int,       /* error code for last stream operation */
    z_eof: c_int,       /* set if end of input file */
    file: *mut FILE,    /* .gz file */
    inbuf: *mut Byte,   /* input buffer */
    outbuf: *mut Byte,  /* output buffer */
    crc: uLong,         /* crc32 of uncompressed data */
    msg: *mut c_char,   /* error message */
    path: *mut c_char,  /* path name for debugging only */
    transparent: c_int, /* 1 if input file is not a .gz file */
    mode: Byte,         /* 'w' or 'r' */
}


/* ===========================================================================
 * Cleanup then free the given gz_stream. Return a zlib error code.
 */
unsafe fn destroy(s: *mut gz_stream) -> c_int {
    let mut err: c_int = Z_OK;

    if s.is_null() {
        return Z_STREAM_ERROR;
    }

    TRYFREE!((*s).inbuf);
    TRYFREE!((*s).outbuf);
    TRYFREE!((*s).path);
    TRYFREE!((*s).msg);

    if !(*s).stream.state.is_null() {
        if (*s).mode == b'w' {
            err = deflateEnd(&raw mut (*s).stream);
        } else if (*s).mode == b'r' {
            err = inflateEnd(&raw mut (*s).stream);
        }
    }
    if !(*s).file.is_null() && fclose((*s).file) != 0 {
        err = Z_ERRNO;
    }
    if (*s).z_err < 0 {
        err = (*s).z_err;
    }
    TRYFREE!(s);
    err
}

/* ===========================================================================
     Opens a gzip (.gz) file for reading or writing. The mode parameter
   is as in fopen ("rb" or "wb"). The file is given either by file descriptor
   or path name (if fd == -1).
     gz_open return NULL if the file could not be opened or if there was
   insufficient memory to allocate the (de)compression state; errno
   can be checked to distinguish the two cases (if errno is zero, the
   zlib error is Z_MEM_ERROR).
*/
unsafe fn gz_open(path: *const c_char, mode: *const c_char, fd: c_int) -> gzFile {
    let err: c_int;
    let mut level: c_int = Z_DEFAULT_COMPRESSION; /* compression level */
    let mut p: *const c_char = mode;
    let s = ALLOC!(size_of::<gz_stream>()) as *mut gz_stream;

    if s.is_null() {
        return null_mut();
    }

    (*s).stream.zalloc = None;
    (*s).stream.zfree = None;
    (*s).stream.opaque = null_mut();
    (*s).inbuf = null_mut();
    (*s).stream.next_in = null_mut();
    (*s).outbuf = null_mut();
    (*s).stream.next_out = null_mut();
    (*s).stream.avail_out = 0;
    (*s).stream.avail_in = 0;
    (*s).file = null_mut();
    (*s).z_err = Z_OK;
    (*s).z_eof = 0;
    (*s).crc = crc32(0, null_mut(), 0);
    (*s).msg = null_mut();
    (*s).transparent = 0;

    (*s).path = ALLOC!(strlen(path) + 1) as *mut c_char;
    if (*s).path.is_null() {
        destroy(s);
        return null_mut();
    }
    strcpy((*s).path, path); /* do this early for debugging */

    (*s).mode = b'\0';
    loop {
        if *p as Byte == b'r' {
            (*s).mode = b'r';
        }
        if *p as Byte == b'w' {
            (*s).mode = b'w';
        }
        if *p as Byte >= b'1' && *p as Byte <= b'9' {
            level = *p as c_int - b'0' as c_int;
        }
        p = p.add(1);
        if *p.sub(1) == 0 {
            break;
        }
    }
    if (*s).mode == b'\0' {
        destroy(s);
        return null_mut();
    }

    if (*s).mode == b'w' {
        err = deflateInit2(&raw mut (*s).stream, level, Z_DEFLATED, -MAX_WBITS, DEF_MEM_LEVEL, 0);
        /* windowBits is passed < 0 to suppress zlib header */

        (*s).outbuf = ALLOC!(Z_BUFSIZE) as *mut Byte;
        (*s).stream.next_out = (*s).outbuf;

        if err != Z_OK || (*s).outbuf.is_null() {
            destroy(s);
            return null_mut();
        }
    } else {
        err = inflateInit2(&raw mut (*s).stream, -MAX_WBITS);
        (*s).inbuf = ALLOC!(Z_BUFSIZE) as *mut Byte;
        (*s).stream.next_in = (*s).inbuf;

        if err != Z_OK || (*s).inbuf.is_null() {
            destroy(s);
            return null_mut();
        }
    }
    (*s).stream.avail_out = Z_BUFSIZE;

    *errno() = 0;
    (*s).file = if fd < 0 { fopen(path, mode) } else { fdopen(fd, mode) };

    if (*s).file.is_null() {
        destroy(s);
        return null_mut();
    }
    if (*s).mode == b'w' {
        /* Write a very simple .gz header:
         */
        fprintf((*s).file, c"%c%c%c%c%c%c%c%c%c%c".as_ptr(), GZ_MAGIC_1, GZ_MAGIC_2,
                Z_DEFLATED, 0 /*flags*/, 0, 0, 0, 0 /*time*/, 0 /*xflags*/, OS_CODE);
    } else {
        /* Check and skip the header:
         */
        let (mut c1, mut c2): (Byte, Byte) = (0, 0);
        let mut method: Byte = 0;
        let mut flags: Byte = 0;
        let mut xflags: Byte = 0;
        let mut time: [Byte; 4] = [0; 4];
        let mut osCode: Byte = 0;
        let mut c: c_int;

        (*s).stream.avail_in = fread((*s).inbuf as voidp, 1, 2, (*s).file) as uInt;
        if (*s).stream.avail_in != 2 || *(*s).inbuf as c_int != GZ_MAGIC_1 ||
            *(*s).inbuf.add(1) as c_int != GZ_MAGIC_2 {
            (*s).transparent = 1;
            return s as gzFile;
        }
        (*s).stream.avail_in = 0;
        fscanf((*s).file, c"%c%c%4c%c%c".as_ptr(), &raw mut method, &raw mut flags, &raw mut time,
               &raw mut xflags, &raw mut osCode);

        if method as c_int != Z_DEFLATED || feof((*s).file) != 0 || (flags & RESERVED) != 0 {
            (*s).z_err = Z_DATA_ERROR;
            return s as gzFile;
        }
        if (flags & EXTRA_FIELD) != 0 { /* skip the extra field */
            let len: c_long;
            fscanf((*s).file, c"%c%c".as_ptr(), &raw mut c1, &raw mut c2);
            len = c1 as c_long + ((c2 as c_long) << 8);
            fseek((*s).file, len, SEEK_CUR);
        }
        if (flags & ORIG_NAME) != 0 { /* skip the original file name */
            while { c = getc((*s).file); c != 0 && c != EOF } {}
        }
        if (flags & COMMENT) != 0 { /* skip the .gz file comment */
            while { c = getc((*s).file); c != 0 && c != EOF } {}
        }
        if (flags & HEAD_CRC) != 0 { /* skip the header crc */
            fscanf((*s).file, c"%c%c".as_ptr(), &raw mut c1, &raw mut c2);
        }
        if feof((*s).file) != 0 {
            (*s).z_err = Z_DATA_ERROR;
        }
    }
    s as gzFile
}

/* ===========================================================================
     Opens a gzip (.gz) file for reading or writing.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzopen(path: *const c_char, mode: *const c_char) -> gzFile {
    gz_open(path, mode, -1)
}

/* ===========================================================================
     Associate a gzFile with the file descriptor fd.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzdopen(fd: c_int, mode: *const c_char) -> gzFile {
    let mut name: [c_char; 20] = [0; 20];
    sprintf(name.as_mut_ptr(), c"<fd:%d>".as_ptr(), fd); /* for debugging */

    gz_open(name.as_ptr(), mode, fd)
}

/* ===========================================================================
     Reads the given number of uncompressed bytes from the compressed file.
   gzread returns the number of bytes actually read (0 for end of file).
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzread(file: gzFile, buf: voidp, mut len: c_uint) -> c_int {
    let s = file as *mut gz_stream;

    if s.is_null() || (*s).mode != b'r' {
        return Z_STREAM_ERROR;
    }

    if (*s).transparent != 0 {
        let mut n: c_int = 0;
        let mut b: *mut Byte = buf as *mut Byte;
        /* Copy the first two (non-magic) bytes if not done already */
        while (*s).stream.avail_in > 0 && len > 0 {
            *b = *(*s).stream.next_in;
            b = b.add(1);
            (*s).stream.next_in = (*s).stream.next_in.add(1);
            (*s).stream.avail_in -= 1;
            len -= 1;
            n += 1;
        }
        if len == 0 {
            return n;
        }
        return (n as usize + fread(b as voidp, 1, len as usize, (*s).file)) as c_int;
    }
    if (*s).z_err == Z_DATA_ERROR {
        return -1; /* bad .gz file */
    }
    if (*s).z_err == Z_STREAM_END {
        return 0; /* don't read crc as data */
    }

    (*s).stream.next_out = buf as *mut Byte;
    (*s).stream.avail_out = len;

    while (*s).stream.avail_out != 0 {

        if (*s).stream.avail_in == 0 && (*s).z_eof == 0 {

            *errno() = 0;
            (*s).stream.avail_in = fread((*s).inbuf as voidp, 1, Z_BUFSIZE as usize, (*s).file) as uInt;
            if (*s).stream.avail_in == 0 {
                (*s).z_eof = 1;
            } else if (*s).stream.avail_in == EOF as uInt {
                (*s).stream.avail_in = 0;
                (*s).z_eof = 1;
                (*s).z_err = Z_ERRNO;
                break;
            }
            (*s).stream.next_in = (*s).inbuf;
        }
        (*s).z_err = inflate(&raw mut (*s).stream, Z_NO_FLUSH);

        if (*s).z_err == Z_STREAM_END || (*s).z_err != Z_OK || (*s).z_eof != 0 {
            break;
        }
    }
    len -= (*s).stream.avail_out;
    (*s).crc = crc32((*s).crc, buf as *mut Byte, len);
    len as c_int
}

/* ===========================================================================
     Writes the given number of uncompressed bytes into the compressed file.
   gzwrite returns the number of bytes actually written (0 in case of error).
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzwrite(file: gzFile, buf: voidp, len: c_uint) -> c_int {
    let s = file as *mut gz_stream;

    if s.is_null() || (*s).mode != b'w' {
        return Z_STREAM_ERROR;
    }

    (*s).stream.next_in = buf as *mut Byte;
    (*s).stream.avail_in = len;

    while (*s).stream.avail_in != 0 {

        if (*s).stream.avail_out == 0 {

            (*s).stream.next_out = (*s).outbuf;
            if fwrite((*s).outbuf as voidp, 1, Z_BUFSIZE as usize, (*s).file) != Z_BUFSIZE as usize {
                (*s).z_err = Z_ERRNO;
                break;
            }
            (*s).stream.avail_out = Z_BUFSIZE;
        }
        (*s).z_err = deflate(&raw mut (*s).stream, Z_NO_FLUSH);

        if (*s).z_err != Z_OK {
            break;
        }
    }
    (*s).crc = crc32((*s).crc, buf as *mut Byte, len);

    (len - (*s).stream.avail_in) as c_int
}

/* ===========================================================================
     Flushes all pending output into the compressed file. The parameter
   flush is as in the deflate() function.
     gzflush should be called only when strictly necessary because it can
   degrade compression.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzflush(file: gzFile, flush: c_int) -> c_int {
    let mut len: uInt;
    let mut done: bool = false;
    let s = file as *mut gz_stream;

    if s.is_null() || (*s).mode != b'w' {
        return Z_STREAM_ERROR;
    }

    (*s).stream.avail_in = 0; /* should be zero already anyway */

    loop {
        len = Z_BUFSIZE - (*s).stream.avail_out;

        if len != 0 {
            if fwrite((*s).outbuf as voidp, 1, len as usize, (*s).file) != len as usize {
                (*s).z_err = Z_ERRNO;
                return Z_ERRNO;
            }
            (*s).stream.next_out = (*s).outbuf;
            (*s).stream.avail_out = Z_BUFSIZE;
        }
        if done {
            break;
        }
        (*s).z_err = deflate(&raw mut (*s).stream, flush);

        /* deflate has finished flushing only when it hasn't used up
         * all the available space in the output buffer:
         */
        done = (*s).stream.avail_out != 0 || (*s).z_err == Z_STREAM_END;

        if (*s).z_err != Z_OK && (*s).z_err != Z_STREAM_END {
            break;
        }
    }
    fflush((*s).file);
    if (*s).z_err == Z_STREAM_END { Z_OK } else { (*s).z_err }
}

/* ===========================================================================
   Outputs a long in LSB order to the given file
*/
unsafe fn putLong(file: *mut FILE, mut x: uLong) {
    for _ in 0..4 {
        fputc((x & 0xff) as c_int, file);
        x >>= 8;
    }
}

/* ===========================================================================
   Reads a long in LSB order from the given buffer
*/
unsafe fn getLong(buf: *mut Byte) -> uLong {
    let mut x: uLong = 0;
    let mut p: *mut Byte = buf.add(4);

    loop {
        x <<= 8;
        p = p.sub(1);
        x |= *p as uLong;
        if p == buf {
            break;
        }
    }
    x
}

/* ===========================================================================
     Flushes all pending output if necessary, closes the compressed file
   and deallocates all the (de)compression state.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzclose(file: gzFile) -> c_int {
    let mut n: uInt;
    let err: c_int;
    let s = file as *mut gz_stream;

    if s.is_null() {
        return Z_STREAM_ERROR;
    }

    if (*s).mode == b'w' {
        err = gzflush(file, Z_FINISH);
        if err != Z_OK {
            return destroy(s);
        }

        putLong((*s).file, (*s).crc);
        putLong((*s).file, (*s).stream.total_in);

    } else if (*s).mode == b'r' && (*s).z_err == Z_STREAM_END {

        /* slide CRC and original size if they are at the end of inbuf */
        n = (*s).stream.avail_in;
        if n < 8 && (*s).z_eof == 0 {
            let mut p: *mut Byte = (*s).inbuf;
            let mut q: *mut Byte = (*s).stream.next_in;
            while n != 0 {
                *p = *q;
                p = p.add(1);
                q = q.add(1);
                n -= 1;
            }

            n = (*s).stream.avail_in;
            n += fread(p as voidp, 1, 8, (*s).file) as uInt;
            (*s).stream.next_in = (*s).inbuf;
        }
        /* check CRC and original size */
        if n < 8 ||
            getLong((*s).stream.next_in) != (*s).crc ||
            getLong((*s).stream.next_in.add(4)) != (*s).stream.total_out {

            (*s).z_err = Z_DATA_ERROR;
        }
    }
    destroy(s)
}

/* ===========================================================================
     Returns the error message for the last error which occured on the
   given compressed file. errnum is set to zlib error number. If an
   error occured in the file system and not in the compression library,
   errnum is set to Z_ERRNO and the application may consult errno
   to get the exact error code.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzerror(file: gzFile, errnum: *mut c_int) -> *mut c_char {
    let mut m: *mut c_char;
    let s = file as *mut gz_stream;

    if s.is_null() {
        *errnum = Z_STREAM_ERROR;
        return z_errmsg[(1 - Z_STREAM_ERROR) as usize];
    }
    *errnum = (*s).z_err;
    if *errnum == Z_OK {
        return c"".as_ptr().cast_mut();
    }

    m = if *errnum == Z_ERRNO { zstrerror(*errno()) } else { (*s).stream.msg };

    if m.is_null() || *m == 0 {
        m = z_errmsg[(1 - (*s).z_err) as usize];
    }

    TRYFREE!((*s).msg);
    (*s).msg = ALLOC!(strlen((*s).path) + strlen(m) + 3) as *mut c_char;
    strcpy((*s).msg, (*s).path);
    strcat((*s).msg, c": ".as_ptr());
    strcat((*s).msg, m);
    (*s).msg
}
