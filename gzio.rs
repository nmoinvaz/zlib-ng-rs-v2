/* gzio.rs -- IO on .gz files
 * Copyright (C) 1995-2010 Jean-loup Gailly.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * Compile this file with -DNO_GZCOMPRESS to avoid the compression code.
 */

/* @(#) $Id$ */

#[cfg(feature = "old_gzio")]
pub mod old_gzio {
use crate::zutil::*;
use core::ffi::{c_char, c_int, c_uint};

#[cfg(not(target_os = "cygwin"))]
use core::ffi::VaList;
/* A plain pointer as on Windows, but the type of Rust has the layout of Unix. */
#[cfg(target_os = "cygwin")]
type VaList = *const core::ffi::c_void;

use core::ptr::null_mut;

#[repr(C)]
struct FILE {
    _opaque: [u8; 0],
}

const EOF: c_int = -1;
const ESPIPE: c_int = 29;

/* 32-bit C libraries differ in the size of off_t. */
#[cfg(any(target_env = "gnu", target_env = "uclibc", target_os = "android"))]
type off_t = core::ffi::c_long;
#[cfg(not(any(target_env = "gnu", target_env = "uclibc", target_os = "android")))]
type off_t = i64;

unsafe extern "C" {
    fn clearerr(file: *mut FILE);
    fn fclose(file: *mut FILE) -> c_int;
    #[cfg(not(target_vendor = "apple"))]
    #[cfg_attr(windows, link_name = "_fdopen")]
    fn fdopen(fd: c_int, mode: *const c_char) -> *mut FILE;
    fn feof(file: *mut FILE) -> c_int;
    fn ferror(file: *mut FILE) -> c_int;
    fn fflush(file: *mut FILE) -> c_int;
    fn fopen(path: *const c_char, mode: *const c_char) -> *mut FILE;
    #[cfg(feature = "_largefile64_source")]
    fn fopen64(path: *const c_char, mode: *const c_char) -> *mut FILE;
    fn fprintf(file: *mut FILE, format: *const c_char, ...) -> c_int;
    fn fputc(c: c_int, file: *mut FILE) -> c_int;
    fn fread(ptr: voidp, size: usize, nitems: usize, file: *mut FILE) -> usize;
    fn free(ptr: voidp);
    #[cfg(feature = "no_fseeko")]
    fn fseek(file: *mut FILE, offset: core::ffi::c_long, whence: c_int) -> c_int;
    #[cfg(not(feature = "no_fseeko"))]
    fn fseeko(file: *mut FILE, offset: off_t, whence: c_int) -> c_int;
    #[cfg(feature = "_largefile64_source")]
    fn fseeko64(file: *mut FILE, offset: off64_t, whence: c_int) -> c_int;
    #[cfg(feature = "no_fseeko")]
    fn ftell(file: *mut FILE) -> core::ffi::c_long;
    #[cfg(not(feature = "no_fseeko"))]
    fn ftello(file: *mut FILE) -> off_t;
    fn fwrite(ptr: voidp, size: usize, nitems: usize, file: *mut FILE) -> usize;
    fn getc(file: *mut FILE) -> c_int;
    fn malloc(size: usize) -> voidp;
    fn sprintf(s: *mut c_char, format: *const c_char, ...) -> c_int;
    fn strcat(dest: *mut c_char, source: *const c_char) -> *mut c_char;
    fn strcpy(dest: *mut c_char, source: *const c_char) -> *mut c_char;
    fn strerror(errnum: c_int) -> *mut c_char;
    fn strlen(s: *const c_char) -> usize;
    fn vsnprintf(s: *mut c_char, n: usize, format: *const c_char, va: VaList) -> c_int;
    fn vsprintf(s: *mut c_char, format: *const c_char, va: VaList) -> c_int;
}

const Z_BUFSIZE: uInt = if cfg!(feature = "maxseg_64k") { 4096 /* minimize memory usage for 16-bit DOS */ } else { 16384 };
const Z_PRINTF_BUFSIZE: usize = 4096;

#[cfg(feature = "no_fseeko")]
macro_rules! FSEEK {
    ($file:expr, $offset:expr, $whence:expr) => {
        fseek($file, $offset as core::ffi::c_long, $whence)
    };
}
#[cfg(feature = "no_fseeko")]
macro_rules! FTELL {
    ($file:expr) => {
        ftell($file)
    };
}
#[cfg(not(feature = "no_fseeko"))]
macro_rules! FSEEK {
    ($file:expr, $offset:expr, $whence:expr) => {
        fseeko($file, $offset as off_t, $whence)
    };
}
#[cfg(not(feature = "no_fseeko"))]
macro_rules! FTELL {
    ($file:expr) => {
        ftello($file)
    };
}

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

static gz_magic: [c_int; 2] = [0x1f, 0x8b]; /* gzip magic header */

/* gzip flag byte */
const ASCII_FLAG: c_int = 0x01;  /* bit 0 set: file probably ascii text */
const HEAD_CRC: c_int = 0x02;    /* bit 1 set: header CRC present */
const EXTRA_FIELD: c_int = 0x04; /* bit 2 set: extra field present */
const ORIG_NAME: c_int = 0x08;   /* bit 3 set: original file name present */
const COMMENT: c_int = 0x10;     /* bit 4 set: file comment present */
const RESERVED: c_int = 0xE0;    /* bits 5..7: reserved */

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
    start: z_off64_t,   /* start of compressed data in file */
    r#in: z_off64_t,    /* bytes into deflate or inflate */
    out: z_off64_t,     /* bytes out of deflate or inflate */
    back: c_int,        /* one character push-back */
    last: c_int,        /* true if push-back is last character */
}


