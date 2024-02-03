/* s390_functions.rs -- s390 implementations for arch-specific functions.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "s390_crc32_vx")]
pub use crate::crc32_vx::crc32_s390_vx;
