/* gzguts.rs -- zlib internal header definitions for gz* operations
 * Copyright (C) 2004-2026 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::ffi::{c_char, c_int, c_uchar, c_uint};

#[cfg(not(target_os = "cygwin"))]
pub use core::ffi::VaList;
/* A plain pointer as on Windows, but the type of Rust has the layout of Unix. */
#[cfg(target_os = "cygwin")]
pub type VaList = *const core::ffi::c_void;

pub use crate::zlib::*;
pub use crate::zutil::errno;

/* 32-bit C libraries differ in the size of off_t. */
#[cfg(any(target_env = "gnu", target_env = "uclibc", target_os = "android", windows))]
pub type off_t = core::ffi::c_long;
#[cfg(not(any(target_env = "gnu", target_env = "uclibc", target_os = "android", windows)))]
pub type off_t = i64;

#[cfg_attr(target_env = "msvc", link(name = "legacy_stdio_definitions"))]
unsafe extern "C" {
    #[cfg_attr(windows, link_name = "_close")]
    pub fn close(fd: c_int) -> c_int;
    #[cfg(not(windows))]
    pub fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    pub fn free(ptr: voidp);
    #[cfg(windows)]
    pub fn _lseeki64(fd: c_int, offset: i64, whence: c_int) -> i64;
    #[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
    pub fn lseek(fd: c_int, offset: off_t, whence: c_int) -> off_t;
    #[cfg(any(target_os = "linux", target_os = "android"))]
    #[cfg_attr(target_env = "musl", link_name = "lseek")]
    pub fn lseek64(fd: c_int, offset: off64_t, whence: c_int) -> off64_t;
    pub fn malloc(size: usize) -> voidp;
    pub fn memchr(s: voidpc, c: c_int, n: usize) -> voidp;
    #[cfg_attr(windows, link_name = "_open")]
    pub fn open(path: *const c_char, oflag: c_int, ...) -> c_int;
    #[cfg(windows)]
    pub fn _wopen(path: *const u16, oflag: c_int, ...) -> c_int;
    #[cfg(windows)]
    pub fn wcstombs(dest: *mut c_char, source: *const u16, count: usize) -> usize;
    #[cfg(not(windows))]
    pub fn read(fd: c_int, buf: voidp, count: usize) -> isize;
    pub fn snprintf(s: *mut c_char, n: usize, format: *const c_char, ...) -> c_int;
    pub fn strerror(errnum: c_int) -> *mut c_char;
    pub fn strlen(s: *const c_char) -> usize;
    pub fn vsnprintf(s: *mut c_char, n: usize, format: *const c_char, va: VaList) -> c_int;
    #[cfg(not(windows))]
    pub fn write(fd: c_int, buf: voidpc, count: usize) -> isize;
}

/* These two return an int on Windows, so an error would not be negative in a wider type. */
#[cfg(windows)]
pub unsafe fn read(fd: c_int, buf: voidp, count: usize) -> isize {
    unsafe extern "C" {
        fn _read(fd: c_int, buf: voidp, count: c_uint) -> c_int;
    }
    _read(fd, buf, count as c_uint) as isize
}

#[cfg(windows)]
pub unsafe fn write(fd: c_int, buf: voidpc, count: usize) -> isize {
    unsafe extern "C" {
        fn _write(fd: c_int, buf: voidpc, count: c_uint) -> c_int;
    }
    _write(fd, buf, count as c_uint) as isize
}

