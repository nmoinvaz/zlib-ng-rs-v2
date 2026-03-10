/* test_crc32_copy.rs -- test for crc32 implementations while copying
 * Copyright (C) 2025 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::hash_test_strings_p::*;
#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use z::arch_functions::*;

/* Ensure that crc32 copy functions returns the correct crc and copies the data */
unsafe fn crc32_copy_test(copyfunc: crc32_copy_func, params: &hash_test) {
    let mut dstbuf: [u8; HASH_TEST_MAX_LENGTH] = [0; HASH_TEST_MAX_LENGTH];

    assert!(params.len as usize <= HASH_TEST_MAX_LENGTH);

    let crc: u32 = copyfunc(params.initial_crc, dstbuf.as_mut_ptr(), params.buf, params.len as usize);

    assert_eq!(crc, params.expect_crc);
    assert!(std::slice::from_raw_parts(params.buf, params.len as usize) == &dstbuf[..params.len as usize]);
}

macro_rules! TEST_CRC32_COPY {
    ($name:ident, $copyfunc:expr, $support_flag:expr) => {
        #[test]
        fn $name() {
            unsafe {
                if $support_flag == 0 {
                    return;
                }
                for param in hash_tests {
                    crc32_copy_test($copyfunc, param);
                }
            }
        }
    };
}

// Base test
TEST_CRC32_COPY!(braid, crc32_copy_braid, CRC32_BRAID_FALLBACK as i32);
#[cfg(not(feature = "without_chorba"))]
TEST_CRC32_COPY!(chorba, crc32_copy_chorba, CRC32_CHORBA_FALLBACK as i32);

// Native test
#[cfg(feature = "disable_runtime_cpu_detection")]
TEST_CRC32_COPY!(native, z::arch_functions::native.crc32_copy, 1);

// Optimized functions
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "x86_sse2", not(feature = "without_chorba")))]
TEST_CRC32_COPY!(chorba_sse2, crc32_copy_chorba_sse2, (CRC32_CHORBA_FALLBACK && test_cpu_features.x86.has_sse2 != 0) as i32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "x86_sse41", not(feature = "without_chorba")))]
TEST_CRC32_COPY!(chorba_sse41, crc32_copy_chorba_sse41, (CRC32_CHORBA_FALLBACK && test_cpu_features.x86.has_sse41 != 0) as i32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_crc32")]
TEST_CRC32_COPY!(armv8, crc32_copy_armv8, test_cpu_features.arm.has_crc32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_pmull_eor3")]
TEST_CRC32_COPY!(armv8_pmull_eor3, crc32_copy_armv8_pmull_eor3, (test_cpu_features.arm.has_crc32 != 0 && test_cpu_features.arm.has_pmull != 0 && test_cpu_features.arm.has_eor3 != 0) as i32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_crc")]
TEST_CRC32_COPY!(loongarch, crc32_copy_loongarch64, test_cpu_features.loongarch.has_crc);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "riscv_crc32_zbc")]
TEST_CRC32_COPY!(riscv, crc32_copy_riscv64_zbc, test_cpu_features.riscv.has_zbc);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "power8_vsx_crc32")]
TEST_CRC32_COPY!(power8, crc32_copy_power8, test_cpu_features.power.has_arch_2_07);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "s390_vx")]
TEST_CRC32_COPY!(vx, crc32_copy_s390_vx, test_cpu_features.s390.has_vx);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_pclmulqdq_crc")]
TEST_CRC32_COPY!(pclmulqdq, crc32_copy_pclmulqdq, test_cpu_features.x86.has_pclmulqdq);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_vpclmulqdq_avx2")]
TEST_CRC32_COPY!(vpclmulqdq_avx2, crc32_copy_vpclmulqdq_avx2, (test_cpu_features.x86.has_pclmulqdq != 0 && test_cpu_features.x86.has_avx2 != 0 && test_cpu_features.x86.has_vpclmulqdq != 0) as i32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_vpclmulqdq_avx512")]
TEST_CRC32_COPY!(vpclmulqdq_avx512, crc32_copy_vpclmulqdq_avx512, (test_cpu_features.x86.has_pclmulqdq != 0 && test_cpu_features.x86.has_avx512_common != 0 && test_cpu_features.x86.has_vpclmulqdq != 0) as i32);
