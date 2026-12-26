/* cpu_features.rs -- CPU architecture feature check
 * Copyright (C) 2017 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "arm_features")]
pub use crate::arm_features::*;
#[cfg(feature = "loongarch_features")]
pub use crate::loongarch_features::*;
#[cfg(feature = "mips_features")]
pub use crate::mips_features::*;
#[cfg(any(feature = "ppc_features", feature = "power_features"))]
pub use crate::power_features::*;
#[cfg(feature = "riscv_features")]
pub use crate::riscv_features::*;
#[cfg(feature = "s390_features")]
pub use crate::s390_features::*;
#[cfg(feature = "x86_features")]
pub use crate::x86_features::*;
use core::ptr::write_bytes;

pub struct cpu_features {
    #[cfg(feature = "x86_features")]
    pub x86: x86_cpu_features,
    #[cfg(feature = "arm_features")]
    pub arm: arm_cpu_features,
    #[cfg(feature = "mips_features")]
    pub mips: mips_cpu_features,
    #[cfg(any(feature = "ppc_features", feature = "power_features"))]
    pub power: power_cpu_features,
    #[cfg(feature = "s390_features")]
    pub s390: s390_cpu_features,
    #[cfg(feature = "riscv_features")]
    pub riscv: riscv_cpu_features,
    #[cfg(feature = "loongarch_features")]
    pub loongarch: loongarch_cpu_features,
}

pub unsafe fn cpu_check_features(features: *mut cpu_features) {
    write_bytes(features, 0, 1);
    #[cfg(feature = "x86_features")]
    x86_check_features(&raw mut (*features).x86);
    #[cfg(feature = "arm_features")]
    arm_check_features(&raw mut (*features).arm);
    #[cfg(feature = "mips_features")]
    mips_check_features(&raw mut (*features).mips);
    #[cfg(any(feature = "ppc_features", feature = "power_features"))]
    power_check_features(&raw mut (*features).power);
    #[cfg(feature = "s390_features")]
    s390_check_features(&raw mut (*features).s390);
    #[cfg(feature = "riscv_features")]
    riscv_check_features(&raw mut (*features).riscv);
    #[cfg(feature = "loongarch_features")]
    loongarch_check_features(&raw mut (*features).loongarch);
}
