/* x86_functions.rs -- x86 implementations for arch-specific functions.
 * Copyright (C) 2013 Intel Corporation Jim Kukunas
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "x86_sse2")]
pub use crate::chunkset_sse2::{chunkmemset_safe_sse2, chunksize_sse2, inflate_fast_sse2};
#[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_sse2::compare256_sse2;
#[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_sse2::longest_match_sse2;
#[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_sse2::longest_match_slow_sse2;
#[cfg(feature = "x86_sse2")]
pub use crate::slide_hash_sse2::slide_hash_sse2;
#[cfg(all(feature = "x86_sse2", not(feature = "without_chorba")))]
pub use crate::chorba_sse2::crc32_chorba_sse2;
#[cfg(feature = "x86_ssse3")]
pub use crate::adler32_ssse3::adler32_ssse3;
#[cfg(feature = "x86_ssse3")]
pub use crate::chunkset_ssse3::{chunkmemset_safe_ssse3, inflate_fast_ssse3};
#[cfg(all(feature = "x86_sse41", not(feature = "without_chorba")))]
pub use crate::chorba_sse41::crc32_chorba_sse41;
#[cfg(feature = "x86_sse42")]
pub use crate::adler32_sse42::adler32_fold_copy_sse42;
#[cfg(feature = "x86_avx2")]
pub use crate::adler32_avx2::adler32_avx2;
#[cfg(feature = "x86_avx2")]
pub use crate::adler32_avx2::adler32_fold_copy_avx2;
#[cfg(feature = "x86_avx2")]
pub use crate::chunkset_avx2::{chunkmemset_safe_avx2, chunksize_avx2, inflate_fast_avx2};
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_avx2::compare256_avx2;
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_avx2::longest_match_avx2;
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_avx2::longest_match_slow_avx2;
#[cfg(feature = "x86_avx2")]
pub use crate::slide_hash_avx2::slide_hash_avx2;
#[cfg(feature = "x86_avx512")]
pub use crate::adler32_avx512::adler32_avx512;
#[cfg(feature = "x86_avx512")]
pub use crate::adler32_avx512::adler32_fold_copy_avx512;
#[cfg(feature = "x86_avx512")]
pub use crate::chunkset_avx512::{chunkmemset_safe_avx512, chunksize_avx512, inflate_fast_avx512};
#[cfg(all(feature = "x86_avx512", any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64"))))]
pub use crate::compare256_avx512::compare256_avx512;
#[cfg(all(feature = "x86_avx512", any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64"))))]
pub use crate::compare256_avx512::longest_match_avx512;
#[cfg(all(feature = "x86_avx512", any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64"))))]
pub use crate::compare256_avx512::longest_match_slow_avx512;
#[cfg(feature = "x86_avx512vnni")]
pub use crate::adler32_avx512_vnni::adler32_avx512_vnni;
#[cfg(feature = "x86_avx512vnni")]
pub use crate::adler32_avx512_vnni::adler32_fold_copy_avx512_vnni;
#[cfg(feature = "x86_pclmulqdq_crc")]
pub use crate::crc32_pclmulqdq::{crc32_fold_pclmulqdq, crc32_fold_pclmulqdq_copy, crc32_fold_pclmulqdq_final, crc32_fold_pclmulqdq_reset, crc32_pclmulqdq};
#[cfg(feature = "x86_vpclmulqdq_crc")]
pub use crate::crc32_vpclmulqdq::{crc32_fold_vpclmulqdq, crc32_fold_vpclmulqdq_copy, crc32_fold_vpclmulqdq_final, crc32_fold_vpclmulqdq_reset, crc32_vpclmulqdq};

#[cfg(feature = "disable_runtime_cpu_detection")]
pub const native: crate::generic_functions::native_s = {
    #[allow(unused_mut)]
    let mut ft = crate::generic_functions::native;
    // X86 - SSE2
    #[cfg(any(all(feature = "x86_sse2", target_feature = "sse2"), target_arch = "x86_64", feature = "x86_nocheck_sse2"))]
    {
        ft.chunkmemset_safe = chunkmemset_safe_sse2;
        ft.chunksize = chunksize_sse2;
        ft.inflate_fast = inflate_fast_sse2;
        ft.slide_hash = slide_hash_sse2;
        #[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
        {
            ft.compare256 = compare256_sse2;
            ft.longest_match = longest_match_sse2;
            ft.longest_match_slow = longest_match_slow_sse2;
            #[cfg(not(feature = "without_chorba"))]
            {
                ft.crc32 = crc32_chorba_sse2;
            }
        }
    }
    // X86 - SSSE3
    #[cfg(all(feature = "x86_ssse3", target_feature = "ssse3"))]
    {
        ft.adler32 = adler32_ssse3;
        ft.chunkmemset_safe = chunkmemset_safe_ssse3;
        ft.inflate_fast = inflate_fast_ssse3;
    }
    // X86 - SSE4.1
    #[cfg(all(not(feature = "without_chorba"), feature = "x86_sse41", target_feature = "sse4.1"))]
    {
        ft.crc32 = crc32_chorba_sse41;
    }
    // X86 - SSE4.2
    #[cfg(all(feature = "x86_sse42", target_feature = "sse4.2"))]
    {
        ft.adler32_fold_copy = adler32_fold_copy_sse42;
    }
    // X86 - PCLMUL
    #[cfg(all(feature = "x86_pclmulqdq_crc", target_feature = "pclmulqdq"))]
    {
        ft.crc32 = crc32_pclmulqdq;
        ft.crc32_fold = crc32_fold_pclmulqdq;
        ft.crc32_fold_copy = crc32_fold_pclmulqdq_copy;
        ft.crc32_fold_final = crc32_fold_pclmulqdq_final;
        ft.crc32_fold_reset = crc32_fold_pclmulqdq_reset;
    }
    // X86 - AVX2
    #[cfg(all(feature = "x86_avx2", target_feature = "avx2"))]
    {
        ft.adler32 = adler32_avx2;
        ft.adler32_fold_copy = adler32_fold_copy_avx2;
        ft.chunkmemset_safe = chunkmemset_safe_avx2;
        ft.chunksize = chunksize_avx2;
        ft.inflate_fast = inflate_fast_avx2;
        ft.slide_hash = slide_hash_avx2;
        #[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
        {
            ft.compare256 = compare256_avx2;
            ft.longest_match = longest_match_avx2;
            ft.longest_match_slow = longest_match_slow_avx2;
        }
    }
    // X86 - AVX512 (F,DQ,BW,Vl)
    #[cfg(all(feature = "x86_avx512", target_feature = "avx512f", target_feature = "avx512dq", target_feature = "avx512bw", target_feature = "avx512vl"))]
    {
        ft.adler32 = adler32_avx512;
        ft.adler32_fold_copy = adler32_fold_copy_avx512;
        ft.chunkmemset_safe = chunkmemset_safe_avx512;
        ft.chunksize = chunksize_avx512;
        ft.inflate_fast = inflate_fast_avx512;
        #[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
        {
            ft.compare256 = compare256_avx512;
            ft.longest_match = longest_match_avx512;
            ft.longest_match_slow = longest_match_slow_avx512;
        }
        // X86 - AVX512 (VNNI)
        #[cfg(all(feature = "x86_avx512vnni", target_feature = "avx512vnni"))]
        {
            ft.adler32 = adler32_avx512_vnni;
            ft.adler32_fold_copy = adler32_fold_copy_avx512_vnni;
        }
        // X86 - VPCLMULQDQ
        #[cfg(all(target_feature = "pclmulqdq", target_feature = "avx512f", target_feature = "vpclmulqdq"))]
        {
            ft.crc32 = crc32_vpclmulqdq;
            ft.crc32_fold = crc32_fold_vpclmulqdq;
            ft.crc32_fold_copy = crc32_fold_vpclmulqdq_copy;
            ft.crc32_fold_final = crc32_fold_vpclmulqdq_final;
            ft.crc32_fold_reset = crc32_fold_vpclmulqdq_reset;
        }
    }
    ft
};
