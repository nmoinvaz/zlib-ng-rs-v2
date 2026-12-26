/* arch_natives.rs -- Compile-time feature detection macros for all architectures.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "arm_features")]
pub use crate::arm_natives::*;
#[cfg(feature = "loongarch_features")]
pub use crate::loongarch_natives::*;
#[cfg(feature = "mips_features")]
pub use crate::mips_natives::*;
#[cfg(any(feature = "ppc_features", feature = "power_features"))]
pub use crate::power_natives::*;
#[cfg(feature = "riscv_features")]
pub use crate::riscv_natives::*;
#[cfg(feature = "s390_features")]
pub use crate::s390_natives::*;
#[cfg(feature = "x86_features")]
pub use crate::x86_natives::*;
