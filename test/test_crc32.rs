/* test_crc32.rs -- crc32 unit test
 * Copyright (C) 2019-2021 IBM Corporation
 * Authors: Rogerio Alves    <rogealve@br.ibm.com>
 *          Matheus Castanho <msc@linux.ibm.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::hash_test_strings_p::*;
#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use std::ffi::c_void;
use z::arch_functions::*;
use z::zutil_p::*;

unsafe fn hash(param: &hash_test, crc32: crc32_func) {
    let crc: u32 = crc32(param.initial_crc, param.buf, param.len as usize);
    assert_eq!(crc, param.expect_crc);
}

/* Specifically to test where we had dodgy alignment in the ARMv8 CRC32
 * function. All others are either byte level access or use intrinsics
 * that work with unaligned access */
unsafe fn hash_align(param: i32, crc32: crc32_func) {
    let buf: *mut u8 = zng_alloc(size_of::<u8>() * (128 + param as usize)) as *mut u8;
    buf.add(param as usize).write_bytes(0, 128);
    let _ = crc32(0, buf.add(param as usize), 128);
    zng_free(buf as *mut c_void);
}

/* Test large 1MB buffer with known CRC32 */
const buffer_size: usize = 1024 * 1024;

unsafe fn hash_large_buf(crc32: crc32_func) {
    let buffer = zng_alloc(buffer_size) as *mut u8;
    buffer.write_bytes(0x55, buffer_size);
    assert_eq!(crc32(0, buffer, buffer_size), 0x0026D5FB);
    zng_free(buffer as _);
}

macro_rules! TEST_CRC32 {
    ($name:ident, $func:expr, $support_flag:expr) => {
        #[test]
        fn $name() {
            unsafe {
                if $support_flag == 0 {
                    return;
                }
                for param in hash_tests {
                    hash(param, $func);
                }
            }
        }

        mod $name {
            use super::*;

            #[test]
            fn crc32_large_buf() {
                unsafe {
                    if $support_flag == 0 {
                        return;
                    }
                    hash_large_buf($func);
                }
            }
        }
    };
}

TEST_CRC32!(braid, crc32_braid, CRC32_BRAID_FALLBACK as i32);
#[cfg(not(feature = "without_chorba"))]
TEST_CRC32!(chorba_c, crc32_chorba, CRC32_CHORBA_FALLBACK as i32);

#[cfg(feature = "disable_runtime_cpu_detection")]
TEST_CRC32!(native, z::arch_functions::native.crc32, 1);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(any(feature = "arm_crc32", feature = "loongarch_crc"))]
const align_offsets: &[i32] = &[1, 2, 3, 4, 5, 6, 7];

macro_rules! TEST_CRC32_ALIGN {
    ($name:ident, $func:expr, $support_flag:expr) => {
        #[test]
        fn $name() {
            unsafe {
                if $support_flag == 0 {
                    return;
                }
                for param in align_offsets {
                    hash_align(*param, $func);
                }
            }
        }
    };
}

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_crc32")]
TEST_CRC32!(armv8, crc32_armv8, test_cpu_features.arm.has_crc32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_crc32")]
TEST_CRC32_ALIGN!(armv8_align, crc32_armv8, test_cpu_features.arm.has_crc32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_pmull_eor3")]
TEST_CRC32!(armv8_pmull_eor3, crc32_armv8_pmull_eor3, (test_cpu_features.arm.has_crc32 != 0 && test_cpu_features.arm.has_pmull != 0 && test_cpu_features.arm.has_eor3 != 0) as i32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_pmull_eor3")]
TEST_CRC32_ALIGN!(armv8_pmull_eor3_align, crc32_armv8_pmull_eor3, (test_cpu_features.arm.has_crc32 != 0 && test_cpu_features.arm.has_pmull != 0 && test_cpu_features.arm.has_eor3 != 0) as i32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "riscv_crc32_zbc")]
TEST_CRC32!(riscv, crc32_riscv64_zbc, test_cpu_features.riscv.has_zbc);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "power8_vsx_crc32")]
TEST_CRC32!(power8, crc32_power8, test_cpu_features.power.has_arch_2_07);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "s390_vx")]
TEST_CRC32!(vx, crc32_s390_vx, test_cpu_features.s390.has_vx);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_pclmulqdq_crc")]
TEST_CRC32!(pclmulqdq, crc32_pclmulqdq, test_cpu_features.x86.has_pclmulqdq);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_vpclmulqdq_avx2")]
TEST_CRC32!(vpclmulqdq_avx2, crc32_vpclmulqdq_avx2, (test_cpu_features.x86.has_pclmulqdq != 0 && test_cpu_features.x86.has_avx2 != 0 && test_cpu_features.x86.has_vpclmulqdq != 0) as i32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_vpclmulqdq_avx512")]
TEST_CRC32!(vpclmulqdq_avx512, crc32_vpclmulqdq_avx512, (test_cpu_features.x86.has_pclmulqdq != 0 && test_cpu_features.x86.has_avx512_common != 0 && test_cpu_features.x86.has_vpclmulqdq != 0) as i32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "x86_sse2", not(feature = "without_chorba")))]
TEST_CRC32!(chorba_sse2, crc32_chorba_sse2, (CRC32_CHORBA_FALLBACK && test_cpu_features.x86.has_sse2 != 0) as i32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "x86_sse41", not(feature = "without_chorba")))]
TEST_CRC32!(chorba_sse41, crc32_chorba_sse41, (CRC32_CHORBA_FALLBACK && test_cpu_features.x86.has_sse41 != 0) as i32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_crc")]
TEST_CRC32!(loongarch64, crc32_loongarch64, test_cpu_features.loongarch.has_crc);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_crc")]
TEST_CRC32_ALIGN!(loongarch64_align, crc32_loongarch64, test_cpu_features.loongarch.has_crc);
