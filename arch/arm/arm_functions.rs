/* arm_functions.rs -- ARM implementations for arch-specific functions.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "arm_neon")]
pub use crate::adler32_neon::adler32_neon;
#[cfg(feature = "arm_neon")]
pub use crate::chunkset_neon::{chunkmemset_safe_neon, chunksize_neon, inflate_fast_neon};
#[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
pub use crate::compare256_neon::compare256_neon;
#[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
pub use crate::compare256_neon::longest_match_neon;
#[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
pub use crate::compare256_neon::longest_match_slow_neon;
#[cfg(feature = "arm_neon")]
pub use crate::slide_hash_neon::slide_hash_neon;
#[cfg(feature = "arm_acle")]
pub use crate::crc32_acle::crc32_acle;
#[cfg(feature = "arm_acle")]
pub use crate::insert_string_acle::insert_string_acle;
#[cfg(feature = "arm_acle")]
pub use crate::insert_string_acle::quick_insert_string_acle;
#[cfg(feature = "arm_acle")]
pub use crate::insert_string_acle::update_hash_acle;
#[cfg(feature = "arm_simd")]
pub use crate::slide_hash_armv6::slide_hash_armv6;
