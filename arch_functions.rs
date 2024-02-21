/* arch_functions.rs -- Arch-specific function prototypes.
 * Copyright (C) 2017 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "arm_features")]
#[allow(unused_imports)]
pub use crate::arm_functions::*;
pub use crate::generic_functions::*;
#[cfg(any(feature = "ppc_features", feature = "power_features"))]
pub use crate::power_functions::*;
#[cfg(feature = "riscv_features")]
pub use crate::riscv_functions::*;
#[cfg(feature = "s390_features")]
pub use crate::s390_functions::*;
#[cfg(feature = "x86_features")]
pub use crate::x86_functions::*;