/* ===========================================================================
     Opens a gzip (.gz) file for reading or writing. The mode parameter
   is as in fopen ("rb" or "wb"). The file is given either by file descriptor
   or path name (if fd == -1).
     gz_open returns NULL if the file could not be opened or if there was
   insufficient memory to allocate the (de)compression state; errno
   can be checked to distinguish the two cases (if errno is zero, the
   zlib error is Z_MEM_ERROR).
*/
unsafe fn gz_open(path: *const c_char, mode: *const c_char, fd: c_int, use64: c_int) -> gzFile {
    let err: c_int;
    let mut level: c_int = Z_DEFAULT_COMPRESSION; /* compression level */
    let mut strategy: c_int = Z_DEFAULT_STRATEGY; /* compression strategy */
    let mut p: *const c_char = mode;
    let s: *mut gz_stream;
    let mut fmode: [c_char; 80] = [0; 80]; /* copy of mode, without the compression level */
    let mut m: usize = 0;

    if path.is_null() || mode.is_null() {
        return null_mut();
    }

    s = ALLOC!(size_of::<gz_stream>()) as *mut gz_stream;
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
    (*s).stream.state = null_mut();
    (*s).file = null_mut();
    (*s).z_err = Z_OK;
    (*s).z_eof = 0;
    (*s).r#in = 0;
    (*s).out = 0;
    (*s).back = EOF;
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
        if *p as Byte == b'w' || *p as Byte == b'a' {
            (*s).mode = b'w';
        }
        if *p as Byte >= b'0' && *p as Byte <= b'9' {
            level = *p as c_int - b'0' as c_int;
        } else if *p as Byte == b'f' {
            strategy = Z_FILTERED;
        } else if *p as Byte == b'h' {
            strategy = Z_HUFFMAN_ONLY;
        } else if *p as Byte == b'R' {
            strategy = Z_RLE;
        } else {
            fmode[m] = *p; /* copy the mode */
            m += 1;
        }
        p = p.add(1);
        if !(*p.sub(1) != 0 && m != fmode.len()) {
            break;
        }
    }
    if (*s).mode == b'\0' {
        destroy(s);
        return null_mut();
    }

    if (*s).mode == b'w' {
        #[cfg(feature = "no_gzcompress")]
        {
            err = Z_STREAM_ERROR;
        }
        #[cfg(not(feature = "no_gzcompress"))]
        {
            err = deflateInit2(&raw mut (*s).stream, level,
                               Z_DEFLATED, -MAX_WBITS, DEF_MEM_LEVEL, strategy);
            /* windowBits is passed < 0 to suppress zlib header */

            (*s).outbuf = ALLOC!(Z_BUFSIZE) as *mut Byte;
            (*s).stream.next_out = (*s).outbuf;
        }
        if err != Z_OK || (*s).outbuf.is_null() {
            destroy(s);
            return null_mut();
        }
    } else {
        (*s).inbuf = ALLOC!(Z_BUFSIZE) as *mut Byte;
        (*s).stream.next_in = (*s).inbuf;

        err = inflateInit2(&raw mut (*s).stream, -MAX_WBITS);
        /* windowBits is passed < 0 to tell that there is no zlib header */
        if err != Z_OK || (*s).inbuf.is_null() {
            destroy(s);
            return null_mut();
        }
    }
    (*s).stream.avail_out = Z_BUFSIZE;

    zseterrno(0);
    (*s).file = if fd == -1 {
        if use64 != 0 { F_OPEN64!(path, fmode.as_ptr()) } else { fopen(path, fmode.as_ptr()) }
    } else {
        fdopen(fd, fmode.as_ptr())
    };

    if (*s).file.is_null() {
        destroy(s);
        return null_mut();
    }
    if (*s).mode == b'w' {
        /* Write a very simple .gz header:
         */
        fprintf((*s).file, c"%c%c%c%c%c%c%c%c%c%c".as_ptr(), gz_magic[0], gz_magic[1],
                Z_DEFLATED, 0 /*flags*/, 0, 0, 0, 0 /*time*/, if level == 9 { 2 } else if
                    strategy >= Z_HUFFMAN_ONLY ||
                    (level != Z_DEFAULT_COMPRESSION && level < 2) {
                    4 } else { 0 } /*xflags*/, OS_CODE);
        (*s).start = 10;
        /* We use 10L instead of ftell(s->file) to because ftell causes an
         * fflush on some systems. This version of the library doesn't use
         * start anyway in write mode, so this initialization is not
         * necessary.
         */
    } else {
        check_header(s); /* skip the .gz header */
        (*s).start = FTELL!((*s).file) as z_off64_t - (*s).stream.avail_in as z_off64_t;
    }

    s as gzFile
}

