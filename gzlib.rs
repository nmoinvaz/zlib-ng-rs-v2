/* gzlib.rs -- zlib functions common to reading and writing gzip files
 * Copyright (C) 2004-2026 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::gzguts::*;
use crate::zutil::{zng_alloc_aligned, zng_free_aligned};
use crate::zutil_p::*;
use core::ffi::{c_char, c_int, c_uchar, c_uint, c_void};
use core::ptr::{null, null_mut};

#[cfg(windows)]
macro_rules! LSEEK {
    ($fd:expr, $offset:expr, $whence:expr) => {
        _lseeki64($fd, $offset as i64, $whence) as z_off64_t
    };
}
#[cfg(any(target_os = "linux", target_os = "android"))]
macro_rules! LSEEK {
    ($fd:expr, $offset:expr, $whence:expr) => {
        lseek64($fd, $offset as off64_t, $whence) as z_off64_t
    };
}
#[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
macro_rules! LSEEK {
    ($fd:expr, $offset:expr, $whence:expr) => {
        lseek($fd, $offset as off_t, $whence) as z_off64_t
    };
}

/* Initialize struct for gzFile state */
unsafe fn gz_state_init() -> gzFile {
    /* allocate gzFile structure to return */
    let state = zng_alloc(size_of::<gz_state>()) as *mut gz_state;
    if state.is_null() {
        return null_mut();
    }

    (*state).strm.zalloc = None;
    (*state).strm.zfree = None;
    (*state).strm.opaque = null_mut();
    (*state).strm.next_in = null();

    (*state).size = 0;
    (*state).want = GZBUFSIZE;
    (*state).r#in = null_mut();
    (*state).out = null_mut();
    (*state).direct = 0;
    (*state).mode = GZ_NONE;
    (*state).level = Z_DEFAULT_COMPRESSION;
    (*state).strategy = Z_DEFAULT_STRATEGY;
    (*state).err = Z_OK;
    (*state).msg = null_mut();

    (*state).past = 0;
    (*state).skip = 0;

    state as gzFile
}

pub unsafe fn gz_state_free(state: *mut gz_state) {
    zng_free(state as voidp);
}

/* Reset gzip file state */
unsafe fn gz_reset(state: *mut gz_state) {
    (*state).x.have = 0;            /* no output data available */
    if (*state).mode == GZ_READ {   /* for reading ... */
        (*state).eof = 0;           /* not at end of file */
        (*state).past = 0;          /* have not read past end yet */
        (*state).how = LOOK;        /* look for gzip header */
        (*state).junk = -1;         /* mark first member */
    } else {                        /* for writing ... */
        (*state).reset = 0;         /* no deflateReset pending */
    }
    (*state).again = 0;             /* no stalled i/o yet */
    (*state).skip = 0;              /* no seek request pending */
    gz_error(state, Z_OK, null()); /* clear error */
    (*state).x.pos = 0;             /* no uncompressed data yet */
    (*state).strm.avail_in = 0;     /* no input data yet */
}

/* Allocate in/out buffers for gzFile */
pub unsafe fn gz_buffer_alloc(state: *mut gz_state) -> c_int {
    let want: c_uint = (*state).want;
    let (mut in_size, mut out_size): (c_uint, c_uint) = (want, want);

    if (*state).mode == GZ_WRITE {
        in_size = want * 2; // double input buffer for compression (ref: gzprintf)
        if (*state).direct != 0 {
            out_size = 0; // output buffer not needed in write + direct mode
        }
    } else if (*state).mode == GZ_READ {
        out_size = want * 2; // double output buffer for decompression
    }

    (*state).buffers = zng_alloc_aligned(in_size + out_size, 64) as *mut c_uchar;
    (*state).r#in = (*state).buffers;
    if out_size != 0 {
        (*state).out = (*state).buffers.wrapping_add(in_size as usize); // Outbuffer goes after inbuffer
    }

    /* Return error if memory allocation failed */
    if (*state).r#in.is_null() || (out_size != 0 && (*state).out.is_null()) {
        gz_buffer_free(state);
        gz_error(state, Z_MEM_ERROR, c"out of memory".as_ptr());
        return -1;
    }

    (*state).size = want; // mark state as initialized
    0
}

pub unsafe fn gz_buffer_free(state: *mut gz_state) {
    zng_free_aligned((*state).buffers as *mut c_void);
    (*state).buffers = null_mut();
    (*state).out = null_mut();
    (*state).r#in = null_mut();
    (*state).size = 0;
}

