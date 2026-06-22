/* mips_features.rs - MIPS feature check
 * Copyright (C) 2026 Mika T. Lindqvist <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::ffi::{c_int, c_ulong};

const AT_HWCAP: c_ulong = 16;
const HWCAP_MIPS_MSA: c_ulong = 1 << 1;

unsafe extern "C" {
    fn getauxval(r#type: c_ulong) -> c_ulong;
}

pub struct mips_cpu_features {
    pub has_msa: c_int,
}

pub unsafe fn mips_check_features(features: *mut mips_cpu_features) {
    #[cfg(feature = "mips_msa")]
    {
        let hwcap: c_ulong = getauxval(AT_HWCAP);

        if hwcap & HWCAP_MIPS_MSA != 0 {
            (*features).has_msa = 1;
        }
    }
}
