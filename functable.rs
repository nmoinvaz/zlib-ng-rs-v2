/* functable.rs -- Struct containing function pointers to optimized functions
 * Copyright (C) 2017 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
/* functable.rs -- Choose relevant optimized functions at runtime
 * Copyright (C) 2017 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32::adler32_c;
#[cfg(all(
    any(target_arch = "arm", target_arch = "aarch64"),
    target_feature = "neon",
    feature = "arm_neon_adler32"
))]
use crate::adler32_neon::adler32_neon;
#[cfg(target_endian = "big")]
use crate::crc32::crc32_big;
use crate::crc32::crc32_generic;
#[cfg(feature = "dynamic_crc_table")]
use crate::crc32::{crc_table_empty, make_crc_table};
#[cfg(target_endian = "little")]
use crate::crc32::crc32_little;
#[cfg(all(any(target_arch = "arm", all(target_arch = "aarch64", target_feature = "crc")), feature = "arm_acle_crc_hash"))]
use crate::crc32_acle::crc32_acle;
use crate::deflate::*;
use crate::insert_string::{insert_string_c, quick_insert_string_c};
#[cfg(all(any(target_arch = "arm", all(target_arch = "aarch64", target_feature = "crc")), feature = "arm_acle_crc_hash"))]
use crate::insert_string_acle::{insert_string_acle, quick_insert_string_acle};
#[cfg(feature = "x86_sse42_crc_hash")]
use crate::insert_string_sse::{insert_string_sse4, quick_insert_string_sse4};
#[cfg(feature = "x86_avx2")]
use crate::slide_avx::slide_hash_avx2;
#[cfg(all(any(target_arch = "arm", target_arch = "aarch64"), target_feature = "neon", feature = "arm_neon_slidehash"))]
use crate::slide_neon::slide_hash_neon;
#[cfg(feature = "x86_sse2")]
use crate::slide_sse::slide_hash_sse2;
#[cfg(feature = "x86_cpuid")]
use crate::x86::*;
use core::ffi::{c_int, c_uchar, c_uint, c_void};
use std::cell::Cell;

#[derive(Clone, Copy)]
pub struct functable_s {
    pub insert_string: unsafe fn(s: *mut deflate_state, str: Pos, count: c_uint) -> Pos,
    pub quick_insert_string: unsafe fn(s: *mut deflate_state, str: Pos) -> Pos,
    pub adler32: unsafe fn(adler: u32, buf: *const c_uchar, len: usize) -> u32,
    pub crc32: unsafe fn(crc: u32, buf: *const c_uchar, len: u64) -> u32,
    pub slide_hash: unsafe fn(s: *mut deflate_state),
}

thread_local! {
    pub static functable: Cell<functable_s> = const {
        Cell::new(functable_s {
            insert_string: insert_string_stub,
            quick_insert_string: quick_insert_string_stub,
            adler32: adler32_stub,
            crc32: crc32_stub,
            slide_hash: slide_hash_stub,
        })
    };
}

unsafe fn cpu_check_features() {
    static mut features_checked: c_int = 0;
    if features_checked != 0 {
        return;
    }
    #[cfg(feature = "x86_cpuid")]
    x86_check_features();
    #[cfg(feature = "arm_cpuid")]
    crate::arm::arm_check_features();
    features_checked = 1;
}

/* stub functions */
unsafe fn insert_string_stub(s: *mut deflate_state, str: Pos, count: c_uint) -> Pos {
    let mut table: functable_s = functable.get();
    // Initialize default
    table.insert_string = insert_string_c;
    cpu_check_features();

    #[cfg(feature = "x86_sse42_crc_hash")]
    if x86_cpu_has_sse42 != 0 {
        table.insert_string = insert_string_sse4;
    }
    #[cfg(all(any(target_arch = "arm", all(target_arch = "aarch64", target_feature = "crc")), feature = "arm_acle_crc_hash"))]
    if crate::arm::arm_cpu_has_crc32 != 0 {
        table.insert_string = insert_string_acle;
    }

    functable.set(table);
    (table.insert_string)(s, str, count)
}

unsafe fn quick_insert_string_stub(s: *mut deflate_state, str: Pos) -> Pos {
    let mut table: functable_s = functable.get();
    table.quick_insert_string = quick_insert_string_c;

    #[cfg(feature = "x86_sse42_crc_hash")]
    if x86_cpu_has_sse42 != 0 {
        table.quick_insert_string = quick_insert_string_sse4;
    }
    #[cfg(all(any(target_arch = "arm", all(target_arch = "aarch64", target_feature = "crc")), feature = "arm_acle_crc_hash"))]
    if crate::arm::arm_cpu_has_crc32 != 0 {
        table.quick_insert_string = quick_insert_string_acle;
    }

    functable.set(table);
    (table.quick_insert_string)(s, str)
}

unsafe fn slide_hash_stub(s: *mut deflate_state) {
    let mut table: functable_s = functable.get();
    table.slide_hash = slide_hash_c;
    cpu_check_features();

    #[cfg(feature = "x86_sse2")]
    if cfg!(any(target_arch = "x86_64", feature = "x86_nocheck_sse2")) || x86_cpu_has_sse2 != 0 {
        table.slide_hash = slide_hash_sse2;
    }
    #[cfg(all(any(target_arch = "arm", target_arch = "aarch64"), target_feature = "neon", feature = "arm_neon_slidehash"))]
    if cfg!(feature = "arm_nocheck_neon") || crate::arm::arm_cpu_has_neon != 0 {
        table.slide_hash = slide_hash_neon;
    }
    #[cfg(feature = "x86_avx2")]
    if x86_cpu_has_avx2 != 0 {
        table.slide_hash = slide_hash_avx2;
    }

    functable.set(table);
    (table.slide_hash)(s)
}

unsafe fn adler32_stub(adler: u32, buf: *const c_uchar, len: usize) -> u32 {
    let mut table: functable_s = functable.get();
    // Initialize default
    table.adler32 = adler32_c;
    cpu_check_features();

    #[cfg(all(
        any(target_arch = "arm", target_arch = "aarch64"),
        target_feature = "neon",
        feature = "arm_neon_adler32"
    ))]
    if cfg!(feature = "arm_nocheck_neon") || crate::arm::arm_cpu_has_neon != 0 {
        table.adler32 = adler32_neon;
    }

    functable.set(table);
    (table.adler32)(adler, buf, len)
}

unsafe fn crc32_stub(crc: u32, buf: *const c_uchar, len: u64) -> u32 {
    let mut table: functable_s = functable.get();
    Assert!(size_of::<u64>() >= size_of::<usize>(), c"crc32_z takes size_t but internally we have a uint64_t len");
    /* return a function pointer for optimized arches here after a capability test */

    #[cfg(feature = "dynamic_crc_table")]
    if (&raw const crc_table_empty).read_volatile() {
        make_crc_table();
    }
    cpu_check_features();

    if size_of::<*const c_void>() == size_of::<isize>() {
        #[cfg(target_endian = "little")]
        {
            table.crc32 = crc32_little;
            #[cfg(all(any(target_arch = "arm", all(target_arch = "aarch64", target_feature = "crc")), feature = "arm_acle_crc_hash"))]
            if crate::arm::arm_cpu_has_crc32 != 0 {
                table.crc32 = crc32_acle;
            }
        }
        #[cfg(target_endian = "big")]
        {
            table.crc32 = crc32_big;
        }
    } else {
        table.crc32 = crc32_generic;
    }

    functable.set(table);
    (table.crc32)(crc, buf, len)
}
