/* zconf.rs -- configuration of the zlib compression library
 * Copyright (C) 1995 Jean-loup Gailly.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* $Id: zconf.h,v 1.10 1995/04/30 19:27:14 jloup Exp $ */

use core::ffi::{c_int, c_uint, c_ulong, c_void};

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
#[cfg(feature = "maxseg_64k")]
pub const MAX_MEM_LEVEL: c_int = 8;
#[cfg(not(feature = "maxseg_64k"))]
pub const MAX_MEM_LEVEL: c_int = 9;

pub const MAX_WBITS: c_int = 15; /* 32K LZ77 window */

                        /* Type declarations */

pub type Byte = u8;       /* 8 bits */
pub type uInt = c_uint;   /* 16 bits or more */
pub type uLong = c_ulong; /* 32 bits or more */
pub type voidp = *mut c_void;
