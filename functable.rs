/* functable.rs -- Struct containing function pointers to optimized functions
 * Copyright (C) 2017 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
/* functable.rs -- Choose relevant optimized functions at runtime
 * Copyright (C) 2017 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32::adler32_c;
#[cfg(all(any(target_arch = "arm", target_arch = "aarch64"), target_feature = "neon", not(target_env = "msvc")))]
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
    pub fill_window: Option<unsafe fn(s: *mut deflate_state)>,
    pub insert_string: Option<unsafe fn(s: *mut deflate_state, str: Pos, count: c_uint) -> Pos>,
    pub adler32: Option<unsafe fn(adler: u32, buf: *const c_uchar, len: usize) -> u32>,
}
pub static mut functable: functable_s = functable_s { fill_window: None, insert_string: None, adler32: None };

/* =========================================================================
 * Initialize functable
 */
pub unsafe fn functableInit() {
    // Initialize defaults
    functable.insert_string = Some(insert_string_c);
    functable.fill_window = Some(fill_window_c);
    functable.adler32 = Some(adler32_c);

    // insert_string
    #[cfg(feature = "x86_sse4_2_crc_hash")]
    if x86_cpu_has_sse42 != 0 {
        functable.insert_string = Some(insert_string_sse);
    }
    #[cfg(feature = "arm_acle_crc_hash")]
    {
        functable.insert_string = Some(insert_string_acle);
    }

    // fill_window
    #[cfg(feature = "x86_sse2_fill_window")]
    if cfg!(feature = "x86_nocheck_sse2") || x86_cpu_has_sse2 != 0 {
        functable.fill_window = Some(fill_window_sse);
    }
    #[cfg(any(target_arch = "arm", all(target_arch = "aarch64", not(target_env = "msvc"))))]
    {
        functable.fill_window = Some(fill_window_arm);
    }

    // adler32
    #[cfg(all(any(target_arch = "arm", target_arch = "aarch64"), target_feature = "neon", not(target_env = "msvc")))]
    {
        functable.adler32 = Some(adler32_neon);
    }
}
