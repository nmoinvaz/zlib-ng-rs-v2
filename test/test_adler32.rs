/* test_adler32.rs -- unit test for adler32 in the zlib compression library
 * Copyright (C) 2020 IBM Corporation
 * Author: Rogerio Alves <rcardoso@linux.ibm.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_test_strings_p::*;
#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use z::arch_functions::*;

pub struct adler32_test {
    pub adler: u32,
    pub buf: *const u8,
    pub len: u32,
    pub expect: u32,
}

unsafe fn hash(param: &adler32_test, adler32: adler32_func) {
    let adler: u32 = adler32(param.adler, param.buf, param.len as usize);
    assert_eq!(adler, param.expect);
}

macro_rules! TEST_ADLER32 {
    ($name:ident, $func:expr, $support_flag:expr) => {
        #[test]
        fn $name() {
            unsafe {
                if $support_flag == 0 {
                    return;
                }
                for param in tests {
                    hash(param, $func);
                }
            }
        }
    };
}

TEST_ADLER32!(c, adler32_c, 1);

#[cfg(feature = "disable_runtime_cpu_detection")]
TEST_ADLER32!(native, z::arch_functions::native.adler32, 1);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_neon")]
TEST_ADLER32!(neon, adler32_neon, test_cpu_features.arm.has_neon);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "power8_vsx", not(feature = "arm_neon")))]
TEST_ADLER32!(power8, adler32_power8, test_cpu_features.power.has_arch_2_07);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "ppc_vmx", not(any(feature = "arm_neon", feature = "power8_vsx"))))]
TEST_ADLER32!(vmx, adler32_vmx, test_cpu_features.power.has_altivec);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "riscv_rvv", not(any(feature = "arm_neon", feature = "power8_vsx", feature = "ppc_vmx"))))]
TEST_ADLER32!(rvv, adler32_rvv, test_cpu_features.riscv.has_rvv);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_ssse3")]
TEST_ADLER32!(ssse3, adler32_ssse3, test_cpu_features.x86.has_ssse3);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_avx2")]
TEST_ADLER32!(avx2, adler32_avx2, test_cpu_features.x86.has_avx2);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_avx512")]
TEST_ADLER32!(avx512, adler32_avx512, test_cpu_features.x86.has_avx512_common);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_avx512vnni")]
TEST_ADLER32!(avx512_vnni, adler32_avx512_vnni, test_cpu_features.x86.has_avx512vnni);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_lsx")]
TEST_ADLER32!(lsx, adler32_lsx, test_cpu_features.loongarch.has_lsx);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_lasx")]
TEST_ADLER32!(lasx, adler32_lasx, test_cpu_features.loongarch.has_lasx);