/* ===========================================================================
     Opens a gzip (.gz) file for reading or writing.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzopen(path: *const c_char, mode: *const c_char) -> gzFile {
    gz_open(path, mode, -1, 0)
}

/* ===========================================================================
     Opens a gzip (.gz) file for reading or writing for 64-bit offsets
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzopen64(path: *const c_char, mode: *const c_char) -> gzFile {
    gz_open(path, mode, -1, 1)
}

/* ===========================================================================
     Associate a gzFile with the file descriptor fd. fd is not dup'ed here
   to mimic the behavio(u)r of fdopen.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzdopen(fd: c_int, mode: *const c_char) -> gzFile {
    let mut name: [c_char; 46] = [0; 46]; /* allow for up to 128-bit integers */

    if fd == -1 {
        return null_mut();
    }
    sprintf(name.as_mut_ptr(), c"<fd:%d>".as_ptr(), fd); /* for debugging */

    gz_open(name.as_ptr(), mode, fd, 0)
}

/* ===========================================================================
 * Update the compression level and strategy
 */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzsetparams(file: gzFile, level: c_int, strategy: c_int) -> c_int {
    let s = file as *mut gz_stream;

    if s.is_null() || (*s).mode != b'w' {
        return Z_STREAM_ERROR;
    }

    /* Make room to allow flushing */
    if (*s).stream.avail_out == 0 {

        (*s).stream.next_out = (*s).outbuf;
        if fwrite((*s).outbuf as voidp, 1, Z_BUFSIZE as usize, (*s).file) != Z_BUFSIZE as usize {
            (*s).z_err = Z_ERRNO;
        }
        (*s).stream.avail_out = Z_BUFSIZE;
    }

    deflateParams(&raw mut (*s).stream, level, strategy)
}

/* ===========================================================================
     Read a byte from a gz_stream; update next_in and avail_in. Return EOF
   for end of file.
   IN assertion: the stream s has been successfully opened for reading.
*/
unsafe fn get_byte(s: *mut gz_stream) -> c_int {
    if (*s).z_eof != 0 {
        return EOF;
    }
    if (*s).stream.avail_in == 0 {
        zseterrno(0);
        (*s).stream.avail_in = fread((*s).inbuf as voidp, 1, Z_BUFSIZE as usize, (*s).file) as uInt;
        if (*s).stream.avail_in == 0 {
            (*s).z_eof = 1;
            if ferror((*s).file) != 0 {
                (*s).z_err = Z_ERRNO;
            }
            return EOF;
        }
        (*s).stream.next_in = (*s).inbuf;
    }
    (*s).stream.avail_in -= 1;
    (*s).stream.next_in = (*s).stream.next_in.add(1);
    *(*s).stream.next_in.sub(1) as c_int
}

