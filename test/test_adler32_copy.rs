/* test_adler32_copy.rs -- test for adler32 implementations while copying
 * Copyright (C) 2025 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::hash_test_strings_p::*;
#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use z::arch_functions::*;

/* Ensure that adler32 copy functions returns the correct adler and copies the data */
unsafe fn adler32_copy_test(copyfunc: adler32_copy_func, params: &hash_test) {
    let mut dstbuf: [u8; HASH_TEST_MAX_LENGTH] = [0; HASH_TEST_MAX_LENGTH];

    assert!(params.len as usize <= HASH_TEST_MAX_LENGTH);

    let adler: u32 = copyfunc(params.initial_adler, dstbuf.as_mut_ptr(), params.buf, params.len as usize);

    assert_eq!(adler, params.expect_adler);
    assert!(std::slice::from_raw_parts(params.buf, params.len as usize) == &dstbuf[..params.len as usize]);
}

macro_rules! TEST_ADLER32_COPY {
    ($name:ident, $copyfunc:expr, $support_flag:expr) => {
        #[test]
        fn $name() {
            unsafe {
                if $support_flag == 0 {
                    return;
                }
                for param in hash_tests {
                    adler32_copy_test($copyfunc, param);
                }
            }
        }
    };
}

// Base test
TEST_ADLER32_COPY!(c, adler32_copy_c, ADLER32_FALLBACK as i32);

// Native test
#[cfg(feature = "disable_runtime_cpu_detection")]
TEST_ADLER32_COPY!(native, z::arch_functions::native.adler32_copy, 1);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_neon")]
TEST_ADLER32_COPY!(neon, adler32_copy_neon, test_cpu_features.arm.has_neon);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_neon_dotprod")]
TEST_ADLER32_COPY!(neon_dotprod, adler32_copy_neon_dotprod, (test_cpu_features.arm.has_neon != 0 && test_cpu_features.arm.has_dotprod != 0) as i32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "power8_vsx")]
TEST_ADLER32_COPY!(power8, adler32_copy_power8, test_cpu_features.power.has_arch_2_07);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "ppc_vmx", not(feature = "power8_vsx")))]
TEST_ADLER32_COPY!(vmx, adler32_copy_vmx, test_cpu_features.power.has_altivec);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "riscv_rvv", not(any(feature = "power8_vsx", feature = "ppc_vmx"))))]
TEST_ADLER32_COPY!(rvv, adler32_copy_rvv, test_cpu_features.riscv.has_rvv);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_ssse3")]
TEST_ADLER32_COPY!(ssse3, adler32_copy_ssse3, test_cpu_features.x86.has_ssse3);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_sse42")]
TEST_ADLER32_COPY!(sse42, adler32_copy_sse42, test_cpu_features.x86.has_sse42);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_avx2")]
TEST_ADLER32_COPY!(avx2, adler32_copy_avx2, test_cpu_features.x86.has_avx2);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_avx512")]
TEST_ADLER32_COPY!(avx512, adler32_copy_avx512, test_cpu_features.x86.has_avx512_common);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_avx512vnni")]
TEST_ADLER32_COPY!(avx512_vnni, adler32_copy_avx512_vnni, test_cpu_features.x86.has_avx512vnni);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_lsx")]
TEST_ADLER32_COPY!(lsx, adler32_copy_lsx, test_cpu_features.loongarch.has_lsx);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_lasx")]
TEST_ADLER32_COPY!(lasx, adler32_copy_lasx, test_cpu_features.loongarch.has_lasx);
