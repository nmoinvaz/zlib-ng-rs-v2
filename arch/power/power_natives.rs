/* power_natives.rs -- POWER compile-time feature detection macros.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub const PPC_VMX_NATIVE: bool = cfg!(all(feature = "ppc_vmx", target_feature = "altivec"));
pub const POWER8_VSX_NATIVE: bool = cfg!(all(feature = "power8_vsx", target_feature = "power8-vector", target_feature = "vsx"));
pub const POWER8_VSX_CRC32_NATIVE: bool = cfg!(all(feature = "power8_vsx_crc32", target_feature = "power8-vector", target_feature = "vsx"));
pub const POWER9_NATIVE: bool = cfg!(all(feature = "power9", target_feature = "power9-vector"));