pub const O_RDONLY: c_int = 0;
pub const O_WRONLY: c_int = 1;
#[cfg(any(target_vendor = "apple", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly"))]
mod flags {
    pub const O_APPEND: i32 = 0x8;
    pub const O_CREAT: i32 = 0x200;
    pub const O_TRUNC: i32 = 0x400;
    pub const O_EXCL: i32 = 0x800;
    pub const O_NONBLOCK: i32 = 0x4;
    #[cfg(target_vendor = "apple")]
    pub const O_CLOEXEC: i32 = 0x1000000;
    #[cfg(target_os = "freebsd")]
    pub const O_CLOEXEC: i32 = 0x100000;
    #[cfg(target_os = "openbsd")]
    pub const O_CLOEXEC: i32 = 0x10000;
    #[cfg(target_os = "netbsd")]
    pub const O_CLOEXEC: i32 = 0x400000;
    #[cfg(target_os = "dragonfly")]
    pub const O_CLOEXEC: i32 = 0x20000;
}
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "emscripten"), not(any(target_arch = "mips", target_arch = "mips32r6", target_arch = "mips64", target_arch = "mips64r6", target_arch = "sparc", target_arch = "sparc64"))))]
mod flags {
    pub const O_APPEND: i32 = 0x400;
    pub const O_CREAT: i32 = 0x40;
    pub const O_TRUNC: i32 = 0x200;
    pub const O_EXCL: i32 = 0x80;
    pub const O_NONBLOCK: i32 = 0x800;
    pub const O_CLOEXEC: i32 = 0x80000;
}
#[cfg(all(target_os = "linux", any(target_arch = "mips", target_arch = "mips32r6", target_arch = "mips64", target_arch = "mips64r6")))]
mod flags {
    pub const O_APPEND: i32 = 0x8;
    pub const O_CREAT: i32 = 0x100;
    pub const O_TRUNC: i32 = 0x200;
    pub const O_EXCL: i32 = 0x400;
    pub const O_NONBLOCK: i32 = 0x80;
    pub const O_CLOEXEC: i32 = 0x80000;
}
#[cfg(all(target_os = "linux", any(target_arch = "sparc", target_arch = "sparc64")))]
mod flags {
    pub const O_APPEND: i32 = 0x8;
    pub const O_CREAT: i32 = 0x200;
    pub const O_TRUNC: i32 = 0x400;
    pub const O_EXCL: i32 = 0x800;
    pub const O_NONBLOCK: i32 = 0x4000;
    pub const O_CLOEXEC: i32 = 0x400000;
}
#[cfg(target_os = "cygwin")]
mod flags {
    pub const O_APPEND: i32 = 0x8;
    pub const O_CREAT: i32 = 0x200;
    pub const O_TRUNC: i32 = 0x400;
    pub const O_EXCL: i32 = 0x800;
    pub const O_NONBLOCK: i32 = 0x4000;
    pub const O_CLOEXEC: i32 = 0x40000;
}
#[cfg(windows)]
mod flags {
    pub const O_APPEND: i32 = 0x8;
    pub const O_CREAT: i32 = 0x100;
    pub const O_TRUNC: i32 = 0x200;
    pub const O_EXCL: i32 = 0x400;
    /* Windows has no such modes. */
    pub const O_NONBLOCK: i32 = 0;
    pub const O_CLOEXEC: i32 = 0;
}
pub use flags::*;
/* These two are 0 on systems that do not need them. */
pub const O_BINARY: c_int = if cfg!(windows) { 0x8000 } else if cfg!(target_os = "cygwin") { 0x10000 } else { 0 };
pub const O_LARGEFILE: c_int = if cfg!(all(any(target_os = "linux", target_os = "android"), target_pointer_width = "32")) {
    if cfg!(target_arch = "arm") {
        0x20000
    } else if cfg!(target_arch = "powerpc") {
        0x10000
    } else if cfg!(target_arch = "sparc") {
        0x40000
    } else if cfg!(any(target_arch = "mips", target_arch = "mips32r6")) {
        0x2000
    } else {
        0x8000
    }
} else {
    0
};

pub const FD_CLOEXEC: c_int = 1;
pub const F_GETFD: c_int = 1;
pub const F_SETFD: c_int = 2;
pub const F_GETFL: c_int = 3;
pub const F_SETFL: c_int = 4;
pub const EAGAIN: c_int = if cfg!(target_os = "emscripten") {
    6
} else if cfg!(any(target_os = "linux", target_os = "android", windows)) {
    11
} else {
    35
};
pub const EWOULDBLOCK: c_int = if cfg!(windows) { 140 } else { EAGAIN };

/* get errno and strerror definition */
#[cfg(not(feature = "no_strerror"))]
pub unsafe fn zstrerror() -> *mut c_char {
    strerror(*errno())
}
#[cfg(feature = "no_strerror")]
pub unsafe fn zstrerror() -> *mut c_char {
    c"stdio error (consult errno)".as_ptr().cast_mut()
}

