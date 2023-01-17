/* x86_features.rs - x86 feature check
 *
 * Copyright (C) 2013 Intel Corporation. All rights reserved.
 * Author:
 *  Jim Kukunas
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

 /* x86_features.rs -- check for CPU features
 * Copyright (C) 2013 Intel Corporation Jim Kukunas
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::arch::asm;
#[cfg(target_arch = "x86")]
use core::arch::x86::{CpuidResult, __cpuid, __cpuid_count};
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::{CpuidResult, __cpuid, __cpuid_count};
use core::ffi::{c_int, c_uint};

pub static mut x86_cpu_has_avx2: c_int = 0;
pub static mut x86_cpu_has_avx512: c_int = 0;
pub static mut x86_cpu_has_avx512vnni: c_int = 0;
pub static mut x86_cpu_has_sse2: c_int = 0;
pub static mut x86_cpu_has_ssse3: c_int = 0;
pub static mut x86_cpu_has_sse41: c_int = 0;
pub static mut x86_cpu_has_sse42: c_int = 0;
pub static mut x86_cpu_has_pclmulqdq: c_int = 0;
pub static mut x86_cpu_has_vpclmulqdq: c_int = 0;
pub static mut x86_cpu_has_tzcnt: c_int = 0;
pub static mut x86_cpu_has_os_save_ymm: c_int = 0;
pub static mut x86_cpu_has_os_save_zmm: c_int = 0;

#[inline]
unsafe fn xgetbv(xcr: c_uint) -> u64 {
    let (eax, edx): (u32, u32);
    asm!("xgetbv", in("ecx") xcr, out("eax") eax, out("edx") edx, options(nomem, nostack, preserves_flags));
    (edx as u64) << 32 | eax as u64
}

pub unsafe fn x86_check_features() {
    let CpuidResult { eax: maxbasic, .. } = __cpuid(0);
    let CpuidResult { ecx, edx, .. } = __cpuid(1);

    x86_cpu_has_sse2 = (edx & 0x4000000) as c_int;
    x86_cpu_has_ssse3 = (ecx & 0x200) as c_int;
    x86_cpu_has_sse41 = (ecx & 0x80000) as c_int;
    x86_cpu_has_sse42 = (ecx & 0x100000) as c_int;
    x86_cpu_has_pclmulqdq = (ecx & 0x2) as c_int;

    if ecx & 0x08000000 != 0 {
        let xfeature: u64 = xgetbv(0);

        x86_cpu_has_os_save_ymm = ((xfeature & 0x06) == 0x06) as c_int;
        x86_cpu_has_os_save_zmm = ((xfeature & 0xe6) == 0xe6) as c_int;
    } else {
        x86_cpu_has_os_save_ymm = 0;
        x86_cpu_has_os_save_zmm = 0;
    }

    if maxbasic >= 7 {
        let CpuidResult { ebx, ecx, .. } = __cpuid_count(7, 0);

        // check BMI1 bit
        // Reference: https://software.intel.com/sites/default/files/article/405250/how-to-detect-new-instruction-support-in-the-4th-generation-intel-core-processor-family.pdf
        x86_cpu_has_tzcnt = (ebx & 0x8) as c_int;
        x86_cpu_has_vpclmulqdq = (ecx & 0x400) as c_int;

        // check AVX2 bit if the OS supports saving YMM registers
        if x86_cpu_has_os_save_ymm != 0 {
            x86_cpu_has_avx2 = (ebx & 0x20) as c_int;
        } else {
            x86_cpu_has_avx2 = 0;
        }

        // check AVX512 bits if the OS supports saving ZMM registers
        if x86_cpu_has_os_save_zmm != 0 {
            x86_cpu_has_avx512 = (ebx & 0x00010000) as c_int;
            x86_cpu_has_avx512vnni = (ecx & 0x800) as c_int;
        } else {
            x86_cpu_has_avx512 = 0;
            x86_cpu_has_avx512vnni = 0;
        }
    } else {
        x86_cpu_has_tzcnt = 0;
        x86_cpu_has_avx2 = 0;
        x86_cpu_has_avx512 = 0;
        x86_cpu_has_avx512vnni = 0;
        x86_cpu_has_vpclmulqdq = 0;
    }
    #[cfg(feature = "x86_nocheck_tzcnt")]
    Assert!(x86_cpu_has_tzcnt != 0, c"TZCNT is not available");
}
