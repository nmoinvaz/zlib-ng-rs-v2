/* power.rs -- check for POWER CPU features
 * Copyright (C) 2020 Matheus Castanho <msc@linux.ibm.com>, IBM
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
/* POWER feature check
 * Copyright (C) 2020 Matheus Castanho <msc@linux.ibm.com>, IBM
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::ffi::{c_int, c_ulong};

unsafe extern "C" {
    fn getauxval(r#type: c_ulong) -> c_ulong;
}
const AT_HWCAP2: c_ulong = 26;
const PPC_FEATURE2_ARCH_2_07: c_ulong = 0x80000000;

pub static mut power_cpu_has_arch_2_07: c_int = 0;

pub unsafe fn power_check_features() {
    let hwcap2: c_ulong;
    hwcap2 = getauxval(AT_HWCAP2);

    #[cfg(feature = "power8")]
    if hwcap2 & PPC_FEATURE2_ARCH_2_07 != 0 {
        power_cpu_has_arch_2_07 = 1;
    }
}