/* Open a gzip file either by name or file descriptor. */
unsafe fn gz_open(path: *const c_void, fd: c_int, mut mode: *const c_char) -> gzFile {
    let state: *mut gz_state;
    let len: usize;
    let mut oflag: c_int = 0;
    let mut exclusive: c_int = 0;

    /* check input */
    if path.is_null() || mode.is_null() {
        return null_mut();
    }

    /* Initialize gzFile state */
    state = gz_state_init() as *mut gz_state;
    if state.is_null() {
        return null_mut();
    }

    /* interpret mode */
    while *mode != 0 {
        match *mode as u8 {
            b'0'..=b'9' => (*state).level = *mode as c_int - b'0' as c_int,
            b'r' => (*state).mode = GZ_READ,
            #[cfg(not(feature = "no_gzcompress"))]
            b'w' => (*state).mode = GZ_WRITE,
            #[cfg(not(feature = "no_gzcompress"))]
            b'a' => (*state).mode = GZ_APPEND,
            b'+' => {               /* can't read and write at the same time */
                gz_state_free(state);
                return null_mut();
            }
            b'b' => {}              /* ignore -- will request binary anyway */
            b'e' => oflag |= O_CLOEXEC,
            b'x' => exclusive = 1,
            b'f' => (*state).strategy = Z_FILTERED,
            b'h' => (*state).strategy = Z_HUFFMAN_ONLY,
            b'R' => (*state).strategy = Z_RLE,
            b'F' => (*state).strategy = Z_FIXED,
            b'G' => (*state).direct = -1,
            #[cfg(not(windows))]
            b'N' => oflag |= O_NONBLOCK,
            b'T' => (*state).direct = 1,
            _ => {}                 /* could consider as an error, but just ignore */
        }
        mode = mode.add(1);
    }

    /* must provide an "r", "w", or "a" */
    if (*state).mode == GZ_NONE {
        gz_state_free(state);
        return null_mut();
    }

    /* direct is 0, 1 if "T", or -1 if "G" (last "G" or "T" wins) */
    if (*state).mode == GZ_READ {
        if (*state).direct == 1 {
            /* can't force a transparent read */
            gz_state_free(state);
            return null_mut();
        }
        if (*state).direct == 0 {
            /* default when reading is auto-detect of gzip vs. transparent --
               start with a transparent assumption in case of an empty file */
            (*state).direct = 1;
        }
    } else if (*state).direct == -1 {
        /* "G" has no meaning when writing -- disallow it */
        gz_state_free(state);
        return null_mut();
    }
    /* if reading, direct == 1 for auto-detect, -1 for gzip only; if writing or
       appending, direct == 0 for gzip, 1 for transparent (copy in to out) */

    /* save the path name for error messages */
    #[cfg(windows)]
    if fd == -2 {
        let n = wcstombs(null_mut(), path as *const u16, 0);
        len = if n == usize::MAX { 0 } else { n }; /* 0 if not representable in the current locale */
    } else {
        len = strlen(path as *const c_char);
    }
    #[cfg(not(windows))]
    {
        len = strlen(path as *const c_char);
    }
    (*state).path = malloc(len + 1) as *mut c_char;
    if (*state).path.is_null() {
        gz_state_free(state);
        return null_mut();
    }
    #[cfg(windows)]
    if fd == -2 {
        if len == 0 || wcstombs((*state).path, path as *const u16, len + 1) != len {
            *(*state).path = 0;
        }
    } else {
        snprintf((*state).path, len + 1, c"%s".as_ptr(), path as *const c_char);
    }
    #[cfg(not(windows))]
    snprintf((*state).path, len + 1, c"%s".as_ptr(), path as *const c_char);

    /* compute the flags for open() */
    oflag |= O_LARGEFILE |
        O_BINARY |
        (if (*state).mode == GZ_READ {
            O_RDONLY
        } else {
            O_WRONLY | O_CREAT | (if exclusive != 0 { O_EXCL } else { 0 }) |
                if (*state).mode == GZ_WRITE { O_TRUNC } else { O_APPEND }
        });

    /* open the file with the appropriate flags (or just use fd) */
    if fd > -1 {
        #[cfg(not(windows))]
        if oflag & O_NONBLOCK != 0 {
            fcntl(fd, F_SETFL, fcntl(fd, F_GETFL) | O_NONBLOCK);
        }
        #[cfg(not(windows))]
        if oflag & O_CLOEXEC != 0 {
            fcntl(fd, F_SETFD, fcntl(fd, F_GETFD) | FD_CLOEXEC);
        }
        (*state).fd = fd;
    } else {
        #[cfg(windows)]
        {
            (*state).fd = if fd == -2 {
                _wopen(path as *const u16, oflag, 0o666 as c_int)
            } else {
                open(path as *const c_char, oflag, 0o666 as c_int)
            };
        }
        #[cfg(target_os = "cygwin")]
        {
            (*state).fd = if fd == -2 {
                open((*state).path, oflag, 0o666 as c_int)
            } else {
                open(path as *const c_char, oflag, 0o666 as c_int)
            };
        }
        #[cfg(not(any(windows, target_os = "cygwin")))]
        {
            (*state).fd = open(path as *const c_char, oflag, 0o666 as c_int);
        }
    }
    if (*state).fd == -1 {
        free((*state).path as voidp);
        gz_state_free(state);
        return null_mut();
    }
    if (*state).mode == GZ_APPEND {
        LSEEK!((*state).fd, 0, SEEK_END); /* so gzoffset() is correct */
        (*state).mode = GZ_WRITE;   /* simplify later checks */
    }

    /* save the current position for rewinding (only if reading) */
    if (*state).mode == GZ_READ {
        (*state).start = LSEEK!((*state).fd, 0, SEEK_CUR);
        if (*state).start == -1 {
            (*state).start = 0;
        }
    }

    /* initialize stream */
    gz_reset(state);

    /* return stream */
    state as gzFile
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzopen")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzopen")))]
pub unsafe extern "C" fn gzopen(path: *const c_char, mode: *const c_char) -> gzFile {
    gz_open(path as *const c_void, -1, mode)
}

