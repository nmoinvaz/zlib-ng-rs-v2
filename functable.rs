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
use core::ffi::c_uint;
use std::cell::Cell;

#[derive(Clone, Copy)]
pub struct functable_s {
    pub adler32: unsafe fn(adler: u32, buf: *const u8, len: usize) -> u32,
    pub adler32_fold_copy: unsafe fn(adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32,
    pub crc32: unsafe fn(crc: u32, buf: *const u8, len: usize) -> u32,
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

#[allow(unused_assignments, unused_mut)]
unsafe fn init_functable() {
    let mut adler32: unsafe fn(adler: u32, buf: *const u8, len: usize) -> u32;
    let mut adler32_fold_copy: unsafe fn(adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32;
    let mut crc32: unsafe fn(crc: u32, buf: *const u8, len: usize) -> u32;
    let mut crc32_fold_reset: unsafe fn(crc: *mut crc32_fold) -> u32;
    let mut crc32_fold_copy: unsafe fn(crc: *mut crc32_fold, dst: *mut u8, src: *const u8, len: usize);
    let mut crc32_fold: unsafe fn(crc: *mut crc32_fold, src: *const u8, len: usize, init_crc: u32);
    let mut crc32_fold_final: unsafe fn(crc: *mut crc32_fold) -> u32;
    let mut compare256: unsafe fn(src0: *const u8, src1: *const u8) -> u32;
    let mut chunksize: unsafe fn() -> u32;
    let mut chunkcopy: unsafe fn(out: *mut u8, from: *const u8, len: c_uint) -> *mut u8;
    let mut chunkunroll: unsafe fn(out: *mut u8, dist: &mut c_uint, len: &mut c_uint) -> *mut u8;
    let mut chunkmemset: unsafe fn(out: *mut u8, dist: c_uint, len: c_uint) -> *mut u8;
    let mut chunkmemset_safe: unsafe fn(out: *mut u8, dist: c_uint, len: c_uint, left: c_uint) -> *mut u8;
    let mut insert_string: unsafe fn(s: *mut deflate_state, str: u32, count: u32);
    let mut longest_match: unsafe fn(s: *mut deflate_state, cur_match: Pos) -> u32;
    let mut longest_match_slow: unsafe fn(s: *mut deflate_state, cur_match: Pos) -> u32;
    let mut quick_insert_string: unsafe fn(s: *mut deflate_state, str: u32) -> Pos;
    let mut slide_hash: unsafe fn(s: *mut deflate_state);
    let mut update_hash: unsafe fn(s: *mut deflate_state, h: u32, val: u32) -> u32;

    cpu_check_features();

    // update_hash_stub:
    update_hash = update_hash_c;
    #[cfg(feature = "x86_sse42_crc_hash")]
    if x86_cpu_has_sse42 != 0 {
        update_hash = update_hash_sse4;
    }
    #[cfg(feature = "arm_acle_crc_hash")]
    if crate::arm_features::arm_cpu_has_crc32 != 0 {
        update_hash = update_hash_acle;
    }

    // insert_string_stub:
    insert_string = insert_string_c;
    #[cfg(feature = "x86_sse42_crc_hash")]
    if x86_cpu_has_sse42 != 0 {
        insert_string = insert_string_sse4;
    }
    #[cfg(feature = "arm_acle_crc_hash")]
    if crate::arm_features::arm_cpu_has_crc32 != 0 {
        insert_string = insert_string_acle;
    }

    // quick_insert_string_stub:
    quick_insert_string = quick_insert_string_c;
    #[cfg(feature = "x86_sse42_crc_hash")]
    if x86_cpu_has_sse42 != 0 {
        quick_insert_string = quick_insert_string_sse4;
    }
    #[cfg(feature = "arm_acle_crc_hash")]
    if crate::arm_features::arm_cpu_has_crc32 != 0 {
        quick_insert_string = quick_insert_string_acle;
    }

    // slide_hash_stub:
    slide_hash = slide_hash_c;
    #[cfg(feature = "x86_sse2")]
    if cfg!(any(target_arch = "x86_64", feature = "x86_nocheck_sse2")) || x86_cpu_has_sse2 != 0 {
        slide_hash = slide_hash_sse2;
    }
    #[cfg(all(any(target_arch = "arm", target_arch = "aarch64"), target_feature = "neon", feature = "arm_neon_slidehash"))]
    if cfg!(feature = "arm_nocheck_neon") || crate::arm_features::arm_cpu_has_neon != 0 {
        slide_hash = slide_hash_neon;
    }
    #[cfg(feature = "x86_avx2")]
    if x86_cpu_has_avx2 != 0 {
        slide_hash = slide_hash_avx2;
    }
    #[cfg(feature = "ppc_vmx_slidehash")]
    if crate::power_features::power_cpu_has_altivec != 0 {
        slide_hash = slide_hash_vmx;
    }
    #[cfg(feature = "power8_vsx_slidehash")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
        slide_hash = slide_hash_power8;
    }

    // longest_match_stub:
    if UNALIGNED_OK {
        longest_match = longest_match_unaligned_16;
        #[cfg(any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc")))]
        {
            longest_match = longest_match_unaligned_32;
        }
        #[cfg(any(feature = "have_builtin_ctzll", all(feature = "x86_features", target_env = "msvc", target_arch = "x86_64")))]
        if UNALIGNED64_OK {
            longest_match = longest_match_unaligned_64;
        }
    } else {
        longest_match = longest_match_c;
    }
    #[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
    if x86_cpu_has_sse2 != 0 {
        longest_match = longest_match_sse2;
    }
    #[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
    if x86_cpu_has_avx2 != 0 {
        longest_match = longest_match_avx2;
    }
    #[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
    if crate::arm_features::arm_cpu_has_neon != 0 {
        longest_match = longest_match_neon;
    }
    #[cfg(feature = "power9")]
    if crate::power_features::power_cpu_has_arch_3_00 != 0 {
        longest_match = longest_match_power9;
    }

    // longest_match_slow_stub:
    if UNALIGNED_OK {
        longest_match_slow = longest_match_slow_unaligned_16;
        #[cfg(any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc")))]
        {
            longest_match_slow = longest_match_slow_unaligned_32;
        }
        #[cfg(any(feature = "have_builtin_ctzll", all(feature = "x86_features", target_env = "msvc", target_arch = "x86_64")))]
        if UNALIGNED64_OK {
            longest_match_slow = longest_match_slow_unaligned_64;
        }
    } else {
        longest_match_slow = longest_match_slow_c;
    }
    #[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
    if x86_cpu_has_sse2 != 0 {
        longest_match_slow = longest_match_slow_sse2;
    }
    #[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
    if x86_cpu_has_avx2 != 0 {
        longest_match_slow = longest_match_slow_avx2;
    }
    #[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
    if crate::arm_features::arm_cpu_has_neon != 0 {
        longest_match_slow = longest_match_slow_neon;
    }
    #[cfg(feature = "power9")]
    if crate::power_features::power_cpu_has_arch_3_00 != 0 {
        longest_match_slow = longest_match_slow_power9;
    }

    // adler32_stub:
    adler32 = adler32_c;
    #[cfg(feature = "arm_neon_adler32")]
    if cfg!(feature = "arm_nocheck_neon") || crate::arm_features::arm_cpu_has_neon != 0 {
        adler32 = adler32_neon;
    }
    #[cfg(feature = "x86_ssse3_adler32")]
    if x86_cpu_has_ssse3 != 0 {
        adler32 = adler32_ssse3;
    }
    #[cfg(feature = "x86_avx2_adler32")]
    if x86_cpu_has_avx2 != 0 {
        adler32 = adler32_avx2;
    }
    #[cfg(feature = "x86_avx512_adler32")]
    if x86_cpu_has_avx512 != 0 {
        adler32 = adler32_avx512;
    }
    #[cfg(feature = "x86_avx512vnni_adler32")]
    if x86_cpu_has_avx512vnni != 0 {
        adler32 = adler32_avx512_vnni;
    }
    #[cfg(feature = "ppc_vmx_adler32")]
    if crate::power_features::power_cpu_has_altivec != 0 {
        adler32 = adler32_vmx;
    }
    #[cfg(feature = "power8_vsx_adler32")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
        adler32 = adler32_power8;
    }

    // adler32_fold_copy_stub:
    adler32_fold_copy = adler32_fold_copy_c;
    #[cfg(feature = "x86_sse42_adler32")]
    if x86_cpu_has_sse42 != 0 {
        adler32_fold_copy = adler32_fold_copy_sse42;
    }
    #[cfg(feature = "x86_avx2_adler32")]
    if x86_cpu_has_avx2 != 0 {
        adler32_fold_copy = adler32_fold_copy_avx2;
    }
    #[cfg(feature = "x86_avx512_adler32")]
    if x86_cpu_has_avx512 != 0 {
        adler32_fold_copy = adler32_fold_copy_avx512;
    }
    #[cfg(feature = "x86_avx512vnni_adler32")]
    if x86_cpu_has_avx512vnni != 0 {
        adler32_fold_copy = adler32_fold_copy_avx512_vnni;
    }

    // crc32_fold_reset_stub:
    crc32_fold_reset = crc32_fold_reset_c;
    #[cfg(feature = "x86_pclmulqdq_crc")]
    if x86_cpu_has_pclmulqdq != 0 {
        crc32_fold_reset = crc32_fold_pclmulqdq_reset;
    }

    // crc32_fold_copy_stub:
    crc32_fold_copy = crc32_fold_copy_c;
    #[cfg(feature = "x86_pclmulqdq_crc")]
    if x86_cpu_has_pclmulqdq != 0 {
        crc32_fold_copy = crc32_fold_pclmulqdq_copy;
    }

    // crc32_fold_stub:
    crc32_fold = crc32_fold_c;
    #[cfg(feature = "x86_pclmulqdq_crc")]
    if x86_cpu_has_pclmulqdq != 0 {
        crc32_fold = crc32_fold_pclmulqdq;
    }

    // crc32_fold_final_stub:
    crc32_fold_final = crc32_fold_final_c;
    #[cfg(feature = "x86_pclmulqdq_crc")]
    if x86_cpu_has_pclmulqdq != 0 {
        crc32_fold_final = crc32_fold_pclmulqdq_final;
    }

    //chunksize_stub:
    chunksize = chunksize_c;
    #[cfg(feature = "x86_sse2_chunkset")]
    if cfg!(any(target_arch = "x86_64", feature = "x86_nocheck_sse2")) || x86_cpu_has_sse2 != 0 {
        chunksize = chunksize_sse2;
    }
    #[cfg(feature = "x86_avx_chunkset")]
    if x86_cpu_has_avx2 != 0 {
        chunksize = chunksize_avx;
    }
    #[cfg(feature = "arm_neon_chunkset")]
    if crate::arm_features::arm_cpu_has_neon != 0 {
        chunksize = chunksize_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
        chunksize = chunksize_power8;
    }

    // chunkcopy_stub:
    chunkcopy = chunkcopy_c;
    #[cfg(feature = "x86_sse2_chunkset")]
    if cfg!(any(target_arch = "x86_64", feature = "x86_nocheck_sse2")) || x86_cpu_has_sse2 != 0 {
        chunkcopy = chunkcopy_sse2;
    }
    #[cfg(feature = "x86_avx_chunkset")]
    if x86_cpu_has_avx2 != 0 {
        chunkcopy = chunkcopy_avx;
    }
    #[cfg(feature = "arm_neon_chunkset")]
    if crate::arm_features::arm_cpu_has_neon != 0 {
        chunkcopy = chunkcopy_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
        chunkcopy = chunkcopy_power8;
    }

    // chunkunroll_stub:
    chunkunroll = chunkunroll_c;
    #[cfg(feature = "x86_sse2_chunkset")]
    if cfg!(any(target_arch = "x86_64", feature = "x86_nocheck_sse2")) || x86_cpu_has_sse2 != 0 {
        chunkunroll = chunkunroll_sse2;
    }
    #[cfg(feature = "x86_avx_chunkset")]
    if x86_cpu_has_avx2 != 0 {
        chunkunroll = chunkunroll_avx;
    }
    #[cfg(feature = "arm_neon_chunkset")]
    if crate::arm_features::arm_cpu_has_neon != 0 {
        chunkunroll = chunkunroll_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
        chunkunroll = chunkunroll_power8;
    }

    // chunkmemset_stub:
    chunkmemset = chunkmemset_c;
    #[cfg(feature = "x86_sse2_chunkset")]
    if cfg!(any(target_arch = "x86_64", feature = "x86_nocheck_sse2")) || x86_cpu_has_sse2 != 0 {
        chunkmemset = chunkmemset_sse2;
    }
    #[cfg(all(feature = "x86_sse41", feature = "x86_sse2"))]
    if x86_cpu_has_sse41 != 0 {
        chunkmemset = chunkmemset_sse41;
    }
    #[cfg(feature = "x86_avx_chunkset")]
    if x86_cpu_has_avx2 != 0 {
        chunkmemset = chunkmemset_avx;
    }
    #[cfg(feature = "arm_neon_chunkset")]
    if crate::arm_features::arm_cpu_has_neon != 0 {
        chunkmemset = chunkmemset_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
        chunkmemset = chunkmemset_power8;
    }

    // chunkmemset_safe_stub:
    chunkmemset_safe = chunkmemset_safe_c;
    #[cfg(feature = "x86_sse2_chunkset")]
    if cfg!(any(target_arch = "x86_64", feature = "x86_nocheck_sse2")) || x86_cpu_has_sse2 != 0 {
        chunkmemset_safe = chunkmemset_safe_sse2;
    }
    #[cfg(all(feature = "x86_sse41", feature = "x86_sse2"))]
    if x86_cpu_has_sse41 != 0 {
        chunkmemset_safe = chunkmemset_safe_sse41;
    }
    #[cfg(feature = "x86_avx_chunkset")]
    if x86_cpu_has_avx2 != 0 {
        chunkmemset_safe = chunkmemset_safe_avx;
    }
    #[cfg(feature = "arm_neon_chunkset")]
    if crate::arm_features::arm_cpu_has_neon != 0 {
        chunkmemset_safe = chunkmemset_safe_neon;
    }
    #[cfg(feature = "power8_vsx_chunkset")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
        chunkmemset_safe = chunkmemset_safe_power8;
    }

