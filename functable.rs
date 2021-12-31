/* functable.rs -- Struct containing function pointers to optimized functions
 * Copyright (C) 2017 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
/* functable.rs -- Choose relevant optimized functions at runtime
 * Copyright (C) 2017 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32::adler32_c;
#[cfg(feature = "x86_avx2_adler32")]
use crate::adler32_avx::adler32_avx2;
#[cfg(feature = "x86_avx512_adler32")]
use crate::adler32_avx512::adler32_avx512;
#[cfg(feature = "x86_avx512vnni_adler32")]
use crate::adler32_avx512_vnni::adler32_avx512_vnni;
#[cfg(feature = "arm_neon_adler32")]
use crate::adler32_neon::adler32_neon;
#[cfg(feature = "power8_vsx_adler32")]
use crate::adler32_power8::adler32_power8;
#[cfg(feature = "x86_ssse3_adler32")]
use crate::adler32_ssse3::adler32_ssse3;
#[cfg(feature = "ppc_vmx_adler32")]
use crate::adler32_vmx::adler32_vmx;
use crate::chunkset::*;
#[cfg(feature = "x86_avx_chunkset")]
use crate::chunkset_avx::*;
#[cfg(feature = "arm_neon_chunkset")]
use crate::chunkset_neon::*;
#[cfg(feature = "power8_vsx_chunkset")]
use crate::chunkset_power8::*;
#[cfg(feature = "x86_sse2_chunkset")]
use crate::chunkset_sse::*;
use crate::compare258::*;
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
use crate::compare258_avx::{compare258_unaligned_avx2, longest_match_slow_unaligned_avx2, longest_match_unaligned_avx2};
#[cfg(feature = "x86_sse42_cmp_str")]
use crate::compare258_sse::{compare258_unaligned_sse4, longest_match_slow_unaligned_sse4, longest_match_unaligned_sse4};
#[cfg(target_endian = "big")]
use crate::crc32::crc32_big;
use crate::crc32::crc32_generic;
#[cfg(target_endian = "little")]
use crate::crc32::crc32_little;
#[cfg(feature = "arm_acle_crc_hash")]
use crate::crc32_acle::crc32_acle;
use crate::crc32_fold::*;
#[cfg(feature = "x86_pclmulqdq_crc")]
use crate::crc32_fold_pclmulqdq::*;
#[cfg(feature = "power8_vsx_crc32")]
use crate::crc32_power8::crc32_power8;
#[cfg(feature = "s390_crc32_vx")]
use crate::crc32_vx::s390_crc32_vx;
use crate::deflate::*;
use crate::insert_string::{insert_string_c, quick_insert_string_c, update_hash_c};
#[cfg(feature = "arm_acle_crc_hash")]
use crate::insert_string_acle::{insert_string_acle, quick_insert_string_acle, update_hash_acle};
#[cfg(feature = "x86_sse42_crc_hash")]
use crate::insert_string_sse::{insert_string_sse4, quick_insert_string_sse4, update_hash_sse4};
#[cfg(feature = "x86_avx2")]
use crate::slide_hash_avx::slide_hash_avx2;
use crate::slide_hash::slide_hash_c;
#[cfg(all(any(target_arch = "arm", target_arch = "aarch64"), target_feature = "neon", feature = "arm_neon_slidehash"))]
use crate::slide_hash_neon::slide_hash_neon;
#[cfg(feature = "power8_vsx_slidehash")]
use crate::slide_hash_power8::slide_hash_power8;
#[cfg(feature = "x86_sse2")]
use crate::slide_hash_sse::slide_hash_sse2;
#[cfg(feature = "ppc_vmx_slidehash")]
use crate::slide_hash_vmx::slide_hash_vmx;
#[cfg(feature = "x86_features")]
use crate::x86::*;
use core::ffi::{c_int, c_uchar, c_uint, c_void};
use std::cell::Cell;

#[derive(Clone, Copy)]
pub struct functable_s {
    pub update_hash: unsafe fn(s: *mut deflate_state, h: u32, val: u32) -> u32,
    pub insert_string: unsafe fn(s: *mut deflate_state, str: u32, count: u32),
    pub quick_insert_string: unsafe fn(s: *mut deflate_state, str: u32) -> Pos,
    pub adler32: unsafe fn(adler: u32, buf: *const c_uchar, len: usize) -> u32,
    pub crc32: unsafe fn(crc: u32, buf: *const c_uchar, len: u64) -> u32,
    pub crc32_fold_reset: unsafe fn(crc: *mut crc32_fold) -> u32,
    pub crc32_fold_copy: unsafe fn(crc: *mut crc32_fold, dst: *mut u8, src: *const u8, len: usize),
    pub crc32_fold_final: unsafe fn(crc: *mut crc32_fold) -> u32,
    pub slide_hash: unsafe fn(s: *mut deflate_state),
    pub compare258: unsafe fn(src0: *const c_uchar, src1: *const c_uchar) -> u32,
    pub longest_match: unsafe fn(s: *mut deflate_state, cur_match: Pos) -> u32,
    pub longest_match_slow: unsafe fn(s: *mut deflate_state, cur_match: Pos) -> u32,
    pub chunksize: unsafe fn() -> u32,
    pub chunkcopy: unsafe fn(out: *mut u8, from: *const u8, len: c_uint) -> *mut u8,
    pub chunkcopy_safe: unsafe fn(out: *mut u8, from: *const u8, len: c_uint, safe: *mut u8) -> *mut u8,
    pub chunkunroll: unsafe fn(out: *mut u8, dist: &mut c_uint, len: &mut c_uint) -> *mut u8,
    pub chunkmemset: unsafe fn(out: *mut u8, dist: c_uint, len: c_uint) -> *mut u8,
    pub chunkmemset_safe: unsafe fn(out: *mut u8, dist: c_uint, len: c_uint, left: c_uint) -> *mut u8,
}

unsafe fn cpu_check_features() {
    static mut features_checked: c_int = 0;
    if features_checked != 0 {
        return;
    }
    #[cfg(feature = "x86_features")]
    x86_check_features();
    #[cfg(feature = "arm_features")]
    crate::arm::arm_check_features();
    #[cfg(any(feature = "ppc_features", feature = "power_features"))]
    crate::power::power_check_features();
    #[cfg(feature = "s390_features")]
    crate::s390::s390_check_features();
    features_checked = 1;
}

/* stub functions */
unsafe fn update_hash_stub(s: *mut deflate_state, h: u32, val: u32) -> u32 {
    let mut table: functable_s = functable.get();
    // Initialize default
    table.update_hash = update_hash_c;
    cpu_check_features();

    #[cfg(feature = "x86_sse42_crc_hash")]
    if x86_cpu_has_sse42 != 0 {
        table.update_hash = update_hash_sse4;
    }
    #[cfg(feature = "arm_acle_crc_hash")]
    if crate::arm::arm_cpu_has_crc32 != 0 {
        table.update_hash = update_hash_acle;
    }

    functable.set(table);
    (table.update_hash)(s, h, val)
}

