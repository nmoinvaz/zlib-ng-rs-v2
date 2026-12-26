/* arch_functions.rs -- Arch-specific function prototypes.
 * Copyright (C) 2017 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "arm_features")]
#[allow(unused_imports)]
pub use crate::arm_functions::*;
#[cfg(all(feature = "disable_runtime_cpu_detection", feature = "arm_features"))]
pub use crate::arm_functions::native;
pub use crate::generic_functions::*;
#[cfg(feature = "loongarch_features")]
pub use crate::loongarch_functions::*;
#[cfg(all(feature = "disable_runtime_cpu_detection", feature = "loongarch_features"))]
pub use crate::loongarch_functions::native;
#[cfg(feature = "mips_features")]
pub use crate::mips_functions::*;
#[cfg(all(feature = "disable_runtime_cpu_detection", feature = "mips_features"))]
pub use crate::mips_functions::native;
#[cfg(any(feature = "ppc_features", feature = "power_features"))]
pub use crate::power_functions::*;
#[cfg(all(feature = "disable_runtime_cpu_detection", any(feature = "ppc_features", feature = "power_features")))]
pub use crate::power_functions::native;
#[cfg(feature = "riscv_features")]
pub use crate::riscv_functions::*;
#[cfg(all(feature = "disable_runtime_cpu_detection", feature = "riscv_features"))]
pub use crate::riscv_functions::native;
#[cfg(feature = "s390_features")]
pub use crate::s390_functions::*;
#[cfg(all(feature = "disable_runtime_cpu_detection", feature = "s390_features"))]
pub use crate::s390_functions::native;
#[cfg(feature = "x86_features")]
pub use crate::x86_functions::*;
#[cfg(all(feature = "disable_runtime_cpu_detection", feature = "x86_features"))]
pub use crate::x86_functions::native;

/* All fallbacks are needed when no architecture is detected */
#[cfg(any(feature = "with_all_fallbacks", not(any(feature = "arm_features", feature = "loongarch_features", feature = "mips_features", feature = "ppc_features", feature = "power_features", feature = "riscv_features", feature = "s390_features", feature = "x86_features"))))]
mod all_fallbacks {
    pub const ADLER32_FALLBACK: bool = true;
    pub const CHUNKSET_FALLBACK: bool = true;
    pub const COMPARE256_FALLBACK: bool = true;
    pub const CRC32_BRAID_FALLBACK: bool = true;
    pub const CRC32_CHORBA_FALLBACK: bool = cfg!(not(feature = "without_chorba"));
    pub const SLIDE_HASH_FALLBACK: bool = true;
}
#[cfg(any(feature = "with_all_fallbacks", not(any(feature = "arm_features", feature = "loongarch_features", feature = "mips_features", feature = "ppc_features", feature = "power_features", feature = "riscv_features", feature = "s390_features", feature = "x86_features"))))]
pub use all_fallbacks::{ADLER32_FALLBACK, CHUNKSET_FALLBACK, COMPARE256_FALLBACK, CRC32_BRAID_FALLBACK, CRC32_CHORBA_FALLBACK, SLIDE_HASH_FALLBACK};
