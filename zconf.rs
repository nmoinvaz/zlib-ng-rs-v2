/* zconf.rs -- configuration of the zlib compression library
 * Copyright (C) 1995 Jean-loup Gailly.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* $Id: zconf.h,v 1.12 1995/05/03 17:27:12 jloup Exp $ */

use core::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

/*
     The library does not install any signal handler. It is recommended to
  add at least a handler for SIGSEGV when decompressing; the library checks
  the consistency of the input data whenever possible but may go nuts
  for some forms of corrupted input.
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

/* Maximum value for windowBits in deflateInit2 and inflateInit2 */
pub const MAX_WBITS: c_int = 15; /* 32K LZ77 window */

/* The memory requirements for deflate are (in bytes):
            1 << (windowBits+2)   +  1 << (memLevel+9)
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

pub type voidpf = *mut c_void;
pub type voidp = *mut c_void;