unsafe fn insert_string_stub(s: *mut deflate_state, str: u32, count: u32) {
    let mut table: functable_s = functable.get();
    // Initialize default
    table.insert_string = insert_string_c;
    cpu_check_features();

    #[cfg(feature = "x86_sse42_crc_hash")]
    if x86_cpu_has_sse42 != 0 {
        table.insert_string = insert_string_sse4;
    }
    #[cfg(feature = "arm_acle_crc_hash")]
    if crate::arm::arm_cpu_has_crc32 != 0 {
        table.insert_string = insert_string_acle;
    }

    functable.set(table);
    (table.insert_string)(s, str, count);
}

unsafe fn quick_insert_string_stub(s: *mut deflate_state, str: u32) -> Pos {
    let mut table: functable_s = functable.get();
    table.quick_insert_string = quick_insert_string_c;

    #[cfg(feature = "x86_sse42_crc_hash")]
    if x86_cpu_has_sse42 != 0 {
        table.quick_insert_string = quick_insert_string_sse4;
    }
    #[cfg(feature = "arm_acle_crc_hash")]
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
    #[cfg(feature = "ppc_vmx_slidehash")]
    if crate::power::power_cpu_has_altivec != 0 {
        table.slide_hash = slide_hash_vmx;
    }
    #[cfg(feature = "power8_vsx_slidehash")]
    if crate::power::power_cpu_has_arch_2_07 != 0 {
        table.slide_hash = slide_hash_power8;
    }

    functable.set(table);
    (table.slide_hash)(s)
}