/* ===========================================================================
      Check the gzip header of a gz_stream opened for reading. Set the stream
    mode to transparent if the gzip magic header is not present; set s->err
    to Z_DATA_ERROR if the magic header is present but the rest of the header
    is incorrect.
    IN assertion: the stream s has already been created successfully;
       s->stream.avail_in is zero for the first time, but may be non-zero
       for concatenated .gz files.
*/
unsafe fn check_header(s: *mut gz_stream) {
    let method: c_int; /* method byte */
    let flags: c_int;  /* flags byte */
    let mut len: uInt;
    let mut c: c_int;

    /* Assure two bytes in the buffer so we can peek ahead -- handle case
       where first byte of header is at the end of the buffer after the last
       gzip segment */
    len = (*s).stream.avail_in;
    if len < 2 {
        if len != 0 {
            *(*s).inbuf = *(*s).stream.next_in;
        }
        zseterrno(0);
        len = fread((*s).inbuf.add(len as usize) as voidp, 1, (Z_BUFSIZE >> len) as usize, (*s).file) as uInt;
        if len == 0 {
            (*s).z_eof = 1;
        }
        if len == 0 && ferror((*s).file) != 0 {
            (*s).z_err = Z_ERRNO;
        }
        (*s).stream.avail_in += len;
        (*s).stream.next_in = (*s).inbuf;
        if (*s).stream.avail_in < 2 {
            (*s).transparent = (*s).stream.avail_in as c_int;
            return;
        }
    }

    /* Peek ahead to check the gzip magic header */
    if *(*s).stream.next_in as c_int != gz_magic[0] ||
        *(*s).stream.next_in.add(1) as c_int != gz_magic[1] {
        (*s).transparent = 1;
        return;
    }
    (*s).stream.avail_in -= 2;
    (*s).stream.next_in = (*s).stream.next_in.add(2);

    /* Check the rest of the gzip header */
    method = get_byte(s);
    flags = get_byte(s);
    if method != Z_DEFLATED || (flags & RESERVED) != 0 {
        (*s).z_err = Z_DATA_ERROR;
        return;
    }

    /* Discard time, xflags and OS code: */
    for _ in 0..6 {
        get_byte(s);
    }

    if (flags & EXTRA_FIELD) != 0 { /* skip the extra field */
        len = get_byte(s) as uInt;
        len = len.wrapping_add((get_byte(s) as uInt) << 8);
        /* len is garbage if EOF but the loop below will quit anyway */
        while len != 0 && get_byte(s) != EOF {
            len -= 1;
        }
    }
    if (flags & ORIG_NAME) != 0 { /* skip the original file name */
        while { c = get_byte(s); c != 0 && c != EOF } {}
    }
    if (flags & COMMENT) != 0 { /* skip the .gz file comment */
        while { c = get_byte(s); c != 0 && c != EOF } {}
    }
    if (flags & HEAD_CRC) != 0 { /* skip the header crc */
        for _ in 0..2 {
            get_byte(s);
        }
    }
    (*s).z_err = if (*s).z_eof != 0 { Z_DATA_ERROR } else { Z_OK };
}

 /* ===========================================================================
 * Cleanup then free the given gz_stream. Return a zlib error code.
   Try freeing in the reverse order of allocations.
 */
unsafe fn destroy(s: *mut gz_stream) -> c_int {
    let mut err: c_int = Z_OK;

    if s.is_null() {
        return Z_STREAM_ERROR;
    }

    TRYFREE!((*s).msg);

    if !(*s).stream.state.is_null() {
        if (*s).mode == b'w' {
            #[cfg(feature = "no_gzcompress")]
            {
                err = Z_STREAM_ERROR;
            }
            #[cfg(not(feature = "no_gzcompress"))]
            {
                err = deflateEnd(&raw mut (*s).stream);
            }
        } else if (*s).mode == b'r' {
            err = inflateEnd(&raw mut (*s).stream);
        }
    }
    if !(*s).file.is_null() && fclose((*s).file) != 0 {
        if zerrno() != ESPIPE { /* fclose is broken for pipes in HP/UX */
            err = Z_ERRNO;
        }
    }
    if (*s).z_err < 0 {
        err = (*s).z_err;
    }

    TRYFREE!((*s).inbuf);
    TRYFREE!((*s).outbuf);
    TRYFREE!((*s).path);
    TRYFREE!(s);
    err
}