    // crc32_stub:
    crc32 = crc32_braid;
    #[cfg(feature = "arm_acle_crc_hash")]
    if crate::arm_features::arm_cpu_has_crc32 != 0 {
        crc32 = crc32_acle;
    }
    #[cfg(feature = "power8_vsx_crc32")]
    if crate::power_features::power_cpu_has_arch_2_07 != 0 {
        crc32 = crc32_power8;
    }
    #[cfg(feature = "s390_crc32_vx")]
    if crate::s390_features::s390_cpu_has_vx != 0 {
        crc32 = s390_crc32_vx;
    }
    #[cfg(all(feature = "x86_pclmulqdq_crc", not(any(feature = "arm_acle_crc_hash", feature = "power8_vsx_crc32", feature = "s390_crc32_vx"))))]
    if x86_cpu_has_pclmulqdq != 0 {
        crc32 = crc32_pclmulqdq;
    }

    // compare256_stub:
    if UNALIGNED_OK {
        compare256 = compare256_unaligned_16;
        #[cfg(any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc")))]
        {
            compare256 = compare256_unaligned_32;
        }
        #[cfg(any(feature = "have_builtin_ctzll", all(feature = "x86_features", target_env = "msvc", target_arch = "x86_64")))]
        if UNALIGNED64_OK {
            compare256 = compare256_unaligned_64;
        }
    } else {
        compare256 = compare256_c;
    }
    #[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
    if x86_cpu_has_sse2 != 0 {
        compare256 = compare256_sse2;
    }
    #[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", all(feature = "x86_features", target_env = "msvc"))))]
    if x86_cpu_has_avx2 != 0 {
        compare256 = compare256_avx2;
    }
    #[cfg(feature = "power9")]
    if crate::power_features::power_cpu_has_arch_3_00 != 0 {
        compare256 = compare256_power9;
    }

