/* functable.rs -- Struct containing function pointers to optimized functions
 * Copyright (C) 2017 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
/* functable.rs -- Choose relevant optimized functions at runtime
 * Copyright (C) 2017 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_fold::*;
use crate::cpu_features::*;
use crate::crc32_fold::*;
use crate::deflate::*;
use crate::zbuild::*;
use core::ffi::{c_uchar, c_uint};
use std::cell::Cell;

#[derive(Clone, Copy)]
pub struct functable_s {
    pub adler32: unsafe fn(adler: u32, buf: *const c_uchar, len: usize) -> u32,
    pub adler32_fold_reset: unsafe fn(adler: *mut adler32_fold, init_adler: u32),
    pub adler32_fold_copy: unsafe fn(adler: *mut adler32_fold, dst: *mut u8, src: *const u8, len: usize),
    pub adler32_fold: unsafe fn(adler: *mut adler32_fold, src: *const u8, len: usize),
    pub adler32_fold_final: unsafe fn(adler: *mut adler32_fold) -> u32,
    pub crc32: unsafe fn(crc: u32, buf: *const c_uchar, len: u64) -> u32,
    pub crc32_fold_reset: unsafe fn(crc: *mut crc32_fold) -> u32,
    pub crc32_fold_copy: unsafe fn(crc: *mut crc32_fold, dst: *mut u8, src: *const u8, len: usize),
    pub crc32_fold: unsafe fn(crc: *mut crc32_fold, src: *const u8, len: usize, init_crc: u32),
    pub crc32_fold_final: unsafe fn(crc: *mut crc32_fold) -> u32,
    pub compare256: unsafe fn(src0: *const u8, src1: *const u8) -> u32,
    pub chunksize: unsafe fn() -> u32,
    pub chunkcopy: unsafe fn(out: *mut u8, from: *const u8, len: c_uint) -> *mut u8,
    pub chunkunroll: unsafe fn(out: *mut u8, dist: &mut c_uint, len: &mut c_uint) -> *mut u8,
    pub chunkmemset: unsafe fn(out: *mut u8, dist: c_uint, len: c_uint) -> *mut u8,
    pub chunkmemset_safe: unsafe fn(out: *mut u8, dist: c_uint, len: c_uint, left: c_uint) -> *mut u8,
    pub insert_string: unsafe fn(s: *mut deflate_state, str: u32, count: u32),
    pub longest_match: unsafe fn(s: *mut deflate_state, cur_match: Pos) -> u32,
    pub longest_match_slow: unsafe fn(s: *mut deflate_state, cur_match: Pos) -> u32,
    pub quick_insert_string: unsafe fn(s: *mut deflate_state, str: u32) -> Pos,
    pub slide_hash: unsafe fn(s: *mut deflate_state),
    pub update_hash: unsafe fn(s: *mut deflate_state, h: u32, val: u32) -> u32,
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
    if crate::arm_features::arm_cpu_has_crc32 != 0 {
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
    if crate::arm_features::arm_cpu_has_crc32 != 0 {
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
    if crate::arm_features::arm_cpu_has_crc32 != 0 {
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
    if cfg!(feature = "arm_nocheck_neon") || crate::arm_features::arm_cpu_has_neon != 0 {
        table.slide_hash = slide_hash_neon;
    }
    #[cfg(feature = "x86_avx2")]
    if x86_cpu_has_avx2 != 0 {
        table.slide_hash = slide_hash_avx2;
    }
    #[cfg(feature = "ppc_vmx_slidehash")]
    if crate::power_features::power_cpu_has_altivec != 0 {
        table.slide_hash = slide_hash_vmx;
    }
    #[cfg(feature = "power8_vsx_slidehash")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
        table.slide_hash = slide_hash_power8;
    }

    functable.set(table);
    (table.slide_hash)(s)
}

unsafe fn longest_match_stub(s: *mut deflate_state, cur_match: Pos) -> u32 {
    let mut table: functable_s = functable.get();

    if UNALIGNED_OK {
        table.longest_match = longest_match_unaligned_16;
        #[cfg(any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc")))]
        {
            table.longest_match = longest_match_unaligned_32;
        }
        #[cfg(any(feature = "have_builtin_ctzll", all(feature = "x86_features", target_env = "msvc", target_arch = "x86_64")))]
        if UNALIGNED64_OK {
            table.longest_match = longest_match_unaligned_64;
        }
    } else {
        table.longest_match = longest_match_c;
    }
    #[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
    if x86_cpu_has_sse2 != 0 {
        table.longest_match = longest_match_sse2;
    }
    #[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
    if x86_cpu_has_avx2 != 0 {
        table.longest_match = longest_match_avx2;
    }
    #[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
    if crate::arm_features::arm_cpu_has_neon != 0 {
        table.longest_match = longest_match_neon;
    }
    #[cfg(feature = "power9")]
    if crate::power_features::power_cpu_has_arch_3_00 != 0 {
        table.longest_match = longest_match_power9;
    }

    functable.set(table);
    (table.longest_match)(s, cur_match)
}

unsafe fn longest_match_slow_stub(s: *mut deflate_state, cur_match: Pos) -> u32 {
    let mut table: functable_s = functable.get();

    if UNALIGNED_OK {
        table.longest_match_slow = longest_match_slow_unaligned_16;
        #[cfg(any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc")))]
        {
            table.longest_match_slow = longest_match_slow_unaligned_32;
        }
        #[cfg(any(feature = "have_builtin_ctzll", all(feature = "x86_features", target_env = "msvc", target_arch = "x86_64")))]
        if UNALIGNED64_OK {
            table.longest_match_slow = longest_match_slow_unaligned_64;
        }
    } else {
        table.longest_match_slow = longest_match_slow_c;
    }
    #[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
    if x86_cpu_has_sse2 != 0 {
        table.longest_match_slow = longest_match_slow_sse2;
    }
    #[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
    if x86_cpu_has_avx2 != 0 {
        table.longest_match_slow = longest_match_slow_avx2;
    }
    #[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
    if crate::arm_features::arm_cpu_has_neon != 0 {
        table.longest_match_slow = longest_match_slow_neon;
    }
    #[cfg(feature = "power9")]
    if crate::power_features::power_cpu_has_arch_3_00 != 0 {
        table.longest_match_slow = longest_match_slow_power9;
    }

    functable.set(table);
    (table.longest_match_slow)(s, cur_match)
}

unsafe fn adler32_stub(adler: u32, buf: *const c_uchar, len: usize) -> u32 {
    let mut table: functable_s = functable.get();
    // Initialize default
    table.adler32 = adler32_c;
    cpu_check_features();

    #[cfg(feature = "arm_neon_adler32")]
    if cfg!(feature = "arm_nocheck_neon") || crate::arm_features::arm_cpu_has_neon != 0 {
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
    if x86_cpu_has_avx512 != 0 {
        table.adler32 = adler32_avx512;
    }
    #[cfg(feature = "x86_avx512vnni_adler32")]
    if x86_cpu_has_avx512vnni != 0 {
        table.adler32 = adler32_avx512_vnni;
    }
    #[cfg(feature = "ppc_vmx_adler32")]
    if crate::power_features::power_cpu_has_altivec != 0 {
        table.adler32 = adler32_vmx;
    }
    #[cfg(feature = "power8_vsx_adler32")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
        table.adler32 = adler32_power8;
    }

    functable.set(table);
    (table.adler32)(adler, buf, len)
}

unsafe fn adler32_fold_reset_stub(adler: *mut adler32_fold, init_adler: u32) {
    let mut table: functable_s = functable.get();
    table.adler32_fold_reset = adler32_fold_reset_c;
    #[cfg(all(feature = "x86_sse42_adler32", not(any(feature = "x86_avx512_adler32", feature = "x86_avx512vnni_adler32"))))]
    if x86_cpu_has_sse42 != 0 {
        table.adler32_fold_reset = adler32_fold_reset_sse42;
    }
    #[cfg(all(feature = "x86_sse42_adler32", feature = "x86_avx2_adler32", not(any(feature = "x86_avx512_adler32", feature = "x86_avx512vnni_adler32"))))]
    if x86_cpu_has_avx2 != 0 {
        table.adler32_fold_reset = adler32_fold_reset_avx2;
    }
    functable.set(table);
    (table.adler32_fold_reset)(adler, init_adler);
}

unsafe fn adler32_fold_copy_stub(adler: *mut adler32_fold, dst: *mut u8, src: *const u8, len: usize) {
    let mut table: functable_s = functable.get();
    table.adler32_fold_copy = adler32_fold_copy_c;
    #[cfg(all(feature = "x86_sse42_adler32", not(any(feature = "x86_avx512_adler32", feature = "x86_avx512vnni_adler32"))))]
    if x86_cpu_has_sse42 != 0 {
        table.adler32_fold_copy = adler32_fold_copy_sse42;
    }
    #[cfg(feature = "x86_avx2_adler32")]
    if x86_cpu_has_avx2 != 0 {
        table.adler32_fold_copy = adler32_fold_copy_avx2;
    }
    functable.set(table);
    (table.adler32_fold_copy)(adler, dst, src, len);
}

unsafe fn adler32_fold_stub(adler: *mut adler32_fold, src: *const u8, len: usize) {
    let mut table: functable_s = functable.get();
    table.adler32_fold = adler32_fold_c;
    #[cfg(all(feature = "x86_sse42_adler32", not(any(feature = "x86_avx512_adler32", feature = "x86_avx512vnni_adler32"))))]
    if x86_cpu_has_sse42 != 0 {
        table.adler32_fold = adler32_fold_sse42;
    }
    #[cfg(feature = "x86_avx2_adler32")]
    if x86_cpu_has_avx2 != 0 {
        table.adler32_fold = adler32_fold_avx2;
    }
    functable.set(table);
    (table.adler32_fold)(adler, src, len);
}

unsafe fn adler32_fold_final_stub(adler: *mut adler32_fold) -> u32 {
    let mut table: functable_s = functable.get();
    table.adler32_fold_final = adler32_fold_final_c;
    #[cfg(all(feature = "x86_sse42_adler32", not(any(feature = "x86_avx512_adler32", feature = "x86_avx512vnni_adler32"))))]
    if x86_cpu_has_sse42 != 0 {
        table.adler32_fold_final = adler32_fold_final_sse42;
    }
    #[cfg(feature = "x86_avx2_adler32")]
    if x86_cpu_has_avx2 != 0 {
        table.adler32_fold_final = adler32_fold_final_avx2;
    }
    functable.set(table);
    (table.adler32_fold_final)(adler)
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

unsafe fn crc32_fold_stub(crc: *mut crc32_fold, src: *const u8, len: usize, init_crc: u32) {
    let mut table: functable_s = functable.get();
    table.crc32_fold = crc32_fold_c;
    cpu_check_features();
    #[cfg(feature = "x86_pclmulqdq_crc")]
    if x86_cpu_has_pclmulqdq != 0 {
        table.crc32_fold = crc32_fold_pclmulqdq;
    }
    functable.set(table);
    (table.crc32_fold)(crc, src, len, init_crc);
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
    if crate::arm_features::arm_cpu_has_neon != 0 {
        table.chunksize = chunksize_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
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
    if crate::arm_features::arm_cpu_has_neon != 0 {
        table.chunkcopy = chunkcopy_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
        table.chunkcopy = chunkcopy_power8;
    }

    functable.set(table);
    (table.chunkcopy)(out, from, len)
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
    if crate::arm_features::arm_cpu_has_neon != 0 {
        table.chunkunroll = chunkunroll_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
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
    #[cfg(all(feature = "x86_sse41", feature = "x86_sse2"))]
    if x86_cpu_has_sse41 != 0 {
        table.chunkmemset = chunkmemset_sse41;
    }
    #[cfg(feature = "x86_avx_chunkset")]
    if x86_cpu_has_avx2 != 0 {
        table.chunkmemset = chunkmemset_avx;
    }
    #[cfg(feature = "arm_neon_chunkset")]
    if crate::arm_features::arm_cpu_has_neon != 0 {
        table.chunkmemset = chunkmemset_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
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
    #[cfg(all(feature = "x86_sse41", feature = "x86_sse2"))]
    if x86_cpu_has_sse41 != 0 {
        table.chunkmemset_safe = chunkmemset_safe_sse41;
    }
    #[cfg(feature = "x86_avx_chunkset")]
    if x86_cpu_has_avx2 != 0 {
        table.chunkmemset_safe = chunkmemset_safe_avx;
    }
    #[cfg(feature = "arm_neon_chunkset")]
    if crate::arm_features::arm_cpu_has_neon != 0 {
        table.chunkmemset_safe = chunkmemset_safe_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
        table.chunkmemset_safe = chunkmemset_safe_power8;
    }

    functable.set(table);
    (table.chunkmemset_safe)(out, dist, len, left)
}

unsafe fn crc32_stub(crc: u32, buf: *const c_uchar, len: u64) -> u32 {
    let mut table: functable_s = functable.get();
    Assert!(size_of::<u64>() >= size_of::<usize>(), c"crc32_z takes size_t but internally we have a uint64_t len");

    table.crc32 = crc32_byfour;
    cpu_check_features();
    #[cfg(feature = "arm_acle_crc_hash")]
    if crate::arm_features::arm_cpu_has_crc32 != 0 {
        table.crc32 = crc32_acle;
    }
    #[cfg(feature = "power8_vsx_crc32")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
        table.crc32 = crc32_power8;
    }
    #[cfg(feature = "s390_crc32_vx")]
    if crate::s390_features::s390_cpu_has_vx != 0 {
        table.crc32 = s390_crc32_vx;
    }
    #[cfg(all(feature = "x86_pclmulqdq_crc", not(any(feature = "arm_acle_crc_hash", feature = "power8_vsx_crc32", feature = "s390_crc32_vx"))))]
    if x86_cpu_has_pclmulqdq != 0 {
        table.crc32 = crc32_pclmulqdq;
    }

    functable.set(table);
    (table.crc32)(crc, buf, len)
}

unsafe fn compare256_stub(src0: *const u8, src1: *const u8) -> u32 {
    let mut table: functable_s = functable.get();

    if UNALIGNED_OK {
        table.compare256 = compare256_unaligned_16;
        #[cfg(any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc")))]
        {
            table.compare256 = compare256_unaligned_32;
        }
        #[cfg(any(feature = "have_builtin_ctzll", all(feature = "x86_features", target_env = "msvc", target_arch = "x86_64")))]
        if UNALIGNED64_OK {
            table.compare256 = compare256_unaligned_64;
        }
    } else {
        table.compare256 = compare256_c;
    }
    #[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
    if x86_cpu_has_sse2 != 0 {
        table.compare256 = compare256_sse2;
    }
    #[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
    if x86_cpu_has_avx2 != 0 {
        table.compare256 = compare256_avx2;
    }
    #[cfg(feature = "power9")]
    if crate::power_features::power_cpu_has_arch_3_00 != 0 {
        table.compare256 = compare256_power9;
    }

    functable.set(table);
    (table.compare256)(src0, src1)
}

/* functable init */
const functable_init: functable_s = functable_s {
    adler32: adler32_stub,
    adler32_fold_reset: adler32_fold_reset_stub,
    adler32_fold_copy: adler32_fold_copy_stub,
    adler32_fold: adler32_fold_stub,
    adler32_fold_final: adler32_fold_final_stub,
    crc32: crc32_stub,
    crc32_fold_reset: crc32_fold_reset_stub,
    crc32_fold_copy: crc32_fold_copy_stub,
    crc32_fold: crc32_fold_stub,
    crc32_fold_final: crc32_fold_final_stub,
    compare256: compare256_stub,
    chunksize: chunksize_stub,
    chunkcopy: chunkcopy_stub,
    chunkunroll: chunkunroll_stub,
    chunkmemset: chunkmemset_stub,
    chunkmemset_safe: chunkmemset_safe_stub,
    insert_string: insert_string_stub,
    longest_match: longest_match_stub,
    longest_match_slow: longest_match_slow_stub,
    quick_insert_string: quick_insert_string_stub,
    slide_hash: slide_hash_stub,
    update_hash: update_hash_stub,
};

thread_local! {
    pub static functable: Cell<functable_s> = const { Cell::new(functable_init) };
}