#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("gzopen64"))]
pub unsafe extern "C" fn gzopen64(path: *const c_char, mode: *const c_char) -> gzFile {
    gz_open(path as *const c_void, -1, mode)
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzdopen")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzdopen")))]
pub unsafe extern "C" fn gzdopen(fd: c_int, mode: *const c_char) -> gzFile {
    let gz: gzFile;
    let mut path: [c_char; 32] = [0; 32]; /* identifier for error messages */

    if fd < 0 {
        return null_mut();
    }
    snprintf(path.as_mut_ptr(), 32, c"<fd:%d>".as_ptr(), fd); /* for debugging */
    gz = gz_open(path.as_ptr() as *const c_void, fd, mode);
    gz
}

/* -- see zlib.rs -- */
#[cfg(windows)]
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzopen_w")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzopen_w")))]
pub unsafe extern "C" fn gzopen_w(path: *const u16, mode: *const c_char) -> gzFile {
    gz_open(path as *const c_void, -2, mode)
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzclose")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzclose")))]
pub unsafe extern "C" fn gzclose(file: gzFile) -> c_int {
    #[cfg(not(feature = "no_gzcompress"))]
    {
        let state: *mut gz_state;

        if file.is_null() {
            return Z_STREAM_ERROR;
        }
        state = file as *mut gz_state;

        if (*state).mode == GZ_READ { gzclose_r(file) } else { gzclose_w(file) }
    }
    #[cfg(feature = "no_gzcompress")]
    {
        gzclose_r(file)
    }
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzbuffer")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzbuffer")))]
pub unsafe extern "C" fn gzbuffer(file: gzFile, mut size: c_uint) -> c_int {
    let state: *mut gz_state;

    /* get internal structure and check integrity */
    if file.is_null() {
        return -1;
    }
    state = file as *mut gz_state;
    if (*state).mode != GZ_READ && (*state).mode != GZ_WRITE {
        return -1;
    }

    /* make sure we haven't already allocated memory */
    if (*state).size != 0 {
        return -1;
    }

    /* check and set requested size */
    if size > GZBUFSIZE_MAX {
        if cfg!(feature = "zlib_compat") {
            size = GZBUFSIZE_MAX; /* silently clamp to stay compatible with zlib */
        } else {
            gz_error(state, Z_MEM_ERROR, c"out of memory".as_ptr());
            return -1; /* too large */
        }
    }
    if size < 8 {
        size = 8; /* needed to behave well with flushing */
    }
    (*state).want = size;
    0
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzrewind")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzrewind")))]
pub unsafe extern "C" fn gzrewind(file: gzFile) -> c_int {
    let state: *mut gz_state;

    /* get internal structure */
    if file.is_null() {
        return -1;
    }
    state = file as *mut gz_state;

    /* check that we're reading and that there's no error */
    if (*state).mode != GZ_READ ||
        ((*state).err != Z_OK && (*state).err != Z_BUF_ERROR) {
        return -1;
    }

    /* back up and start over */
    if LSEEK!((*state).fd, (*state).start, SEEK_SET) == -1 {
        return -1;
    }
    gz_reset(state);
    0
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzseek64")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzseek")))]
pub unsafe extern "C" fn gzseek64(file: gzFile, mut offset: z_off64_t, whence: c_int) -> z_off64_t {
    let n: c_uint;
    let ret: z_off64_t;
    let mut pos: z_off64_t;
    let state: *mut gz_state;

    /* get internal structure and check integrity */
    if file.is_null() {
        return -1;
    }
    state = file as *mut gz_state;
    if (*state).mode != GZ_READ && (*state).mode != GZ_WRITE {
        return -1;
    }

    /* check that there's no error */
    if (*state).err != Z_OK && (*state).err != Z_BUF_ERROR {
        return -1;
    }

    /* can only seek from start or relative to current position */
    if whence != SEEK_SET && whence != SEEK_CUR {
        return -1;
    }

    /* compute the absolute position */
    pos = if whence == SEEK_SET { 0 } else { (*state).x.pos + if (*state).past != 0 { 0 } else { (*state).skip } };
    if pos > 0 && offset > GZ_OFF_MAX - pos {
        return -1;                          /* would overflow z_off64_t */
    }
    if offset < -pos {
        return -1;                          /* before start of file */
    }
    pos += offset;

    /* the displacement from a negative position must fit in z_off64_t */
    if (*state).x.pos < 0 && pos > GZ_OFF_MAX + (*state).x.pos {
        return -1;
    }

    /* if within raw area while reading, just go there */
    if (*state).mode == GZ_READ && (*state).how == COPY {
        ret = LSEEK!((*state).fd, pos - (*state).x.pos - (*state).x.have as z_off64_t, SEEK_CUR);
        if ret == -1 {
            return -1;
        }
        (*state).x.have = 0;
        (*state).eof = 0;
        (*state).past = 0;
        (*state).skip = 0;
        gz_error(state, Z_OK, null());
        (*state).strm.avail_in = 0;
        (*state).x.pos = pos;
        return pos;
    }

    /* rewind if needed for back seek when reading */
    if pos < (*state).x.pos {
        if (*state).mode != GZ_READ {       /* writing -- can't go backwards */
            return -1;
        }
        if gzrewind(file) == -1 {           /* rewind, then skip to pos */
            return -1;
        }
    }
    offset = pos - (*state).x.pos;

    /* if reading, skip what's in output buffer (one less gzgetc() check) */
    if (*state).mode == GZ_READ {
        n = if GT_OFF!((*state).x.have) || (*state).x.have as z_off64_t > offset { offset as c_uint } else { (*state).x.have };
        (*state).x.have -= n;
        (*state).x.next = (*state).x.next.wrapping_add(n as usize);
        (*state).x.pos += n as z_off64_t;
        offset -= n as z_off64_t;
    }

    /* request skip (if not zero) */
    (*state).skip = offset;
    pos
}

