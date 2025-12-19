/* test_crc32_fold_copy.rs -- test for crc32 implementations doing folded copying
 * Copyright (C) 2025 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::crc32_test_strings_p::*;
#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use std::ffi::c_ulong;
use z::arch_functions::*;
use z::crc32::crc32_fold;

const BUFSIZE: usize = 615336;

/* Ensure that crc32 fold copy functions returns the correct crc and copies the data */
unsafe fn crc32_fold_test(minlen: usize, onlyzero: bool, fold_reset: crc32_fold_reset_func, fold_copy: crc32_fold_copy_func, fold_final: crc32_fold_final_func, params: &crc32_test) {
    let mut dstbuf: [u8; BUFSIZE] = [0; BUFSIZE];
    let mut crc_st: aligned16<crc32_fold> = std::mem::zeroed();
    let crc: u32;

    assert!(params.len <= BUFSIZE);

    // Some optimized functions cannot take a crc value as start point
    // and some have minimum length requirements
    if params.buf.is_null() || params.len < minlen || (onlyzero && params.crc != 0) {
        return;
    }

    fold_reset(&mut crc_st.0);
    crc_st.0.value = params.crc as u32;

    fold_copy(&mut crc_st.0, dstbuf.as_mut_ptr(), params.buf, params.len);
    crc = fold_final(&mut crc_st.0);

    assert_eq!(crc as c_ulong, params.expect);
    assert!(std::slice::from_raw_parts(params.buf, params.len) == &dstbuf[..params.len]);
}

macro_rules! TEST_CRC32_FOLD {
    ($name:ident, $minlen:expr, $onlyzero:expr, $resfunc:expr, $copyfunc:expr, $finfunc:expr, $support_flag:expr) => {
        #[test]
        fn $name() {
            unsafe {
                if $support_flag == 0 {
                    return;
                }
                for param in crc32_tests {
                    crc32_fold_test($minlen, $onlyzero, $resfunc, $copyfunc, $finfunc, param);
                }
            }
        }
    };
}

// Generic test
TEST_CRC32_FOLD!(generic, 0, false, crc32_fold_reset_c, crc32_fold_copy_c, crc32_fold_final_c, 1);

// Native test
#[cfg(feature = "disable_runtime_cpu_detection")]
TEST_CRC32_FOLD!(native, 16, true, z::arch_functions::native.crc32_fold_reset, z::arch_functions::native.crc32_fold_copy, z::arch_functions::native.crc32_fold_final, 1);

// Tests of optimized functions
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_crc32")]
TEST_CRC32_FOLD!(armv8, 0, false, crc32_fold_reset_c, crc32_fold_copy_armv8, crc32_fold_final_c, test_cpu_features.arm.has_crc32);
// Is 16 bytes len the minimum for pclmul functions?
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_pclmulqdq_crc")]
TEST_CRC32_FOLD!(pclmulqdq, 16, true, crc32_fold_pclmulqdq_reset, crc32_fold_pclmulqdq_copy, crc32_fold_pclmulqdq_final, test_cpu_features.x86.has_pclmulqdq);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_vpclmulqdq_crc")]
TEST_CRC32_FOLD!(vpclmulqdq, 16, true, crc32_fold_pclmulqdq_reset, crc32_fold_vpclmulqdq_copy, crc32_fold_pclmulqdq_final, (test_cpu_features.x86.has_pclmulqdq != 0 && test_cpu_features.x86.has_avx512_common != 0 && test_cpu_features.x86.has_vpclmulqdq != 0) as i32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_crc")]
TEST_CRC32_FOLD!(loongarch64, 0, false, crc32_fold_reset_c, crc32_fold_copy_loongarch64, crc32_fold_final_c, test_cpu_features.loongarch.has_crc);