macro_rules! BLOCKED {
    ($e:expr) => {
        $e == EAGAIN || $e == EWOULDBLOCK
    };
}
pub(crate) use BLOCKED;

/* default memLevel */
pub const DEF_MEM_LEVEL: c_int = if MAX_MEM_LEVEL >= 8 { 8 } else { MAX_MEM_LEVEL };

/* default i/o buffer size -- double this for output when reading (this and
   twice this must be able to fit in an unsigned type) */
#[cfg(not(feature = "with_reduced_mem"))]
pub const GZBUFSIZE: c_uint = 131072;
#[cfg(feature = "with_reduced_mem")]
pub const GZBUFSIZE: c_uint = 8192;

/* upper limit on the requested buffer size; the allocation is three times this,
   so the cap keeps that total well inside an unsigned and far above any size
   that is useful in practice */
pub const GZBUFSIZE_MAX: c_uint = 1 << 30; /* 1 GiB */

/* gzip modes, also provide a little integrity check on the passed structure */
pub const GZ_NONE: c_int = 0;
pub const GZ_READ: c_int = 7247;
pub const GZ_WRITE: c_int = 31153;
pub const GZ_APPEND: c_int = 1; /* mode set to GZ_WRITE after the file is opened */

/* values for gz_state how */
pub const LOOK: c_int = 0;      /* look for a gzip header */
pub const COPY: c_int = 1;      /* copy input directly */
pub const GZIP: c_int = 2;      /* decompress a gzip stream */

/* internal gzip file state data structure */
#[repr(C)]
pub struct gz_state {
        /* exposed contents for gzgetc() */
    pub x: gzFile_s,        /* "x" for exposed */
                            /* x.have: number of bytes available at x.next */
                            /* x.next: next output data to deliver or write */
                            /* x.pos: current position in uncompressed data */
        /* used for both reading and writing */
    pub mode: c_int,        /* see gzip modes above */
    pub fd: c_int,          /* file descriptor */
    pub path: *mut c_char,  /* path or fd for error messages */
    pub size: c_uint,       /* buffer size, zero if not allocated yet */
    pub want: c_uint,       /* requested buffer size, default is GZBUFSIZE */
    pub r#in: *mut c_uchar, /* input buffer (double-sized when writing) */
    pub out: *mut c_uchar,  /* output buffer (double-sized when reading) */
    pub buffers: *mut c_uchar, /* Pointer to the real input/output buffer allocation */
    pub direct: c_int,      /* 0 if processing gzip, 1 if transparent */
        /* just for reading */
    pub junk: c_int,        /* -1 = start, 1 = junk candidate, 0 = in gzip */
    pub how: c_int,         /* 0: get header, 1: copy, 2: decompress */
    pub again: c_int,       /* true if EAGAIN or EWOULDBLOCK on last i/o */
    pub start: z_off64_t,   /* where the gzip data started, for rewinding */
    pub eof: c_int,         /* true if end of input file reached */
    pub past: c_int,        /* true if read requested past end */
        /* just for writing */
    pub level: c_int,       /* compression level */
    pub strategy: c_int,    /* compression strategy */
    pub reset: c_int,       /* true if a reset is pending after a Z_FINISH */
        /* seek request */
    pub skip: z_off64_t,    /* amount to skip (already rewound if backwards) */
        /* error information */
    pub err: c_int,         /* error code */
    pub msg: *mut c_char,   /* error message */
        /* zlib inflate or deflate stream */
    pub strm: z_stream,     /* stream structure in-place (not a pointer) */
}

/* shared functions */
pub use crate::gzlib::{gz_buffer_alloc, gz_buffer_free, gz_error, gz_state_free};

/* GT_OFF(x), where x is an unsigned value, is true if x > maximum z_off64_t
   value -- needed when comparing unsigned to z_off64_t, which is signed
   (possible z_off64_t types off_t, off64_t, and long are all signed) */
macro_rules! GT_OFF {
    ($x:expr) => {
        size_of::<c_int>() == size_of::<z_off64_t>() && $x > c_int::MAX as c_uint
    };
}
pub(crate) use GT_OFF;

/* largest value representable in z_off64_t */
pub const GZ_OFF_MAX: z_off64_t = (((1 as z_off64_t) << (size_of::<z_off64_t>() * 8 - 2)) - 1) * 2 + 1;
