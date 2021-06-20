/* crc32.rs -- compute the CRC-32 of a data stream
 * Copyright (C) 1995-2006, 2010, 2011, 2012, 2016, 2018 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * Thanks to Rodney Brown <rbrown64@csc.com.au> for his contribution of faster
 * CRC methods: exclusive-oring 32 bits of data at a time, and pre-computing
 * tables for updating the shift register in one step with three exclusive-ors
 * instead of four steps with four exclusive-ors.  This results in about a
 * factor of two increase in speed on a Power PC G4 (PPC7455) using gcc -O3.
 */

use crate::crc32_tbl::*;
#[cfg(feature = "x86_pclmulqdq_crc")]
use crate::crc_folding::*;
use crate::deflate::deflate_state;
use crate::functable::functable;
#[cfg(feature = "x86_pclmulqdq_crc")]
use crate::x86::{x86_check_features, x86_cpu_has_pclmulqdq};
use crate::zutil::*;
#[cfg(feature = "x86_pclmulqdq_crc")]
use core::ffi::c_long;
#[cfg(any(feature = "x86_pclmulqdq_crc", feature = "zlib_compat"))]
use core::ffi::c_uint;
use core::ffi::{c_uchar, c_ulong};
use core::ptr::copy_nonoverlapping;

/* =========================================================================
 * This function can be used by asm versions of crc32()
 */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_get_crc_table"))]
pub unsafe extern "C" fn get_crc_table() -> *const u32 {
    &raw const crc_table as *const u32
}

/* ========================================================================= */
#[cfg(feature = "zlib_compat")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn crc32_z(crc: c_ulong, buf: *const c_uchar, len: usize) -> c_ulong {
    if buf.is_null() {
        return 0;
    }

    (functable.get().crc32)(crc as u32, buf, len as u64) as c_ulong
}
#[cfg(not(feature = "zlib_compat"))]
#[unsafe(export_name = "zng_crc32_z")]
pub unsafe extern "C" fn crc32_z(crc: u32, buf: *const c_uchar, len: usize) -> u32 {
    if buf.is_null() {
        return 0;
    }

    (functable.get().crc32)(crc, buf, len as u64)
}

/* ========================================================================= */
pub unsafe fn crc32_generic(mut crc: u32, mut buf: *const c_uchar, mut len: u64) -> u32 {
    macro_rules! DO1 {
        () => {
            crc = crc_table[0][((crc ^ *buf as u32) & 0xff) as usize] as u32 ^ (crc >> 8);
            buf = buf.add(1);
        };
    }
    #[cfg(feature = "unroll_more")]
    macro_rules! DO8 { () => { DO1!(); DO1!(); DO1!(); DO1!(); DO1!(); DO1!(); DO1!(); DO1!(); }; }
    #[cfg(not(feature = "unroll_more"))]
    macro_rules! DO4 { () => { DO1!(); DO1!(); DO1!(); DO1!(); }; }

    crc = crc ^ 0xffffffff;

    #[cfg(feature = "unroll_more")]
    while len >= 8 {
        DO8!();
        len -= 8;
    }
    #[cfg(not(feature = "unroll_more"))]
    while len >= 4 {
        DO4!();
        len -= 4;
    }

    while len != 0 {
        DO1!();
        len -= 1;
    }
    crc ^ 0xffffffff
}

#[cfg(feature = "zlib_compat")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn crc32(crc: c_ulong, buf: *const c_uchar, len: c_uint) -> c_ulong {
    crc32_z(crc as u32 as c_ulong, buf, len as usize)
}
#[cfg(not(feature = "zlib_compat"))]
#[unsafe(export_name = "zng_crc32")]
pub unsafe extern "C" fn crc32(crc: u32, buf: *const c_uchar, len: u32) -> u32 {
    crc32_z(crc, buf, len as usize)
}