unsafe fn adler32_stub(adler: u32, buf: *const c_uchar, len: usize) -> u32 {
    let mut table: functable_s = functable.get();
    // Initialize default
    table.adler32 = adler32_c;
    cpu_check_features();

    #[cfg(feature = "arm_neon_adler32")]
    if cfg!(feature = "arm_nocheck_neon") || crate::arm::arm_cpu_has_neon != 0 {
        table.adler32 = adler32_neon;
    }
    #[cfg(feature = "x86_ssse3_adler32")]
    if x86_cpu_has_ssse3 != 0 {
        table.adler32 = adler32_ssse3;
    }
    #[cfg(feature = "x86_avx2_adler32")]
    if x86_cpu_has_avx2 != 0 {
        table.adler32 = adler32_avx2;
    }
    #[cfg(feature = "x86_avx512_adler32")]
    if x86_cpu_has_avx512 != 0 && x86_cpu_well_suited_avx512 != 0 {
        table.adler32 = adler32_avx512;
    }
    #[cfg(feature = "x86_avx512vnni_adler32")]
    if x86_cpu_has_avx512vnni != 0 && x86_cpu_well_suited_avx512 != 0 {
        table.adler32 = adler32_avx512_vnni;
    }
    #[cfg(feature = "ppc_vmx_adler32")]
    if crate::power::power_cpu_has_altivec != 0 {
        table.adler32 = adler32_vmx;
    }
    #[cfg(feature = "power8_vsx_adler32")]
    if crate::power::power_cpu_has_arch_2_07 != 0 {
        table.adler32 = adler32_power8;
    }

    functable.set(table);
    (table.adler32)(adler, buf, len)
}

unsafe fn crc32_fold_reset_stub(crc: *mut crc32_fold) -> u32 {
    let mut table: functable_s = functable.get();
    table.crc32_fold_reset = crc32_fold_reset_c;
    cpu_check_features();
    #[cfg(feature = "x86_pclmulqdq_crc")]
    if x86_cpu_has_pclmulqdq != 0 {
        table.crc32_fold_reset = crc32_fold_reset_pclmulqdq;
    }
    functable.set(table);
    (table.crc32_fold_reset)(crc)
}

unsafe fn crc32_fold_copy_stub(crc: *mut crc32_fold, dst: *mut u8, src: *const u8, len: usize) {
    let mut table: functable_s = functable.get();
    table.crc32_fold_copy = crc32_fold_copy_c;
    cpu_check_features();
    #[cfg(feature = "x86_pclmulqdq_crc")]
    if x86_cpu_has_pclmulqdq != 0 {
        table.crc32_fold_copy = crc32_fold_copy_pclmulqdq;
    }
    functable.set(table);
    (table.crc32_fold_copy)(crc, dst, src, len);
}

unsafe fn crc32_fold_final_stub(crc: *mut crc32_fold) -> u32 {
    let mut table: functable_s = functable.get();
    table.crc32_fold_final = crc32_fold_final_c;
    cpu_check_features();
    #[cfg(feature = "x86_pclmulqdq_crc")]
    if x86_cpu_has_pclmulqdq != 0 {
        table.crc32_fold_final = crc32_fold_final_pclmulqdq;
    }
    functable.set(table);
    (table.crc32_fold_final)(crc)
}

