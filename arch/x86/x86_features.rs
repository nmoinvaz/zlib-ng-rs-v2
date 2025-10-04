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

pub struct x86_cpu_features {
    pub has_avx2: c_int,
    pub has_avx2vnni: c_int,
    pub has_avx512f: c_int,
    pub has_avx512dq: c_int,
    pub has_avx512bw: c_int,
    pub has_avx512vl: c_int,
    pub has_avx512_common: c_int, // Enabled when AVX512(F,DQ,BW,VL) are all enabled.
    pub has_avx512vnni: c_int,
    pub has_bmi2: c_int,
    pub has_sse2: c_int,
    pub has_ssse3: c_int,
    pub has_sse41: c_int,
    pub has_sse42: c_int,
    pub has_pclmulqdq: c_int,
    pub has_vpclmulqdq: c_int,
    pub has_os_save_ymm: c_int,
    pub has_os_save_zmm: c_int,
}

#[inline]
unsafe fn xgetbv(xcr: c_uint) -> u64 {
    let (eax, edx): (u32, u32);
    asm!("xgetbv", in("ecx") xcr, out("eax") eax, out("edx") edx, options(nomem, nostack, preserves_flags));
    (edx as u64) << 32 | eax as u64
}

pub unsafe fn x86_check_features(features: *mut x86_cpu_features) {
    let CpuidResult { eax: maxbasic, .. } = __cpuid(0);
    let CpuidResult { ecx, edx, .. } = __cpuid(1);

    (*features).has_sse2 = (edx & 0x4000000) as c_int;
    (*features).has_ssse3 = (ecx & 0x200) as c_int;
    (*features).has_sse41 = (ecx & 0x80000) as c_int;
    (*features).has_sse42 = (ecx & 0x100000) as c_int;
    (*features).has_pclmulqdq = (ecx & 0x2) as c_int;

    if ecx & 0x08000000 != 0 {
        let xfeature: u64 = xgetbv(0);

        (*features).has_os_save_ymm = ((xfeature & 0x06) == 0x06) as c_int;
        (*features).has_os_save_zmm = ((xfeature & 0xe6) == 0xe6) as c_int;
    }

    if maxbasic >= 7 {
        // Reference: https://software.intel.com/sites/default/files/article/405250/how-to-detect-new-instruction-support-in-the-4th-generation-intel-core-processor-family.pdf
        let CpuidResult { ebx, ecx, .. } = __cpuid_count(7, 0);

        // check BMI2 bit
        (*features).has_bmi2 = (ebx & 0x100) as c_int;

        // check AVX2 bit if the OS supports saving YMM registers
        if (*features).has_os_save_ymm != 0 {
            (*features).has_avx2 = (ebx & 0x20) as c_int;
            (*features).has_vpclmulqdq = (ecx & 0x400) as c_int;
        }

        // check AVX512 bits if the OS supports saving ZMM registers
        if (*features).has_os_save_zmm != 0 {
            (*features).has_avx512f = (ebx & 0x00010000) as c_int;
            if (*features).has_avx512f != 0 {
                // According to the Intel Software Developer's Manual, AVX512F must be enabled too in order to enable
                // AVX512(DQ,BW,VL).
                (*features).has_avx512dq = (ebx & 0x00020000) as c_int;
                (*features).has_avx512bw = (ebx & 0x40000000) as c_int;
                (*features).has_avx512vl = (ebx & 0x80000000) as c_int;
            }
            (*features).has_avx512_common = ((*features).has_avx512f != 0 && (*features).has_avx512dq != 0 && (*features).has_avx512bw != 0 &&
                (*features).has_avx512vl != 0 && (*features).has_bmi2 != 0) as c_int;
            (*features).has_avx512vnni = (ecx & 0x800) as c_int;
        }

        if (*features).has_os_save_ymm != 0 {
            let CpuidResult { eax, .. } = __cpuid_count(7, 1);
            (*features).has_avx2vnni = (eax & 0x10) as c_int;
        }
    }
}
