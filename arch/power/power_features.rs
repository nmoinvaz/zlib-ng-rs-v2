/* power_features.rs -- check for POWER CPU features
 * Copyright (C) 2020 Matheus Castanho <msc@linux.ibm.com>, IBM
 * Copyright (C) 2021 Mika T. Lindqvist <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
/* power_features.rs - POWER feature check
 * Copyright (C) 2020 Matheus Castanho <msc@linux.ibm.com>, IBM
 * Copyright (C) 2021-2024 Mika T. Lindqvist <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::ffi::{c_int, c_ulong};

#[cfg(any(target_os = "freebsd", target_os = "openbsd"))]
unsafe extern "C" {
    fn elf_aux_info(aux: c_int, buf: *mut core::ffi::c_void, buflen: c_int) -> c_int;
}
#[cfg(not(any(target_os = "freebsd", target_os = "openbsd")))]
unsafe extern "C" {
    fn getauxval(r#type: c_ulong) -> c_ulong;
}
#[cfg(any(target_os = "freebsd", target_os = "openbsd"))]
const AT_HWCAP: c_int = 25;
#[cfg(any(target_os = "freebsd", target_os = "openbsd"))]
const AT_HWCAP2: c_int = 26;
#[cfg(not(any(target_os = "freebsd", target_os = "openbsd")))]
const AT_HWCAP: c_ulong = 16;
#[cfg(not(any(target_os = "freebsd", target_os = "openbsd")))]
const AT_HWCAP2: c_ulong = 26;
const PPC_FEATURE_HAS_ALTIVEC: c_ulong = 0x10000000;
const PPC_FEATURE2_ARCH_2_07: c_ulong = 0x80000000;
const PPC_FEATURE2_ARCH_3_00: c_ulong = 0x00800000;

pub struct power_cpu_features {
    pub has_altivec: c_int,
    pub has_arch_2_07: c_int,
    pub has_arch_3_00: c_int,
}

pub unsafe fn power_check_features(features: *mut power_cpu_features) {
    #[cfg(feature = "ppc_features")]
    {
        #[cfg(any(target_os = "freebsd", target_os = "openbsd"))]
        let mut hwcap: c_ulong = 0;
        #[cfg(any(target_os = "freebsd", target_os = "openbsd"))]
        if elf_aux_info(AT_HWCAP, &raw mut hwcap as _, size_of_val(&hwcap) as c_int) != 0 {
            hwcap = 0;
        }
        #[cfg(not(any(target_os = "freebsd", target_os = "openbsd")))]
        let hwcap: c_ulong = getauxval(AT_HWCAP);

        if hwcap & PPC_FEATURE_HAS_ALTIVEC != 0 {
            (*features).has_altivec = 1;
        }
    }

    #[cfg(feature = "power_features")]
    {
        #[cfg(any(target_os = "freebsd", target_os = "openbsd"))]
        let mut hwcap2: c_ulong = 0;
        #[cfg(any(target_os = "freebsd", target_os = "openbsd"))]
        if elf_aux_info(AT_HWCAP2, &raw mut hwcap2 as _, size_of_val(&hwcap2) as c_int) != 0 {
            hwcap2 = 0;
        }
        #[cfg(not(any(target_os = "freebsd", target_os = "openbsd")))]
        let hwcap2: c_ulong = getauxval(AT_HWCAP2);

        #[cfg(feature = "power8_vsx")]
        if hwcap2 & PPC_FEATURE2_ARCH_2_07 != 0 {
            (*features).has_arch_2_07 = 1;
        }
        #[cfg(feature = "power9")]
        if hwcap2 & PPC_FEATURE2_ARCH_3_00 != 0 {
            (*features).has_arch_3_00 = 1;
        }
    }
}
