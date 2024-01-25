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

#[cfg(target_os = "freebsd")]
unsafe extern "C" {
    fn elf_aux_info(aux: c_int, buf: *mut core::ffi::c_void, buflen: c_int) -> c_int;
}
#[cfg(not(target_os = "freebsd"))]
unsafe extern "C" {
    fn getauxval(r#type: c_ulong) -> c_ulong;
}
#[cfg(target_os = "freebsd")]
const AT_HWCAP: c_int = 25;
#[cfg(target_os = "freebsd")]
const AT_HWCAP2: c_int = 26;
#[cfg(not(target_os = "freebsd"))]
const AT_HWCAP: c_ulong = 16;
#[cfg(not(target_os = "freebsd"))]
const AT_HWCAP2: c_ulong = 26;
const PPC_FEATURE_HAS_ALTIVEC: c_ulong = 0x10000000;
const PPC_FEATURE2_ARCH_2_07: c_ulong = 0x80000000;
const PPC_FEATURE2_ARCH_3_00: c_ulong = 0x00800000;

pub struct power_cpu_features {
    pub has_altivec: c_int,
    pub has_arch_2_07: c_int,
    pub has_arch_3_00: c_int,
}

#[cfg(feature = "ppc_vmx")]
pub use crate::adler32_vmx::adler32_vmx;
#[cfg(feature = "ppc_vmx")]
pub use crate::slide_hash_vmx::slide_hash_vmx;
#[cfg(feature = "power8_vsx")]
pub use crate::adler32_power8::adler32_power8;
#[cfg(feature = "power8_vsx")]
pub use crate::chunkset_power8::{chunkmemset_safe_power8, chunksize_power8, inflate_fast_power8};
#[cfg(feature = "power8_vsx_crc32")]
pub use crate::crc32_power8::crc32_power8;
#[cfg(feature = "power8_vsx")]
pub use crate::slide_hash_power8::slide_hash_power8;
#[cfg(feature = "power9")]
pub use crate::compare256_power9::compare256_power9;
#[cfg(feature = "power9")]
pub use crate::compare256_power9::longest_match_power9;
#[cfg(feature = "power9")]
pub use crate::compare256_power9::longest_match_slow_power9;

pub unsafe fn power_check_features(features: *mut power_cpu_features) {
    #[cfg(feature = "ppc_features")]
    {
        #[cfg(target_os = "freebsd")]
        let mut hwcap: c_ulong = 0;
        #[cfg(target_os = "freebsd")]
        elf_aux_info(AT_HWCAP, &raw mut hwcap as _, size_of_val(&hwcap) as c_int);
        #[cfg(not(target_os = "freebsd"))]
        let hwcap: c_ulong = getauxval(AT_HWCAP);

        if hwcap & PPC_FEATURE_HAS_ALTIVEC != 0 {
            (*features).has_altivec = 1;
        }
    }

    #[cfg(feature = "power_features")]
    {
        #[cfg(target_os = "freebsd")]
        let mut hwcap2: c_ulong = 0;
        #[cfg(target_os = "freebsd")]
        elf_aux_info(AT_HWCAP2, &raw mut hwcap2 as _, size_of_val(&hwcap2) as c_int);
        #[cfg(not(target_os = "freebsd"))]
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
