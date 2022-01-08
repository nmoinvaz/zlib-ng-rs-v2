/* x86.rs - x86 feature check
 *
 * Copyright (C) 2013 Intel Corporation. All rights reserved.
 * Author:
 *  Jim Kukunas
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

 /* x86.rs -- check for CPU features
 * Copyright (C) 2013 Intel Corporation Jim Kukunas
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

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
pub static mut x86_cpu_well_suited_avx512: c_int = 0;

pub unsafe fn x86_check_features() {
    let (family, model, extended_model): (c_uint, c_uint, c_uint);
    let intel_cpu: bool;
    let mut cpu_identity: [u8; 13];

    let CpuidResult { eax: maxbasic, ebx, ecx, edx } = __cpuid(0);

    /* NULL terminate the string */
    cpu_identity = [0; 13];
    cpu_identity[..4].copy_from_slice(&ebx.to_ne_bytes());
    cpu_identity[4..8].copy_from_slice(&edx.to_ne_bytes());
    cpu_identity[8..12].copy_from_slice(&ecx.to_ne_bytes());

    intel_cpu = cpu_identity.starts_with(b"GenuineIntel");

    let CpuidResult { eax, ecx, edx, .. } = __cpuid(1);

    x86_cpu_has_sse2 = (edx & 0x4000000) as c_int;
    x86_cpu_has_ssse3 = (ecx & 0x200) as c_int;
    x86_cpu_has_sse41 = (ecx & 0x80000) as c_int;
    x86_cpu_has_sse42 = (ecx & 0x100000) as c_int;
    x86_cpu_has_pclmulqdq = (ecx & 0x2) as c_int;
    x86_cpu_well_suited_avx512 = 0;

    model = (eax & 0xf0) >> 4;
    family = (eax & 0xf00) >> 8;
    extended_model = (eax & 0xf0000) >> 16;

    if maxbasic >= 7 {
        let CpuidResult { ebx, ecx, .. } = __cpuid_count(7, 0);

        // check BMI1 bit
        // Reference: https://software.intel.com/sites/default/files/article/405250/how-to-detect-new-instruction-support-in-the-4th-generation-intel-core-processor-family.pdf
        x86_cpu_has_tzcnt = (ebx & 0x8) as c_int;
        // check AVX2 bit
        x86_cpu_has_avx2 = (ebx & 0x20) as c_int;
        x86_cpu_has_avx512 = (ebx & 0x00010000) as c_int;
        x86_cpu_has_avx512vnni = (ecx & 0x800) as c_int;
        x86_cpu_has_vpclmulqdq = (ecx & 0x400) as c_int;
    } else {
        x86_cpu_has_tzcnt = 0;
        x86_cpu_has_avx2 = 0;
        x86_cpu_has_vpclmulqdq = 0;
    }


    if intel_cpu {
        /* All of the Knights Landing and Knights Ferry _likely_ benefit
         * from the AVX512 adler checksum implementation */
        if family == 0xb {
            x86_cpu_well_suited_avx512 = 1;
        } else if family == 0x6 {
            if model == 0x5 && extended_model == 0x5 {
                /* Experimentally, on skylake-x and cascadelake-x, it has been
                 * unwaiveringly faster to use avx512 and avx512 vnni */
                x86_cpu_well_suited_avx512 = 1;
            } else if model == 0xa && extended_model == 0x6 {
                /* Icelake server */
                x86_cpu_well_suited_avx512 = 1;
            } else if model == 0xf && extended_model == 0x8 {
                /* Saphire rapids */
                x86_cpu_well_suited_avx512 = 1;
            }

            /* Still need to check whether Rocket Lake and/or AlderLake
             * benefit from the AVX512VNNI accelerated adler32 implementations.
             * For now this working list is probably safe */
        }
    }

}
