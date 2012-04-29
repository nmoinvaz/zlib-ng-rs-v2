/* zconf.rs -- configuration of the zlib compression library
 * Copyright (C) 1995-2012 Jean-loup Gailly.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* @(#) $Id$ */

use core::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

/*
 * If you *really* need a unique prefix for all types and library functions,
 * compile with -DZ_PREFIX. The "standard" zlib should be compiled without it.
 * Even better than compiling with -DZ_PREFIX would be to use configure to set
 * this permanently in zconf.h using "./configure --zprefix".
 */

/*
 * Compile with the maxseg_64k feature if the alloc function cannot allocate more
 * than 64k bytes at a time (needed on systems with 16-bit int).
 */
/* Maximum value for memLevel in deflateInit2 */
#[cfg(feature = "maxseg_64k")]
pub const MAX_MEM_LEVEL: c_int = 8;
#[cfg(not(feature = "maxseg_64k"))]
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
 that is, 32K for windowBits=15 (default value) plus a few kilobytes
 for small objects.
*/

                        /* Type declarations */

pub type Byte = u8;       /* 8 bits */
pub type uInt = c_uint;   /* 16 bits or more */
pub type uLong = c_ulong; /* 32 bits or more */

pub type Bytef = Byte;
pub type charf = c_char;
pub type intf = c_int;
pub type uIntf = uInt;
pub type uLongf = uLong;

pub type voidpc = *const c_void;
pub type voidpf = *mut c_void;
pub type voidp = *mut c_void;

/* four bytes, except when the C sources cannot use limits.rs to find such a type */
#[cfg(not(feature = "z_solo"))]
pub type z_crc_t = c_uint;
#[cfg(feature = "z_solo")]
pub type z_crc_t = c_ulong;

#[cfg(not(feature = "z_solo"))]
pub const SEEK_SET: c_int = 0; /* Seek from beginning of file.  */
#[cfg(not(feature = "z_solo"))]
pub const SEEK_CUR: c_int = 1; /* Seek from current position.  */
#[cfg(not(feature = "z_solo"))]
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
