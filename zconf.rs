/* zconf.rs -- configuration of the zlib compression library
 * Copyright (C) 1995-2016 Jean-loup Gailly, Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* @(#) $Id$ */

use core::ffi::{c_char, c_int, c_long, c_uchar, c_uint, c_ulong, c_void};

#[cfg(feature = "zlib_compat")]
#[macro_export]
macro_rules! PREFIX2 {
    (VERSION) => { $crate::zlib::ZLIB_VERSION };
    (VERNUM) => { $crate::zlib::ZLIB_VERNUM };
}
#[cfg(not(feature = "zlib_compat"))]
#[macro_export]
macro_rules! PREFIX2 {
    (VERSION) => { $crate::zlib::ZLIBNG_VERSION };
    (VERNUM) => { $crate::zlib::ZLIBNG_VERNUM };
}
#[cfg(feature = "zlib_compat")]
pub use crate::zutil::zlibVersion as zVersion;
#[cfg(not(feature = "zlib_compat"))]
pub use crate::zutil::zlibng_version as zVersion;

/* Maximum value for memLevel in deflateInit2 */
pub const MAX_MEM_LEVEL: c_int = 9;

/* Maximum value for windowBits in deflateInit2 and inflateInit2.
 * WARNING: reducing MAX_WBITS makes minigzip unable to extract .gz files
 * created by gzip. (Files created by minigzip can still be extracted by
 * gzip.)
 */
pub const MAX_WBITS: c_int = 15; /* 32K LZ77 window */

/* The memory requirements for deflate are (in bytes):
            (1 << (windowBits+2)) +  (1 << (memLevel+9))
 that is: 128K for windowBits=15  +  128K for memLevel = 8  (default values)
 plus a few kilobytes for small objects. For example, if you want to reduce
 the default memory requirements from 256K to 128K, compile with
     make CFLAGS="-O -DMAX_WBITS=14 -DMAX_MEM_LEVEL=7"
 Of course this will generally degrade compression (there's no free lunch).

   The memory requirements for inflate are (in bytes) 1 << windowBits
 that is, 32K for windowBits=15 (default value) plus about 7 kilobytes
 for small objects.
*/

                        /* Type declarations */

/* For something that still uses them. */
pub type Byte = c_uchar;
pub type Bytef = c_uchar;

pub type uInt = c_uint;   /* 16 bits or more */
pub type uLong = c_ulong; /* 32 bits or more */

pub type charf = c_char;
pub type intf = c_int;
pub type uIntf = uInt;
pub type uLongf = uLong;

pub type voidpc = *const c_void;
pub type voidpf = *mut c_void;
pub type voidp = *mut c_void;

#[cfg(any(feature = "zlib_compat", feature = "with_gzfileop"))]
pub const SEEK_SET: c_int = 0; /* Seek from beginning of file.  */
#[cfg(any(feature = "zlib_compat", feature = "with_gzfileop"))]
pub const SEEK_CUR: c_int = 1; /* Seek from current position.  */
#[cfg(any(feature = "zlib_compat", feature = "with_gzfileop"))]
pub const SEEK_END: c_int = 2; /* Set file pointer to EOF plus "offset" */
pub type z_off_t = c_long;

/* Only some C libraries have this. */
#[cfg(all(feature = "_largefile64_source", any(target_os = "linux", target_os = "android")))]
pub type off64_t = i64;

#[cfg(all(feature = "_largefile64_source", any(target_os = "linux", target_os = "android")))]
pub type z_off64_t = off64_t;
#[cfg(windows)]
pub type z_off64_t = i64;
#[cfg(not(any(all(feature = "_largefile64_source", any(target_os = "linux", target_os = "android")), windows)))]
pub type z_off64_t = z_off_t;