    functable.set(functable_s {
        adler32,
        adler32_fold_copy,
        crc32,
        crc32_fold_reset,
        crc32_fold_copy,
        crc32_fold,
        crc32_fold_final,
        compare256,
        chunksize,
        chunkcopy,
        chunkunroll,
        chunkmemset,
        chunkmemset_safe,
        insert_string,
        longest_match,
        longest_match_slow,
        quick_insert_string,
        slide_hash,
        update_hash,
    });
}

/* stub functions */
unsafe fn update_hash_stub(s: *mut deflate_state, h: u32, val: u32) -> u32 {
    init_functable();
    (functable.get().update_hash)(s, h, val)
}

unsafe fn insert_string_stub(s: *mut deflate_state, str: u32, count: u32) {
    init_functable();
    (functable.get().insert_string)(s, str, count);
}

unsafe fn quick_insert_string_stub(s: *mut deflate_state, str: u32) -> Pos {
    init_functable();
    (functable.get().quick_insert_string)(s, str)
}

unsafe fn slide_hash_stub(s: *mut deflate_state) {
    init_functable();
    (functable.get().slide_hash)(s)
}

unsafe fn longest_match_stub(s: *mut deflate_state, cur_match: Pos) -> u32 {
    init_functable();
    (functable.get().longest_match)(s, cur_match)
}

