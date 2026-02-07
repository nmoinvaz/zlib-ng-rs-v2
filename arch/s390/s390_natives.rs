/* s390_natives.rs -- s390 compile-time feature detection macros.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub const S390_CRC32_VX_NATIVE: bool = cfg!(all(feature = "s390_crc32_vx", target_feature = "vector"));