/* -- see zlib.rs -- */
#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("gzseek"))]
pub unsafe extern "C" fn gzseek(file: gzFile, offset: z_off_t, whence: c_int) -> z_off_t {
    let ret: z_off64_t;

    ret = gzseek64(file, offset as z_off64_t, whence);
    if ret == ret as z_off_t as z_off64_t { ret as z_off_t } else { -1 }
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gztell64")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gztell")))]
pub unsafe extern "C" fn gztell64(file: gzFile) -> z_off64_t {
    let state: *mut gz_state;

    /* get internal structure and check integrity */
    if file.is_null() {
        return -1;
    }
    state = file as *mut gz_state;
    if (*state).mode != GZ_READ && (*state).mode != GZ_WRITE {
        return -1;
    }

    /* return position */
    (*state).x.pos + if (*state).past != 0 { 0 } else { (*state).skip }
}

/* -- see zlib.rs -- */
#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("gztell"))]
pub unsafe extern "C" fn gztell(file: gzFile) -> z_off_t {

    let ret: z_off64_t;

    ret = gztell64(file);
    if ret == ret as z_off_t as z_off64_t { ret as z_off_t } else { -1 }
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzoffset64")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzoffset")))]
pub unsafe extern "C" fn gzoffset64(file: gzFile) -> z_off64_t {
    let mut offset: z_off64_t;
    let state: *mut gz_state;

    /* get internal structure and check integrity */
    if file.is_null() {
        return -1;
    }
    state = file as *mut gz_state;
    if (*state).mode != GZ_READ && (*state).mode != GZ_WRITE {
        return -1;
    }

    /* compute and return effective offset in file */
    offset = LSEEK!((*state).fd, 0, SEEK_CUR);
    if offset == -1 {
        return -1;
    }
    if (*state).mode == GZ_READ {           /* reading */
        offset -= (*state).strm.avail_in as z_off64_t; /* don't count buffered input */
    }
    offset
}