unsafe fn longest_match_slow_stub(s: *mut deflate_state, cur_match: Pos) -> u32 {
    init_functable();
    (functable.get().longest_match_slow)(s, cur_match)
}

unsafe fn adler32_stub(adler: u32, buf: *const u8, len: usize) -> u32 {
    init_functable();
    (functable.get().adler32)(adler, buf, len)
}

unsafe fn adler32_fold_copy_stub(adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    init_functable();
    (functable.get().adler32_fold_copy)(adler, dst, src, len)
}

unsafe fn crc32_fold_reset_stub(crc: *mut crc32_fold) -> u32 {
    init_functable();
    (functable.get().crc32_fold_reset)(crc)
}

unsafe fn crc32_fold_copy_stub(crc: *mut crc32_fold, dst: *mut u8, src: *const u8, len: usize) {
    init_functable();
    (functable.get().crc32_fold_copy)(crc, dst, src, len);
}

unsafe fn crc32_fold_stub(crc: *mut crc32_fold, src: *const u8, len: usize, init_crc: u32) {
    init_functable();
    (functable.get().crc32_fold)(crc, src, len, init_crc);
}

unsafe fn crc32_fold_final_stub(crc: *mut crc32_fold) -> u32 {
    init_functable();
    (functable.get().crc32_fold_final)(crc)
}