/* ===========================================================================
     Reads the given number of uncompressed bytes from the compressed file.
   gzread returns the number of bytes actually read (0 for end of file).
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzread(file: gzFile, buf: voidp, mut len: c_uint) -> c_int {
    let s = file as *mut gz_stream;
    let mut start: *mut Bytef = buf as *mut Bytef; /* starting point for crc computation */
    let mut next_out: *mut Byte; /* == stream.next_out but not forced far (for MSDOS) */

    if s.is_null() || (*s).mode != b'r' {
        return Z_STREAM_ERROR;
    }

    if (*s).z_err == Z_DATA_ERROR || (*s).z_err == Z_ERRNO {
        return -1;
    }
    if (*s).z_err == Z_STREAM_END {
        return 0; /* EOF */
    }

    next_out = buf as *mut Byte;
    (*s).stream.next_out = next_out;
    (*s).stream.avail_out = len;

    if (*s).stream.avail_out != 0 && (*s).back != EOF {
        *next_out = (*s).back as Byte;
        next_out = next_out.add(1);
        start = start.add(1);
        (*s).stream.next_out = (*s).stream.next_out.add(1);
        (*s).stream.avail_out -= 1;
        (*s).back = EOF;
        (*s).out += 1;
        if (*s).last != 0 {
            (*s).z_err = Z_STREAM_END;
            return 1;
        }
    }

    while (*s).stream.avail_out != 0 {

        if (*s).transparent != 0 {
            /* Copy first the lookahead bytes: */
            let mut n: uInt = (*s).stream.avail_in;
            if n > (*s).stream.avail_out {
                n = (*s).stream.avail_out;
            }
            if n > 0 {
                zmemcpy((*s).stream.next_out, (*s).stream.next_in, n);
                next_out = next_out.add(n as usize);
                (*s).stream.next_out = next_out;
                (*s).stream.next_in = (*s).stream.next_in.add(n as usize);
                (*s).stream.avail_out -= n;
                (*s).stream.avail_in -= n;
            }
            if (*s).stream.avail_out > 0 && feof((*s).file) == 0 {
                (*s).stream.avail_out -= fread(next_out as voidp, 1, (*s).stream.avail_out as usize,
                                               (*s).file) as uInt;
            }
            len -= (*s).stream.avail_out;
            (*s).r#in += len as z_off64_t;
            (*s).out += len as z_off64_t;
            if len == 0 && feof((*s).file) != 0 {
                (*s).z_eof = 1;
            }
            return len as c_int;
        }
        if (*s).stream.avail_in == 0 && (*s).z_eof == 0 {

            zseterrno(0);
            (*s).stream.avail_in = fread((*s).inbuf as voidp, 1, Z_BUFSIZE as usize, (*s).file) as uInt;
            if (*s).stream.avail_in == 0 {
                (*s).z_eof = 1;
                if ferror((*s).file) != 0 {
                    (*s).z_err = Z_ERRNO;
                    break;
                }
            }
            (*s).stream.next_in = (*s).inbuf;
        }
        (*s).r#in += (*s).stream.avail_in as z_off64_t;
        (*s).out += (*s).stream.avail_out as z_off64_t;
        (*s).z_err = inflate(&raw mut (*s).stream, Z_NO_FLUSH);
        (*s).r#in -= (*s).stream.avail_in as z_off64_t;
        (*s).out -= (*s).stream.avail_out as z_off64_t;

        if (*s).z_err == Z_STREAM_END {
            /* Check CRC and original size */
            (*s).crc = crc32((*s).crc, start, (*s).stream.next_out.offset_from(start) as uInt);
            start = (*s).stream.next_out;

            if getLong(s) != (*s).crc {
                (*s).z_err = Z_DATA_ERROR;
            } else {
                getLong(s);
                /* The uncompressed length returned by above getlong() may be
                 * different from s->out in case of concatenated .gz files.
                 * Check for such files:
                 */
                check_header(s);
                if (*s).z_err == Z_OK {
                    inflateReset(&raw mut (*s).stream);
                    (*s).crc = crc32(0, null_mut(), 0);
                }
            }
        }
        if (*s).z_err != Z_OK || (*s).z_eof != 0 {
            break;
        }
    }
    (*s).crc = crc32((*s).crc, start, (*s).stream.next_out.offset_from(start) as uInt);

    if len == (*s).stream.avail_out &&
        ((*s).z_err == Z_DATA_ERROR || (*s).z_err == Z_ERRNO) {
        return -1;
    }
    (len - (*s).stream.avail_out) as c_int
}


/* ===========================================================================
      Reads one byte from the compressed file. gzgetc returns this byte
   or -1 in case of end of file or error.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzgetc(file: gzFile) -> c_int {
    let mut c: u8 = 0;

    if gzread(file, &raw mut c as voidp, 1) == 1 { c as c_int } else { -1 }
}

/* ===========================================================================
      Push one byte back onto the stream.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzungetc(c: c_int, file: gzFile) -> c_int {
    let s = file as *mut gz_stream;

    if s.is_null() || (*s).mode != b'r' || c == EOF || (*s).back != EOF {
        return EOF;
    }
    (*s).back = c;
    (*s).out -= 1;
    (*s).last = ((*s).z_err == Z_STREAM_END) as c_int;
    if (*s).last != 0 {
        (*s).z_err = Z_OK;
    }
    (*s).z_eof = 0;
    c
}


/* ===========================================================================
      Reads bytes from the compressed file until len-1 characters are
   read, or a newline character is read and transferred to buf, or an
   end-of-file condition is encountered.  The string is then terminated
   with a null character.
      gzgets returns buf, or Z_NULL in case of error.

      The current implementation is not optimized at all.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzgets(file: gzFile, mut buf: *mut c_char, mut len: c_int) -> *mut c_char {
    let b: *mut c_char = buf;
    if buf.is_null() || len <= 0 {
        return null_mut();
    }

    while {
        len -= 1;
        len > 0 && gzread(file, buf as voidp, 1) == 1 && {
            buf = buf.add(1);
            *buf.sub(1) != b'\n' as c_char
        }
    } {}
    *buf = 0;
    if b == buf && len > 0 { null_mut() } else { b }
}



/* ===========================================================================
     Writes the given number of uncompressed bytes into the compressed file.
   gzwrite returns the number of bytes actually written (0 in case of error).
*/
#[cfg(not(feature = "no_gzcompress"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzwrite(file: gzFile, buf: voidpc, len: c_uint) -> c_int {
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
        (*s).r#in += (*s).stream.avail_in as z_off64_t;
        (*s).out += (*s).stream.avail_out as z_off64_t;
        (*s).z_err = deflate(&raw mut (*s).stream, Z_NO_FLUSH);
        (*s).r#in -= (*s).stream.avail_in as z_off64_t;
        (*s).out -= (*s).stream.avail_out as z_off64_t;

        if (*s).z_err != Z_OK {
            break;
        }
    }
    (*s).crc = crc32((*s).crc, buf as *mut Byte, len);

    (len - (*s).stream.avail_in) as c_int
}

