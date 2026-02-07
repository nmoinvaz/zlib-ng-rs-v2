/* riscv_natives.rs -- RISCV compile-time feature detection macros.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub const RISCV_RVV_NATIVE: bool = cfg!(all(feature = "riscv_rvv", target_feature = "v", any(target_os = "linux", target_os = "android")));
pub const RISCV_ZBC_NATIVE: bool = cfg!(all(feature = "riscv_crc32_zbc", target_feature = "zbc"));