unsafe fn chunksize_stub() -> u32 {
    init_functable();
    (functable.get().chunksize)()
}

unsafe fn chunkcopy_stub(out: *mut u8, from: *const u8, len: c_uint) -> *mut u8 {
    init_functable();
    (functable.get().chunkcopy)(out, from, len)
}

unsafe fn chunkunroll_stub(out: *mut u8, dist: &mut c_uint, len: &mut c_uint) -> *mut u8 {
    init_functable();
    (functable.get().chunkunroll)(out, dist, len)
}

unsafe fn chunkmemset_stub(out: *mut u8, dist: c_uint, len: c_uint) -> *mut u8 {
    init_functable();
    (functable.get().chunkmemset)(out, dist, len)
}

unsafe fn chunkmemset_safe_stub(out: *mut u8, dist: c_uint, len: c_uint, left: c_uint) -> *mut u8 {
    init_functable();
    (functable.get().chunkmemset_safe)(out, dist, len, left)
}

unsafe fn crc32_stub(crc: u32, buf: *const u8, len: usize) -> u32 {
    init_functable();
    (functable.get().crc32)(crc, buf, len)
}

unsafe fn compare256_stub(src0: *const u8, src1: *const u8) -> u32 {
    init_functable();
    (functable.get().compare256)(src0, src1)
}

/* functable init */
const functable_init: functable_s = functable_s {
    adler32: adler32_stub,
    adler32_fold_copy: adler32_fold_copy_stub,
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
