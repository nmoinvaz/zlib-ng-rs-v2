/* arm_functions.rs -- ARM implementations for arch-specific functions.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub use crate::arm_natives::*;

#[cfg(feature = "arm_neon")]
pub use crate::adler32_neon::{adler32_copy_neon, adler32_neon};
#[cfg(feature = "arm_neon")]
pub use crate::chunkset_neon::{chunkmemset_safe_neon, inflate_fast_neon, inflate_fast_safe_neon};
#[cfg(feature = "arm_neon")]
pub use crate::compare256_neon::{compare256_neon, longest_match_neon, longest_match_slow_knuth_neon, longest_match_slow_roll_neon};
#[cfg(feature = "arm_neon")]
pub use crate::slide_hash_neon::{slide_hash_head_neon, slide_hash_neon};

#[cfg(feature = "arm_neon_dotprod")]
pub use crate::adler32_neon_dotprod::{adler32_copy_neon_dotprod, adler32_neon_dotprod};

pub const ADLER32_FALLBACK: bool = !ARM_NEON_NATIVE;
pub const CHUNKSET_FALLBACK: bool = !ARM_NEON_NATIVE;
pub const COMPARE256_FALLBACK: bool = !ARM_NEON_NATIVE;
pub const SLIDE_HASH_FALLBACK: bool = !ARM_NEON_NATIVE && !ARM_SIMD_NATIVE;

#[cfg(feature = "arm_crc32")]
pub use crate::crc32_armv8::{crc32_armv8, crc32_copy_armv8};
#[cfg(feature = "arm_pmull_eor3")]
pub use crate::crc32_armv8_pmull_eor3::{crc32_armv8_pmull_eor3, crc32_copy_armv8_pmull_eor3};

pub const CRC32_BRAID_FALLBACK: bool = !ARM_CRC32_NATIVE && !ARM_PMULL_EOR3_NATIVE;
pub const CRC32_CHORBA_FALLBACK: bool = CRC32_BRAID_FALLBACK && cfg!(not(feature = "without_chorba"));

#[cfg(feature = "arm_simd")]
pub use crate::slide_hash_armv6::{slide_hash_armv6, slide_hash_head_armv6};

#[cfg(feature = "disable_runtime_cpu_detection")]
pub const native: crate::generic_functions::native_s = {
    #[allow(unused_mut)]
    let mut ft = crate::generic_functions::native;
    // ARM - SIMD
    #[cfg(feature = "arm_simd")]
    if ARM_SIMD_NATIVE {
        ft.slide_hash = slide_hash_armv6;
        ft.slide_hash_head = slide_hash_head_armv6;
    }
    // ARM - NEON
    #[cfg(feature = "arm_neon")]
    if ARM_NEON_NATIVE {
        ft.adler32 = adler32_neon;
        ft.adler32_copy = adler32_copy_neon;
        ft.chunkmemset_safe = chunkmemset_safe_neon;
        ft.compare256 = compare256_neon;
        ft.inflate_fast = inflate_fast_neon;
        ft.inflate_fast_safe = inflate_fast_safe_neon;
        ft.longest_match = longest_match_neon;
        ft.longest_match_slow_knuth = longest_match_slow_knuth_neon;
        ft.longest_match_slow_roll = longest_match_slow_roll_neon;
        ft.slide_hash = slide_hash_neon;
        ft.slide_hash_head = slide_hash_head_neon;
    }
    // ARM - NEON DotProd
    #[cfg(feature = "arm_neon_dotprod")]
    if ARM_NEON_DOTPROD_NATIVE {
        ft.adler32 = adler32_neon_dotprod;
        ft.adler32_copy = adler32_copy_neon_dotprod;
    }
    // ARM - CRC32
    #[cfg(feature = "arm_crc32")]
    if ARM_CRC32_NATIVE {
        ft.crc32 = crc32_armv8;
        ft.crc32_copy = crc32_copy_armv8;
    }
    // ARM - PMULL EOR3
    #[cfg(feature = "arm_pmull_eor3")]
    if ARM_PMULL_EOR3_NATIVE {
        ft.crc32 = crc32_armv8_pmull_eor3;
        ft.crc32_copy = crc32_copy_armv8_pmull_eor3;
    }
    ft
};
