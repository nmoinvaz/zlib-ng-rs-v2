/* power_features.rs -- check for POWER CPU features
 * Copyright (C) 2020 Matheus Castanho <msc@linux.ibm.com>, IBM
 * Copyright (C) 2021 Mika T. Lindqvist <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
/* power_features.rs - POWER feature check
 * Copyright (C) 2020 Matheus Castanho <msc@linux.ibm.com>, IBM
 * Copyright (C) 2021-2022 Mika T. Lindqvist <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::ffi::{c_int, c_ulong};

unsafe extern "C" {
    fn getauxval(r#type: c_ulong) -> c_ulong;
}
const AT_HWCAP: c_ulong = 16;
const AT_HWCAP2: c_ulong = 26;
const PPC_FEATURE_HAS_ALTIVEC: c_ulong = 0x10000000;
const PPC_FEATURE2_ARCH_2_07: c_ulong = 0x80000000;
const PPC_FEATURE2_ARCH_3_00: c_ulong = 0x00800000;

pub static mut power_cpu_has_altivec: c_int = 0;
pub static mut power_cpu_has_arch_2_07: c_int = 0;
pub static mut power_cpu_has_arch_3_00: c_int = 0;

pub unsafe fn power_check_features() {
    #[cfg(feature = "ppc_features")]
    {
        let hwcap: c_ulong;
        hwcap = getauxval(AT_HWCAP);

        if hwcap & PPC_FEATURE_HAS_ALTIVEC != 0 {
            power_cpu_has_altivec = 1;
        }
    }

    #[cfg(feature = "power_features")]
    {
        let hwcap2: c_ulong;
        hwcap2 = getauxval(AT_HWCAP2);

        if hwcap2 & PPC_FEATURE2_ARCH_2_07 != 0 {
            power_cpu_has_arch_2_07 = 1;
        }
        if hwcap2 & PPC_FEATURE2_ARCH_3_00 != 0 {
            power_cpu_has_arch_3_00 = 1;
        }
    }
}