/* -- see zlib.rs -- */
#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("gzoffset"))]
pub unsafe extern "C" fn gzoffset(file: gzFile) -> z_off_t {
    let ret: z_off64_t;

    ret = gzoffset64(file);
    if ret == ret as z_off_t as z_off64_t { ret as z_off_t } else { -1 }
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzeof")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzeof")))]
pub unsafe extern "C" fn gzeof(file: gzFile) -> c_int {
    let state: *mut gz_state;

    /* get internal structure and check integrity */
    if file.is_null() {
        return 0;
    }
    state = file as *mut gz_state;
    if (*state).mode != GZ_READ && (*state).mode != GZ_WRITE {
        return 0;
    }

    /* return end-of-file state */
    if (*state).mode == GZ_READ { (*state).past } else { 0 }
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzerror")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzerror")))]
pub unsafe extern "C" fn gzerror(file: gzFile, errnum: *mut c_int) -> *const c_char {
    let state: *mut gz_state;

    /* get internal structure and check integrity */
    if file.is_null() {
        return null();
    }
    state = file as *mut gz_state;
    if (*state).mode != GZ_READ && (*state).mode != GZ_WRITE {
        return null();
    }

    /* return error information */
    if !errnum.is_null() {
        *errnum = (*state).err;
    }
    if (*state).err == Z_MEM_ERROR {
        c"out of memory".as_ptr()
    } else if (*state).msg.is_null() {
        c"".as_ptr()
    } else {
        (*state).msg
    }
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzclearerr")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzclearerr")))]
pub unsafe extern "C" fn gzclearerr(file: gzFile) {
    let state: *mut gz_state;

    /* get internal structure and check integrity */
    if file.is_null() {
        return;
    }
    state = file as *mut gz_state;
    if (*state).mode != GZ_READ && (*state).mode != GZ_WRITE {
        return;
    }

    /* clear error and end-of-file */
    if (*state).mode == GZ_READ {
        (*state).eof = 0;
        (*state).past = 0;
    }
    gz_error(state, Z_OK, null());
}

/* Create an error message in allocated memory and set state->err and
   state->msg accordingly.  Free any previous error message already there.  Do
   not try to free or allocate space if the error is Z_MEM_ERROR (out of
   memory).  Simply save the error message as a static string.  If there is an
   allocation failure constructing the error message, then convert the error to
   out of memory. */
pub unsafe fn gz_error(state: *mut gz_state, err: c_int, msg: *const c_char) {
    /* free previously allocated message and clear */
    if !(*state).msg.is_null() {
        if (*state).err != Z_MEM_ERROR {
            free((*state).msg as voidp);
        }
        (*state).msg = null_mut();
    }

    /* set error code, and if no message, then done */
    (*state).err = err;
    if msg.is_null() {
        return;
    }

    /* for an out of memory error, return literal string when requested */
    if err == Z_MEM_ERROR {
        return;
    }

    /* construct error message with path */
    (*state).msg = malloc(strlen((*state).path) + strlen(msg) + 3) as *mut c_char;
    if (*state).msg.is_null() {
        (*state).err = Z_MEM_ERROR;
        return;
    }
    snprintf((*state).msg, strlen((*state).path) + strlen(msg) + 3,
             c"%s%s%s".as_ptr(), (*state).path, c": ".as_ptr(), msg);
    return;
}

#[cfg(feature = "zlib_compat")]
pub unsafe fn gz_intmax() -> c_uint {
    c_int::MAX as c_uint
}
