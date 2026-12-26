/* loongarch_natives.rs -- LoongArch compile-time feature detection macros.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

// All known CPUs have crc instructions
pub const LOONGARCH_CRC_NATIVE: bool = cfg!(all(feature = "loongarch_crc", target_arch = "loongarch64"));
pub const LOONGARCH_LSX_NATIVE: bool = cfg!(all(feature = "loongarch_lsx", target_feature = "lsx"));
pub const LOONGARCH_LASX_NATIVE: bool = cfg!(all(feature = "loongarch_lasx", target_feature = "lasx"));
