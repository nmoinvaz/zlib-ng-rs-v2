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
    not(target_env = "msvc"),
    feature = "arm_neon_adler32"
))]
use crate::adler32_neon::adler32_neon;
use crate::deflate::*;
use crate::deflate_p::*;
#[cfg(any(target_arch = "arm", all(target_arch = "aarch64", not(target_env = "msvc"))))]
use crate::fill_window_arm::fill_window_arm;
#[cfg(feature = "x86_sse2_fill_window")]
use crate::fill_window_sse::fill_window_sse;
#[cfg(feature = "arm_acle_crc_hash")]
use crate::insert_string_acle::insert_string_acle;
#[cfg(feature = "x86_sse4_2_crc_hash")]
use crate::insert_string_sse::insert_string_sse;
#[cfg(feature = "x86_cpuid")]
use crate::x86::*;
use core::ffi::{c_uchar, c_uint};

pub struct functable_s {
    pub fill_window: unsafe fn(s: *mut deflate_state),
    pub insert_string: unsafe fn(s: *mut deflate_state, str: Pos, count: c_uint) -> Pos,
    pub adler32: unsafe fn(adler: u32, buf: *const c_uchar, len: usize) -> u32,
}

pub static mut functable: functable_s =
    functable_s { fill_window: fill_window_stub, insert_string: insert_string_stub, adler32: adler32_stub };

/* stub functions */
unsafe fn insert_string_stub(s: *mut deflate_state, str: Pos, count: c_uint) -> Pos {
    // Initialize default
    functable.insert_string = insert_string_c;

    #[cfg(feature = "x86_sse4_2_crc_hash")]
    if x86_cpu_has_sse42 != 0 {
        functable.insert_string = insert_string_sse;
    }
    #[cfg(feature = "arm_acle_crc_hash")]
    {
        functable.insert_string = insert_string_acle;
    }

    (functable.insert_string)(s, str, count)
}

unsafe fn fill_window_stub(s: *mut deflate_state) {
    // Initialize default
    functable.fill_window = fill_window_c;

    #[cfg(feature = "x86_sse2_fill_window")]
    if cfg!(feature = "x86_nocheck_sse2") || x86_cpu_has_sse2 != 0 {
        functable.fill_window = fill_window_sse;
    }
    #[cfg(any(target_arch = "arm", all(target_arch = "aarch64", not(target_env = "msvc"))))]
    {
        functable.fill_window = fill_window_arm;
    }

    (functable.fill_window)(s)
}

unsafe fn adler32_stub(adler: u32, buf: *const c_uchar, len: usize) -> u32 {
    // Initialize default
    functable.adler32 = adler32_c;

    #[cfg(all(
        any(target_arch = "arm", target_arch = "aarch64"),
        target_feature = "neon",
        not(target_env = "msvc"),
        feature = "arm_neon_adler32"
    ))]
    {
        functable.adler32 = adler32_neon;
    }

    (functable.adler32)(adler, buf, len)
}