/* ========================================================================= */
#[cfg(target_endian = "little")]
pub unsafe fn crc32_little(crc: u32, mut buf: *const c_uchar, mut len: u64) -> u32 {
    let mut c: u32;
    let mut buf4: *const u32;

    macro_rules! DOLIT4 {
        () => {
            c ^= *buf4;
            buf4 = buf4.add(1);
            c = crc_table[3][(c & 0xff) as usize] ^ crc_table[2][((c >> 8) & 0xff) as usize] ^
                crc_table[1][((c >> 16) & 0xff) as usize] ^ crc_table[0][(c >> 24) as usize];
        };
    }
    #[cfg(feature = "unroll_more")]
    macro_rules! DOLIT32 { () => { DOLIT4!(); DOLIT4!(); DOLIT4!(); DOLIT4!(); DOLIT4!(); DOLIT4!(); DOLIT4!(); DOLIT4!(); }; }

    c = crc;
    c = !c;
    while len != 0 && buf as usize & 3 != 0 {
        c = crc_table[0][((c ^ *buf as u32) & 0xff) as usize] ^ (c >> 8);
        buf = buf.add(1);
        len -= 1;
    }

    buf4 = buf as *const u32;

    #[cfg(feature = "unroll_more")]
    while len >= 32 {
        DOLIT32!();
        len -= 32;
    }

    while len >= 4 {
        DOLIT4!();
        len -= 4;
    }
    buf = buf4 as *const c_uchar;

    while len != 0 {
        c = crc_table[0][((c ^ *buf as u32) & 0xff) as usize] ^ (c >> 8);
        buf = buf.add(1);
        len -= 1;
    }
    c = !c;
    c
}

/* ========================================================================= */
#[cfg(target_endian = "big")]
pub unsafe fn crc32_big(crc: u32, mut buf: *const c_uchar, mut len: u64) -> u32 {
    let mut c: u32;
    let mut buf4: *const u32;

    macro_rules! DOBIG4 {
        () => {
            c ^= *buf4;
            buf4 = buf4.add(1);
            c = crc_table[4][(c & 0xff) as usize] ^ crc_table[5][((c >> 8) & 0xff) as usize] ^
                crc_table[6][((c >> 16) & 0xff) as usize] ^ crc_table[7][(c >> 24) as usize];
        };
    }
    macro_rules! DOBIG32 { () => { DOBIG4!(); DOBIG4!(); DOBIG4!(); DOBIG4!(); DOBIG4!(); DOBIG4!(); DOBIG4!(); DOBIG4!(); }; }

    c = ZSWAP32!(crc) as u32;
    c = !c;
    while len != 0 && buf as usize & 3 != 0 {
        c = crc_table[4][((c >> 24) ^ *buf as u32) as usize] ^ (c << 8);
        buf = buf.add(1);
        len -= 1;
    }

    buf4 = buf as *const u32;

    #[cfg(feature = "unroll_more")]
    while len >= 32 {
        DOBIG32!();
        len -= 32;
    }

    while len >= 4 {
        DOBIG4!();
        len -= 4;
    }
    buf = buf4 as *const c_uchar;

    while len != 0 {
        c = crc_table[4][((c >> 24) ^ *buf as u32) as usize] ^ (c << 8);
        buf = buf.add(1);
        len -= 1;
    }
    c = !c;
    ZSWAP32!(c)
}

#[cfg(feature = "x86_pclmulqdq_crc")]
pub unsafe fn crc_finalize(s: *mut deflate_state) {
    if x86_cpu_has_pclmulqdq != 0 {
        (*(*s).strm).adler = crc_fold_512to32(&raw mut (*s).crc0 as *mut c_uint) as _;
    }
}

pub unsafe fn crc_reset(s: *mut deflate_state) {
    #[cfg(feature = "x86_pclmulqdq_crc")]
    {
        x86_check_features();
        if x86_cpu_has_pclmulqdq != 0 {
            (*(*s).strm).adler = crc_fold_init(&raw mut (*s).crc0 as *mut c_uint) as _;
            return;
        }
    }
    (*(*s).strm).adler = crc32(0, core::ptr::null(), 0) as _;
}

pub unsafe fn copy_with_crc(strm: *mut z_stream, dst: *mut c_uchar, size: c_ulong) {
    #[cfg(feature = "x86_pclmulqdq_crc")]
    if x86_cpu_has_pclmulqdq != 0 {
        crc_fold_copy(&raw mut (*((*strm).state as *mut deflate_state)).crc0 as *mut c_uint, dst, (*strm).next_in, size as c_long);
        return;
    }
    copy_nonoverlapping((*strm).next_in, dst, size as usize);
    (*strm).adler = crc32((*strm).adler as _, dst, size as u32) as _;
}
