/* arm_functions.rs -- ARM implementations for arch-specific functions.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "arm_neon")]
pub use crate::adler32_neon::{adler32_copy_neon, adler32_neon};
#[cfg(feature = "arm_neon")]
pub use crate::chunkset_neon::{chunkmemset_safe_neon, inflate_fast_neon};
#[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
pub use crate::compare256_neon::compare256_neon;
#[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
pub use crate::compare256_neon::longest_match_neon;
#[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
pub use crate::compare256_neon::longest_match_slow_neon;
#[cfg(feature = "arm_neon")]
pub use crate::slide_hash_neon::slide_hash_neon;
#[cfg(feature = "arm_crc32")]
pub use crate::crc32_armv8::{crc32_armv8, crc32_copy_armv8};
#[cfg(feature = "arm_pmull_eor3")]
pub use crate::crc32_armv8_pmull_eor3::{crc32_armv8_pmull_eor3, crc32_copy_armv8_pmull_eor3};
#[cfg(feature = "arm_simd")]
pub use crate::slide_hash_armv6::slide_hash_armv6;

#[cfg(feature = "disable_runtime_cpu_detection")]
pub const native: crate::generic_functions::native_s = {
    #[allow(unused_mut)]
    let mut ft = crate::generic_functions::native;
    // ARM - SIMD
    #[cfg(any(all(feature = "arm_simd", target_feature = "v6", target_feature = "dsp"), feature = "arm_nocheck_simd"))]
    {
        ft.slide_hash = slide_hash_armv6;
    }
    // ARM - NEON
    #[cfg(any(all(feature = "arm_neon", target_feature = "neon"), feature = "arm_nocheck_neon"))]
    {
        ft.adler32 = adler32_neon;
        ft.adler32_copy = adler32_copy_neon;
        ft.chunkmemset_safe = chunkmemset_safe_neon;
        ft.inflate_fast = inflate_fast_neon;
        ft.slide_hash = slide_hash_neon;
        #[cfg(feature = "have_builtin_ctzll")]
        {
            ft.compare256 = compare256_neon;
            ft.longest_match = longest_match_neon;
            ft.longest_match_slow = longest_match_slow_neon;
        }
    }
    // ARM - CRC32
    #[cfg(all(feature = "arm_crc32", target_feature = "crc"))]
    {
        ft.crc32 = crc32_armv8;
        ft.crc32_copy = crc32_copy_armv8;
    }
    // ARM - PMULL EOR3
    #[cfg(all(feature = "arm_pmull_eor3", target_feature = "crc", target_feature = "aes", target_feature = "sha3"))]
    {
        ft.crc32 = crc32_armv8_pmull_eor3;
        ft.crc32_copy = crc32_copy_armv8_pmull_eor3;
    }
    ft
};