/* ===========================================================================
     Converts, formats, and writes the args to the compressed file under
   control of the format string, as in fprintf. gzprintf returns the number of
   uncompressed bytes actually written (0 in case of error).
*/
#[cfg(not(feature = "no_gzcompress"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzprintf(file: gzFile, format: *const c_char, va: ...) -> c_int {
    #[cfg(target_os = "cygwin")]
    let va = *(&raw const va as *const VaList);
    let mut buf: [c_char; Z_PRINTF_BUFSIZE] = [0; Z_PRINTF_BUFSIZE];
    let mut len: c_int = 0;

    buf[size_of_val(&buf) - 1] = 0;
    #[cfg(feature = "no_vsnprintf")]
    {
        #[cfg(feature = "has_vsprintf_void")]
        {
            vsprintf(buf.as_mut_ptr(), format, va);
            len = 0;
            while (len as usize) < size_of_val(&buf) {
                if buf[len as usize] == 0 {
                    break;
                }
                len += 1;
            }
        }
        #[cfg(not(feature = "has_vsprintf_void"))]
        {
            len = vsprintf(buf.as_mut_ptr(), format, va);
        }
    }
    #[cfg(not(feature = "no_vsnprintf"))]
    {
        #[cfg(feature = "has_vsnprintf_void")]
        {
            vsnprintf(buf.as_mut_ptr(), size_of_val(&buf), format, va);
            len = strlen(buf.as_ptr()) as c_int;
        }
        #[cfg(not(feature = "has_vsnprintf_void"))]
        {
            len = vsnprintf(buf.as_mut_ptr(), size_of_val(&buf), format, va);
        }
    }
    if len <= 0 || len >= size_of_val(&buf) as c_int || buf[size_of_val(&buf) - 1] != 0 {
        return 0;
    }
    gzwrite(file, buf.as_ptr() as voidpc, len as c_uint)
}

/* ===========================================================================
      Writes c, converted to an unsigned char, into the compressed file.
   gzputc returns the value that was written, or -1 in case of error.
*/
#[cfg(not(feature = "no_gzcompress"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzputc(file: gzFile, c: c_int) -> c_int {
    let mut cc: u8 = c as u8; /* required for big endian systems */

    if gzwrite(file, &raw mut cc as voidp, 1) == 1 { cc as c_int } else { -1 }
}

/* ===========================================================================
      Writes the given null-terminated string to the compressed file, excluding
   the terminating null character.
      gzputs returns the number of characters written, or -1 in case of error.
*/
#[cfg(not(feature = "no_gzcompress"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzputs(file: gzFile, s: *const c_char) -> c_int {
    gzwrite(file, s as voidp, strlen(s) as c_uint)
}



/* ===========================================================================
     Flushes all pending output into the compressed file. The parameter
   flush is as in the deflate() function.
*/
#[cfg(not(feature = "no_gzcompress"))]
unsafe fn do_flush(file: gzFile, flush: c_int) -> c_int {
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
        (*s).out += (*s).stream.avail_out as z_off64_t;
        (*s).z_err = deflate(&raw mut (*s).stream, flush);
        (*s).out -= (*s).stream.avail_out as z_off64_t;

        /* Ignore the second of two consecutive flushes: */
        if len == 0 && (*s).z_err == Z_BUF_ERROR {
            (*s).z_err = Z_OK;
        }

        /* deflate has finished flushing only when it hasn't used up
         * all the available space in the output buffer:
         */
        done = (*s).stream.avail_out != 0 || (*s).z_err == Z_STREAM_END;

        if (*s).z_err != Z_OK && (*s).z_err != Z_STREAM_END {
            break;
        }
    }
    if (*s).z_err == Z_STREAM_END { Z_OK } else { (*s).z_err }
}

#[cfg(not(feature = "no_gzcompress"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzflush(file: gzFile, flush: c_int) -> c_int {
    let s = file as *mut gz_stream;
    let err: c_int = do_flush(file, flush);

    if err != 0 {
        return err;
    }
    fflush((*s).file);
    if (*s).z_err == Z_STREAM_END { Z_OK } else { (*s).z_err }
}