unsafe fn chunksize_stub() -> u32 {
    let mut table: functable_s = functable.get();
    // Initialize default
    table.chunksize = chunksize_c;
    cpu_check_features();

    #[cfg(feature = "x86_sse2_chunkset")]
    if cfg!(any(target_arch = "x86_64", feature = "x86_nocheck_sse2")) || x86_cpu_has_sse2 != 0 {
        table.chunksize = chunksize_sse2;
    }
    #[cfg(feature = "x86_avx_chunkset")]
    if x86_cpu_has_avx2 != 0 {
        table.chunksize = chunksize_avx;
    }
    #[cfg(feature = "arm_neon_chunkset")]
    if crate::arm::arm_cpu_has_neon != 0 {
        table.chunksize = chunksize_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power::power_cpu_has_arch_2_07 != 0 {
        table.chunksize = chunksize_power8;
    }

    functable.set(table);
    (table.chunksize)()
}

unsafe fn chunkcopy_stub(out: *mut u8, from: *const u8, len: c_uint) -> *mut u8 {
    let mut table: functable_s = functable.get();
    // Initialize default
    table.chunkcopy = chunkcopy_c;

    #[cfg(feature = "x86_sse2_chunkset")]
    if cfg!(any(target_arch = "x86_64", feature = "x86_nocheck_sse2")) || x86_cpu_has_sse2 != 0 {
        table.chunkcopy = chunkcopy_sse2;
    }
    #[cfg(feature = "x86_avx_chunkset")]
    if x86_cpu_has_avx2 != 0 {
        table.chunkcopy = chunkcopy_avx;
    }
    #[cfg(feature = "arm_neon_chunkset")]
    if crate::arm::arm_cpu_has_neon != 0 {
        table.chunkcopy = chunkcopy_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power::power_cpu_has_arch_2_07 != 0 {
        table.chunkcopy = chunkcopy_power8;
    }

    functable.set(table);
    (table.chunkcopy)(out, from, len)
}

unsafe fn chunkcopy_safe_stub(out: *mut u8, from: *const u8, len: c_uint, safe: *mut u8) -> *mut u8 {
    let mut table: functable_s = functable.get();
    // Initialize default
    table.chunkcopy_safe = chunkcopy_safe_c;

    #[cfg(feature = "x86_sse2_chunkset")]
    if cfg!(any(target_arch = "x86_64", feature = "x86_nocheck_sse2")) || x86_cpu_has_sse2 != 0 {
        table.chunkcopy_safe = chunkcopy_safe_sse2;
    }
    #[cfg(feature = "x86_avx_chunkset")]
    if x86_cpu_has_avx2 != 0 {
        table.chunkcopy_safe = chunkcopy_safe_avx;
    }
    #[cfg(feature = "arm_neon_chunkset")]
    if crate::arm::arm_cpu_has_neon != 0 {
        table.chunkcopy_safe = chunkcopy_safe_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power::power_cpu_has_arch_2_07 != 0 {
        table.chunkcopy_safe = chunkcopy_safe_power8;
    }

    functable.set(table);
    (table.chunkcopy_safe)(out, from, len, safe)
}

unsafe fn chunkunroll_stub(out: *mut u8, dist: &mut c_uint, len: &mut c_uint) -> *mut u8 {
    let mut table: functable_s = functable.get();
    // Initialize default
    table.chunkunroll = chunkunroll_c;

    #[cfg(feature = "x86_sse2_chunkset")]
    if cfg!(any(target_arch = "x86_64", feature = "x86_nocheck_sse2")) || x86_cpu_has_sse2 != 0 {
        table.chunkunroll = chunkunroll_sse2;
    }
    #[cfg(feature = "x86_avx_chunkset")]
    if x86_cpu_has_avx2 != 0 {
        table.chunkunroll = chunkunroll_avx;
    }
    #[cfg(feature = "arm_neon_chunkset")]
    if crate::arm::arm_cpu_has_neon != 0 {
        table.chunkunroll = chunkunroll_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power::power_cpu_has_arch_2_07 != 0 {
        table.chunkunroll = chunkunroll_power8;
    }

    functable.set(table);
    (table.chunkunroll)(out, dist, len)
}

unsafe fn chunkmemset_stub(out: *mut u8, dist: c_uint, len: c_uint) -> *mut u8 {
    let mut table: functable_s = functable.get();
    // Initialize default
    table.chunkmemset = chunkmemset_c;

    #[cfg(feature = "x86_sse2_chunkset")]
    if cfg!(any(target_arch = "x86_64", feature = "x86_nocheck_sse2")) || x86_cpu_has_sse2 != 0 {
        table.chunkmemset = chunkmemset_sse2;
    }
    #[cfg(feature = "x86_avx_chunkset")]
    if x86_cpu_has_avx2 != 0 {
        table.chunkmemset = chunkmemset_avx;
    }
    #[cfg(feature = "arm_neon_chunkset")]
    if crate::arm::arm_cpu_has_neon != 0 {
        table.chunkmemset = chunkmemset_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power::power_cpu_has_arch_2_07 != 0 {
        table.chunkmemset = chunkmemset_power8;
    }

    functable.set(table);
    (table.chunkmemset)(out, dist, len)
}

unsafe fn chunkmemset_safe_stub(out: *mut u8, dist: c_uint, len: c_uint, left: c_uint) -> *mut u8 {
    let mut table: functable_s = functable.get();
    // Initialize default
    table.chunkmemset_safe = chunkmemset_safe_c;

    #[cfg(feature = "x86_sse2_chunkset")]
    if cfg!(any(target_arch = "x86_64", feature = "x86_nocheck_sse2")) || x86_cpu_has_sse2 != 0 {
        table.chunkmemset_safe = chunkmemset_safe_sse2;
    }
    #[cfg(feature = "x86_avx_chunkset")]
    if x86_cpu_has_avx2 != 0 {
        table.chunkmemset_safe = chunkmemset_safe_avx;
    }
    #[cfg(feature = "arm_neon_chunkset")]
    if crate::arm::arm_cpu_has_neon != 0 {
        table.chunkmemset_safe = chunkmemset_safe_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power::power_cpu_has_arch_2_07 != 0 {
        table.chunkmemset_safe = chunkmemset_safe_power8;
    }

    functable.set(table);
    (table.chunkmemset_safe)(out, dist, len, left)
}

unsafe fn crc32_stub(crc: u32, buf: *const c_uchar, len: u64) -> u32 {
    let use_byfour: bool = size_of::<*const c_void>() == size_of::<isize>();
    let mut table: functable_s = functable.get();
    Assert!(size_of::<u64>() >= size_of::<usize>(), c"crc32_z takes size_t but internally we have a uint64_t len");
    /* return a function pointer for optimized arches here after a capability test */

    table.crc32 = crc32_generic;
    cpu_check_features();

    if use_byfour {
        #[cfg(target_endian = "little")]
        {
            table.crc32 = crc32_little;
            #[cfg(feature = "arm_acle_crc_hash")]
            if crate::arm::arm_cpu_has_crc32 != 0 {
                table.crc32 = crc32_acle;
            }
        }
        #[cfg(target_endian = "big")]
        {
            table.crc32 = crc32_big;
            #[cfg(feature = "s390_crc32_vx")]
            if crate::s390::s390_cpu_has_vx != 0 {
                table.crc32 = s390_crc32_vx;
            }
        }
    }
    #[cfg(feature = "power8_vsx_crc32")]
    if crate::power::power_cpu_has_arch_2_07 != 0 {
        table.crc32 = crc32_power8;
    }

    functable.set(table);
    (table.crc32)(crc, buf, len)
}

unsafe fn compare258_stub(src0: *const c_uchar, src1: *const c_uchar) -> u32 {
    let mut table: functable_s = functable.get();

    #[cfg(feature = "unaligned_ok")]
    {
        #[cfg(all(feature = "unaligned64_ok", any(feature = "have_builtin_ctzll", all(feature = "x86_features", target_env = "msvc", target_arch = "x86_64"))))]
        {
            table.compare258 = compare258_unaligned_64;
        }
        #[cfg(all(any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc")), not(all(feature = "unaligned64_ok", any(feature = "have_builtin_ctzll", all(feature = "x86_features", target_env = "msvc", target_arch = "x86_64"))))))]
        {
            table.compare258 = compare258_unaligned_32;
        }
        #[cfg(not(any(any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc")), all(feature = "unaligned64_ok", any(feature = "have_builtin_ctzll", all(feature = "x86_features", target_env = "msvc", target_arch = "x86_64"))))))]
        {
            table.compare258 = compare258_unaligned_16;
        }
        #[cfg(feature = "x86_sse42_cmp_str")]
        if x86_cpu_has_sse42 != 0 {
            table.compare258 = compare258_unaligned_sse4;
        }
        #[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
        if x86_cpu_has_avx2 != 0 {
            table.compare258 = compare258_unaligned_avx2;
        }
    }
    #[cfg(not(feature = "unaligned_ok"))]
    {
        table.compare258 = compare258_c;
    }

    functable.set(table);
    (table.compare258)(src0, src1)
}

unsafe fn longest_match_stub(s: *mut deflate_state, cur_match: Pos) -> u32 {
    let mut table: functable_s = functable.get();

    #[cfg(feature = "unaligned_ok")]
    {
        #[cfg(all(feature = "unaligned64_ok", any(feature = "have_builtin_ctzll", all(feature = "x86_features", target_env = "msvc", target_arch = "x86_64"))))]
        {
            table.longest_match = longest_match_unaligned_64;
        }
        #[cfg(all(any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc")), not(all(feature = "unaligned64_ok", any(feature = "have_builtin_ctzll", all(feature = "x86_features", target_env = "msvc", target_arch = "x86_64"))))))]
        {
            table.longest_match = longest_match_unaligned_32;
        }
        #[cfg(not(any(any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc")), all(feature = "unaligned64_ok", any(feature = "have_builtin_ctzll", all(feature = "x86_features", target_env = "msvc", target_arch = "x86_64"))))))]
        {
            table.longest_match = longest_match_unaligned_16;
        }
        #[cfg(feature = "x86_sse42_cmp_str")]
        if x86_cpu_has_sse42 != 0 {
            table.longest_match = longest_match_unaligned_sse4;
        }
        #[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
        if x86_cpu_has_avx2 != 0 {
            table.longest_match = longest_match_unaligned_avx2;
        }
    }
    #[cfg(not(feature = "unaligned_ok"))]
    {
        table.longest_match = longest_match_c;
    }

    functable.set(table);
    (table.longest_match)(s, cur_match)
}

unsafe fn longest_match_slow_stub(s: *mut deflate_state, cur_match: Pos) -> u32 {
    let mut table: functable_s = functable.get();

    #[cfg(feature = "unaligned_ok")]
    {
        #[cfg(all(feature = "unaligned64_ok", any(feature = "have_builtin_ctzll", all(feature = "x86_features", target_env = "msvc", target_arch = "x86_64"))))]
        {
            table.longest_match_slow = longest_match_slow_unaligned_64;
        }
        #[cfg(all(any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc")), not(all(feature = "unaligned64_ok", any(feature = "have_builtin_ctzll", all(feature = "x86_features", target_env = "msvc", target_arch = "x86_64"))))))]
        {
            table.longest_match_slow = longest_match_slow_unaligned_32;
        }
        #[cfg(not(any(any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc")), all(feature = "unaligned64_ok", any(feature = "have_builtin_ctzll", all(feature = "x86_features", target_env = "msvc", target_arch = "x86_64"))))))]
        {
            table.longest_match_slow = longest_match_slow_unaligned_16;
        }
        #[cfg(feature = "x86_sse42_cmp_str")]
        if x86_cpu_has_sse42 != 0 {
            table.longest_match_slow = longest_match_slow_unaligned_sse4;
        }
        #[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
        if x86_cpu_has_avx2 != 0 {
            table.longest_match_slow = longest_match_slow_unaligned_avx2;
        }
    }
    #[cfg(not(feature = "unaligned_ok"))]
    {
        table.longest_match_slow = longest_match_slow_c;
    }

    functable.set(table);
    (table.longest_match_slow)(s, cur_match)
}

/* functable init */
const functable_init: functable_s = functable_s {
    update_hash: update_hash_stub,
    insert_string: insert_string_stub,
    quick_insert_string: quick_insert_string_stub,
    adler32: adler32_stub,
    crc32: crc32_stub,
    crc32_fold_reset: crc32_fold_reset_stub,
    crc32_fold_copy: crc32_fold_copy_stub,
    crc32_fold_final: crc32_fold_final_stub,
    slide_hash: slide_hash_stub,
    compare258: compare258_stub,
    longest_match: longest_match_stub,
    longest_match_slow: longest_match_slow_stub,
    chunksize: chunksize_stub,
    chunkcopy: chunkcopy_stub,
    chunkcopy_safe: chunkcopy_safe_stub,
    chunkunroll: chunkunroll_stub,
    chunkmemset: chunkmemset_stub,
    chunkmemset_safe: chunkmemset_safe_stub,
};

thread_local! {
    pub static functable: Cell<functable_s> = const { Cell::new(functable_init) };
}
