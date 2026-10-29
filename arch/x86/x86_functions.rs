/* x86_functions.rs -- x86 implementations for arch-specific functions.
 * Copyright (C) 2013 Intel Corporation Jim Kukunas
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub use crate::x86_natives::*;

pub const CRC32_BRAID_FALLBACK: bool = !X86_PCLMULQDQ_NATIVE;
pub const CRC32_CHORBA_FALLBACK: bool = CRC32_BRAID_FALLBACK && cfg!(not(feature = "without_chorba"));
pub const CRC32_CHORBA_SSE_FALLBACK: bool = CRC32_BRAID_FALLBACK;

#[cfg(feature = "x86_sse2")]
pub use crate::chunkset_sse2::{chunkmemset_safe_sse2, inflate_fast_sse2, inflate_fast_safe_sse2};
#[cfg(feature = "x86_sse2")]
pub use crate::compare256_sse2::{compare256_sse2, longest_match_slow_knuth_sse2, longest_match_slow_roll_sse2, longest_match_sse2};
#[cfg(feature = "x86_sse2")]
pub use crate::slide_hash_sse2::{slide_hash_head_sse2, slide_hash_sse2};
#[cfg(feature = "x86_sse2")]
pub use crate::crc32_chorba_sse2::{chorba_small_nondestructive_sse2, crc32_chorba_sse2, crc32_copy_chorba_sse2};

pub const CHUNKSET_FALLBACK: bool = !X86_SSE2_NATIVE;
pub const COMPARE256_FALLBACK: bool = !X86_SSE2_NATIVE;
pub const SLIDE_HASH_FALLBACK: bool = !X86_SSE2_NATIVE;

#[cfg(feature = "x86_ssse3")]
pub use crate::adler32_ssse3::{adler32_copy_ssse3, adler32_ssse3};
#[cfg(feature = "x86_ssse3")]
pub use crate::chunkset_ssse3::{chunkmemset_safe_ssse3, inflate_fast_ssse3, inflate_fast_safe_ssse3};

pub const ADLER32_FALLBACK: bool = !X86_SSSE3_NATIVE;

#[cfg(feature = "x86_sse41")]
pub use crate::crc32_chorba_sse41::{crc32_chorba_sse41, crc32_copy_chorba_sse41};
#[cfg(feature = "x86_sse42")]
pub use crate::adler32_sse42::adler32_copy_sse42;
#[cfg(feature = "x86_avx2")]
pub use crate::adler32_avx2::adler32_avx2;
#[cfg(feature = "x86_avx2")]
pub use crate::adler32_avx2::adler32_copy_avx2;
#[cfg(feature = "x86_avx2")]
pub use crate::chunkset_avx2::{chunkmemset_safe_avx2, inflate_fast_avx2, inflate_fast_safe_avx2};
#[cfg(feature = "x86_avx2")]
pub use crate::compare256_avx2::{compare256_avx2, longest_match_avx2, longest_match_slow_knuth_avx2, longest_match_slow_roll_avx2};
#[cfg(feature = "x86_avx2")]
pub use crate::slide_hash_avx2::{slide_hash_avx2, slide_hash_head_avx2};
#[cfg(feature = "x86_avx512")]
pub use crate::adler32_avx512::adler32_avx512;
#[cfg(feature = "x86_avx512")]
pub use crate::adler32_avx512::adler32_copy_avx512;
#[cfg(feature = "x86_avx512")]
pub use crate::chunkset_avx512::{chunkmemset_safe_avx512, inflate_fast_avx512, inflate_fast_safe_avx512};
#[cfg(feature = "x86_avx512")]
pub use crate::compare256_avx512::{compare256_avx512, longest_match_avx512, longest_match_slow_knuth_avx512, longest_match_slow_roll_avx512};
#[cfg(feature = "x86_avx512vnni")]
pub use crate::adler32_avx512_vnni::adler32_avx512_vnni;
#[cfg(feature = "x86_avx512vnni")]
pub use crate::adler32_avx512_vnni::adler32_copy_avx512_vnni;
#[cfg(feature = "x86_avx2vnni")]
pub use crate::adler32_avx2_vnni::adler32_avx2_vnni;
//pub use crate::adler32_avx2_vnni::adler32_copy_avx2_vnni;
#[cfg(feature = "x86_pclmulqdq_crc")]
pub use crate::crc32_pclmulqdq::{crc32_copy_pclmulqdq, crc32_pclmulqdq};
#[cfg(feature = "x86_vpclmulqdq_avx2")]
pub use crate::crc32_vpclmulqdq_avx2::{crc32_copy_vpclmulqdq_avx2, crc32_vpclmulqdq_avx2};
#[cfg(feature = "x86_vpclmulqdq_avx512")]
pub use crate::crc32_vpclmulqdq_avx512::{crc32_copy_vpclmulqdq_avx512, crc32_vpclmulqdq_avx512};

#[cfg(feature = "disable_runtime_cpu_detection")]
pub const native: crate::generic_functions::native_s = {
    #[allow(unused_mut)]
    let mut ft = crate::generic_functions::native;
    // X86 - SSE2
    #[cfg(feature = "x86_sse2")]
    if X86_SSE2_NATIVE {
        ft.chunkmemset_safe = chunkmemset_safe_sse2;
        ft.compare256 = compare256_sse2;
        ft.inflate_fast = inflate_fast_sse2;
        ft.inflate_fast_safe = inflate_fast_safe_sse2;
        ft.longest_match = longest_match_sse2;
        ft.longest_match_slow_knuth = longest_match_slow_knuth_sse2;
        ft.longest_match_slow_roll = longest_match_slow_roll_sse2;
        if CRC32_CHORBA_SSE_FALLBACK {
            ft.crc32 = crc32_chorba_sse2;
            ft.crc32_copy = crc32_copy_chorba_sse2;
        }
        ft.slide_hash = slide_hash_sse2;
        ft.slide_hash_head = slide_hash_head_sse2;
    }
    // X86 - SSSE3
    #[cfg(feature = "x86_ssse3")]
    if X86_SSSE3_NATIVE {
        ft.adler32 = adler32_ssse3;
        ft.adler32_copy = adler32_copy_ssse3;
        ft.chunkmemset_safe = chunkmemset_safe_ssse3;
        ft.inflate_fast = inflate_fast_ssse3;
        ft.inflate_fast_safe = inflate_fast_safe_ssse3;
    }
    // X86 - SSE4.1
    #[cfg(feature = "x86_sse41")]
    if X86_SSE41_NATIVE {
        if CRC32_CHORBA_SSE_FALLBACK {
            ft.crc32 = crc32_chorba_sse41;
            ft.crc32_copy = crc32_copy_chorba_sse41;
        }
    }
    // X86 - SSE4.2
    #[cfg(feature = "x86_sse42")]
    if X86_SSE42_NATIVE {
        ft.adler32_copy = adler32_copy_sse42;
    }
    // X86 - PCLMUL
    #[cfg(feature = "x86_pclmulqdq_crc")]
    if X86_PCLMULQDQ_NATIVE {
        ft.crc32 = crc32_pclmulqdq;
        ft.crc32_copy = crc32_copy_pclmulqdq;
    }
    // X86 - AVX2
    #[cfg(feature = "x86_avx2")]
    if X86_AVX2_NATIVE {
        ft.adler32 = adler32_avx2;
        ft.adler32_copy = adler32_copy_avx2;
        ft.chunkmemset_safe = chunkmemset_safe_avx2;
        ft.compare256 = compare256_avx2;
        ft.inflate_fast = inflate_fast_avx2;
        ft.inflate_fast_safe = inflate_fast_safe_avx2;
        ft.longest_match = longest_match_avx2;
        ft.longest_match_slow_knuth = longest_match_slow_knuth_avx2;
        ft.longest_match_slow_roll = longest_match_slow_roll_avx2;
        ft.slide_hash = slide_hash_avx2;
        ft.slide_hash_head = slide_hash_head_avx2;
    }
    // X86 - AVX2 (VNNI)
    #[cfg(all(feature = "x86_avx2vnni", target_feature = "avxvnni"))]
    {
        ft.adler32 = adler32_avx2_vnni;
    }
    // X86 - AVX512 (F,DQ,BW,Vl)
    #[cfg(feature = "x86_avx512")]
    if X86_AVX512_NATIVE {
        ft.adler32 = adler32_avx512;
        ft.adler32_copy = adler32_copy_avx512;
        ft.chunkmemset_safe = chunkmemset_safe_avx512;
        ft.compare256 = compare256_avx512;
        ft.inflate_fast = inflate_fast_avx512;
        ft.inflate_fast_safe = inflate_fast_safe_avx512;
        ft.longest_match = longest_match_avx512;
        ft.longest_match_slow_knuth = longest_match_slow_knuth_avx512;
        ft.longest_match_slow_roll = longest_match_slow_roll_avx512;
        // X86 - AVX512 (VNNI)
        #[cfg(feature = "x86_avx512vnni")]
        if X86_AVX512VNNI_NATIVE {
            ft.adler32 = adler32_avx512_vnni;
            ft.adler32_copy = adler32_copy_avx512_vnni;
        }
    }
    // X86 - VPCLMULQDQ
    #[cfg(feature = "x86_vpclmulqdq_avx512")]
    if X86_VPCLMULQDQ_AVX512_NATIVE {
        ft.crc32 = crc32_vpclmulqdq_avx512;
        ft.crc32_copy = crc32_copy_vpclmulqdq_avx512;
    }
    #[cfg(feature = "x86_vpclmulqdq_avx2")]
    if !X86_VPCLMULQDQ_AVX512_NATIVE && X86_VPCLMULQDQ_AVX2_NATIVE {
        ft.crc32 = crc32_vpclmulqdq_avx2;
        ft.crc32_copy = crc32_copy_vpclmulqdq_avx2;
    }
    ft
};