/* ===========================================================================
      Sets the starting position for the next gzread or gzwrite on the given
   compressed file. The offset represents a number of bytes in the
      gzseek returns the resulting offset location as measured in bytes from
   the beginning of the uncompressed stream, or -1 in case of error.
      SEEK_END is not implemented, returns error.
      In this version of the library, gzseek can be extremely slow.
*/
unsafe fn gz_seek(file: gzFile, mut offset: z_off64_t, whence: c_int, use64: c_int) -> z_off64_t {
    let s = file as *mut gz_stream;

    if s.is_null() || whence == SEEK_END || (*s).z_err == Z_ERRNO || (*s).z_err == Z_DATA_ERROR {
        return -1;
    }

    if (*s).mode == b'w' {
        #[cfg(feature = "no_gzcompress")]
        {
            return -1;
        }
        #[cfg(not(feature = "no_gzcompress"))]
        {
            if whence == SEEK_SET {
                offset = offset.wrapping_sub((*s).r#in);
            }
            if offset < 0 {
                return -1;
            }

            /* At this point, offset is the number of zero bytes to write. */
            if (*s).inbuf.is_null() {
                (*s).inbuf = ALLOC!(Z_BUFSIZE) as *mut Byte; /* for seeking */
                if (*s).inbuf.is_null() {
                    return -1;
                }
                zmemzero((*s).inbuf, Z_BUFSIZE);
            }
            while offset > 0 {
                let mut size: uInt = Z_BUFSIZE;
                if offset < Z_BUFSIZE as z_off64_t {
                    size = offset as uInt;
                }

                size = gzwrite(file, (*s).inbuf as voidpc, size) as uInt;
                if size == 0 {
                    return -1;
                }

                offset -= size as z_off64_t;
            }
            return (*s).r#in;
        }
    }
    /* Rest of function is for reading only */

    /* compute absolute position */
    if whence == SEEK_CUR {
        offset = offset.wrapping_add((*s).out);
    }
    if offset < 0 {
        return -1;
    }

    if (*s).transparent != 0 {
        /* map to fseek */
        (*s).back = EOF;
        (*s).stream.avail_in = 0;
        (*s).stream.next_in = (*s).inbuf;
        #[cfg(feature = "_largefile64_source")]
        if (if use64 != 0 { fseeko64((*s).file, offset, SEEK_SET) } else { FSEEK!((*s).file, offset, SEEK_SET) }) < 0 {
            return -1;
        }
        #[cfg(not(feature = "_largefile64_source"))]
        if FSEEK!((*s).file, offset, SEEK_SET) < 0 {
            return -1;
        }

        (*s).out = offset;
        (*s).r#in = offset;
        return offset;
    }

    /* For a negative seek, rewind and use positive seek */
    if offset >= (*s).out {
        offset -= (*s).out;
    } else if gzrewind(file) < 0 {
        return -1;
    }
    /* offset is now the number of bytes to skip. */

    if offset != 0 && (*s).outbuf.is_null() {
        (*s).outbuf = ALLOC!(Z_BUFSIZE) as *mut Byte;
        if (*s).outbuf.is_null() {
            return -1;
        }
    }
    if offset != 0 && (*s).back != EOF {
        (*s).back = EOF;
        (*s).out += 1;
        offset -= 1;
        if (*s).last != 0 {
            (*s).z_err = Z_STREAM_END;
        }
    }
    while offset > 0 {
        let mut size: c_int = Z_BUFSIZE as c_int;
        if offset < Z_BUFSIZE as z_off64_t {
            size = offset as c_int;
        }

        size = gzread(file, (*s).outbuf as voidp, size as uInt);
        if size <= 0 {
            return -1;
        }
        offset -= size as z_off64_t;
    }
    (*s).out
}

/* ===========================================================================
    Define external functions gzseek() and gzseek64() using local gz_seek().
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzseek(file: gzFile, offset: z_off_t, whence: c_int) -> z_off_t {
    gz_seek(file, offset as z_off64_t, whence, 0) as z_off_t
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzseek64(file: gzFile, offset: z_off64_t, whence: c_int) -> z_off64_t {
    gz_seek(file, offset, whence, cfg!(feature = "_largefile64_source") as c_int)
}

/* ===========================================================================
     Rewinds input file.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzrewind(file: gzFile) -> c_int {
    let s = file as *mut gz_stream;

    if s.is_null() || (*s).mode != b'r' {
        return -1;
    }

    (*s).z_err = Z_OK;
    (*s).z_eof = 0;
    (*s).back = EOF;
    (*s).stream.avail_in = 0;
    (*s).stream.next_in = (*s).inbuf;
    (*s).crc = crc32(0, null_mut(), 0);
    if (*s).transparent == 0 {
        inflateReset(&raw mut (*s).stream);
    }
    (*s).r#in = 0;
    (*s).out = 0;
    FSEEK!((*s).file, (*s).start, SEEK_SET)
}

/* ===========================================================================
     Returns the starting position for the next gzread or gzwrite on the
   given compressed file. This position represents a number of bytes in the
   uncompressed data stream.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gztell(file: gzFile) -> z_off_t {
    gzseek(file, 0, SEEK_CUR)
}

/* ===========================================================================
     64-bit version
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gztell64(file: gzFile) -> z_off64_t {
    gzseek64(file, 0, SEEK_CUR)
}

/* ===========================================================================
     Returns 1 when EOF has previously been detected reading the given
   input stream, otherwise zero.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzeof(file: gzFile) -> c_int {
    let s = file as *mut gz_stream;

    /* With concatenated compressed files that can have embedded
     * crc trailers, z_eof is no longer the only/best indicator of EOF
     * on a gz_stream. Handle end-of-stream error explicitly here.
     */
    if s.is_null() || (*s).mode != b'r' {
        return 0;
    }
    if (*s).z_eof != 0 {
        return 1;
    }
    ((*s).z_err == Z_STREAM_END) as c_int
}

