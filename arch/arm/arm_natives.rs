/* arm_natives.rs -- ARM compile-time feature detection macros.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub const ARM_SIMD_NATIVE: bool = cfg!(all(feature = "arm_simd", target_feature = "v6", target_feature = "dsp"));
/* NEON is guaranteed on ARM64 (like SSE2 on x86-64) */
pub const ARM_NEON_NATIVE: bool = cfg!(all(feature = "arm_neon", any(target_feature = "neon", target_pointer_width = "64")));
/* DotProd is optional in ARMv8.2+, mandatory in ARMv8.4+ */
pub const ARM_NEON_DOTPROD_NATIVE: bool = cfg!(all(feature = "arm_neon_dotprod", target_feature = "dotprod"));
/* CRC32 is optional in ARMv8.0, mandatory in ARMv8.1+ */
pub const ARM_CRC32_NATIVE: bool = cfg!(all(feature = "arm_crc32", target_feature = "crc"));
pub const ARM_PMULL_EOR3_NATIVE: bool = cfg!(all(feature = "arm_pmull_eor3", target_feature = "crc", target_feature = "aes", target_feature = "sha3"));