/* ===========================================================================
     Returns 1 if reading and doing so transparently, otherwise zero.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzdirect(file: gzFile) -> c_int {
    let s = file as *mut gz_stream;

    if s.is_null() || (*s).mode != b'r' {
        return 0;
    }
    (*s).transparent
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
   Reads a long in LSB order from the given gz_stream. Sets z_err in case
   of error.
*/
unsafe fn getLong(s: *mut gz_stream) -> uLong {
    let mut x: uLong = get_byte(s) as uLong;
    let c: c_int;

    x = x.wrapping_add((get_byte(s) as uLong) << 8);
    x = x.wrapping_add((get_byte(s) as uLong) << 16);
    c = get_byte(s);
    if c == EOF {
        (*s).z_err = Z_DATA_ERROR;
    }
    x.wrapping_add((c as uLong) << 24)
}

/* ===========================================================================
     Flushes all pending output if necessary, closes the compressed file
   and deallocates all the (de)compression state.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzclose(file: gzFile) -> c_int {
    let err: c_int;
    let s = file as *mut gz_stream;

    if s.is_null() {
        return Z_STREAM_ERROR;
    }

    if (*s).mode == b'w' {
        #[cfg(feature = "no_gzcompress")]
        {
            return Z_STREAM_ERROR;
        }
        #[cfg(not(feature = "no_gzcompress"))]
        {
            err = do_flush(file, Z_FINISH);
            if err != Z_OK {
                return destroy(file as *mut gz_stream);
            }

            putLong((*s).file, (*s).crc);
            putLong((*s).file, ((*s).r#in & 0xffffffff) as uLong);
        }
    }
    destroy(file as *mut gz_stream)
}

/* ===========================================================================
     Returns the error message for the last error which occurred on the
   given compressed file. errnum is set to zlib error number. If an
   error occurred in the file system and not in the compression library,
   errnum is set to Z_ERRNO and the application may consult errno
   to get the exact error code.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzerror(file: gzFile, errnum: *mut c_int) -> *const c_char {
    let mut m: *mut c_char;
    let s = file as *mut gz_stream;

    if s.is_null() {
        *errnum = Z_STREAM_ERROR;
        return ERR_MSG!(Z_STREAM_ERROR);
    }
    *errnum = (*s).z_err;
    if *errnum == Z_OK {
        return c"".as_ptr();
    }

    m = if *errnum == Z_ERRNO { strerror(zerrno()) } else { (*s).stream.msg };

    if m.is_null() || *m == 0 {
        m = ERR_MSG!((*s).z_err).cast_mut();
    }

    TRYFREE!((*s).msg);
    (*s).msg = ALLOC!(strlen((*s).path) + strlen(m) + 3) as *mut c_char;
    if (*s).msg.is_null() {
        return ERR_MSG!(Z_MEM_ERROR);
    }
    strcpy((*s).msg, (*s).path);
    strcat((*s).msg, c": ".as_ptr());
    strcat((*s).msg, m);
    (*s).msg
}

/* ===========================================================================
     Clear the error and end-of-file flags, and do the same for the real file.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzclearerr(file: gzFile) {
    let s = file as *mut gz_stream;

    if s.is_null() {
        return;
    }
    if (*s).z_err != Z_STREAM_END {
        (*s).z_err = Z_OK;
    }
    (*s).z_eof = 0;
    clearerr((*s).file);
}

/* new functions in gzlib, but only partially implemented here */

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzbuffer(file: gzFile, size: c_uint) -> c_int {
    -1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzoffset(file: gzFile) -> z_off_t {
    -1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzoffset64(file: gzFile) -> z_off64_t {
    -1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzclose_r(file: gzFile) -> c_int {
    gzclose(file)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzclose_w(file: gzFile) -> c_int {
    gzclose(file)
}

#[unsafe(no_mangle)]
pub static mut gzio_old: c_int = 1;
}

#[cfg(not(feature = "old_gzio"))]
#[unsafe(no_mangle)]
pub static mut gzio_old: core::ffi::c_int = 0;
