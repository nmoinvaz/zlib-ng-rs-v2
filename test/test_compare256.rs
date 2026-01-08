/* test_compare256.rs -- compare256 unit tests
 * Copyright (C) 2022 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use std::ffi::c_uint;
use std::ptr::{null_mut, write_bytes};
use z::arch_functions::*;
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use z::compare256_p::*;
#[allow(unused_imports)]
use z::zbuild::*;
use z::zutil::*;

const MAX_COMPARE_SIZE: usize = 256;

/* Ensure that compare256 returns the correct match length */
#[inline]
unsafe fn compare256_match_check(compare256: compare256_func) {
    let mut match_len: i32;
    let str1: *mut u8;
    let str2: *mut u8;

    str1 = zcalloc(null_mut(), 1, MAX_COMPARE_SIZE as c_uint) as *mut u8;
    assert!(!str1.is_null());
    write_bytes(str1, b'a', MAX_COMPARE_SIZE);

    str2 = zcalloc(null_mut(), 1, MAX_COMPARE_SIZE as c_uint) as *mut u8;
    assert!(!str2.is_null());
    write_bytes(str2, b'a', MAX_COMPARE_SIZE);

    for i in 0..=MAX_COMPARE_SIZE {
        if i < MAX_COMPARE_SIZE {
            *str2.add(i) = 0;
        }

        match_len = compare256(str1, str2) as i32;
        assert_eq!(match_len, i as i32);

        if i < MAX_COMPARE_SIZE {
            *str2.add(i) = b'a';
        }
    }

    zcfree(null_mut(), str1 as *mut _);
    zcfree(null_mut(), str2 as *mut _);
}

macro_rules! TEST_COMPARE256 {
    ($name:ident, $func:expr, $support_flag:expr) => {
        #[test]
        fn $name() {
            unsafe {
                if $support_flag == 0 {
                    return;
                }
                compare256_match_check($func);
            }
        }
    };
}

#[cfg(feature = "disable_runtime_cpu_detection")]
TEST_COMPARE256!(native, z::arch_functions::native.compare256, 1);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
TEST_COMPARE256!(_8, compare256_8, 1);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
TEST_COMPARE256!(_16, compare256_16, 1);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
TEST_COMPARE256!(_32, compare256_32, 1);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_pointer_width = "64")))]
TEST_COMPARE256!(_64, compare256_64, 1);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
TEST_COMPARE256!(sse2, compare256_sse2, test_cpu_features.x86.has_sse2);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
TEST_COMPARE256!(avx2, compare256_avx2, test_cpu_features.x86.has_avx2);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "x86_avx512", any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_pointer_width = "64"))))]
TEST_COMPARE256!(avx512, compare256_avx512, test_cpu_features.x86.has_avx512_common);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
TEST_COMPARE256!(neon, compare256_neon, test_cpu_features.arm.has_neon);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "power9")]
TEST_COMPARE256!(power9, compare256_power9, test_cpu_features.power.has_arch_3_00);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "riscv_rvv")]
TEST_COMPARE256!(rvv, compare256_rvv, test_cpu_features.riscv.has_rvv);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "loongarch_lsx", feature = "have_builtin_ctz"))]
TEST_COMPARE256!(lsx, compare256_lsx, test_cpu_features.loongarch.has_lsx);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "loongarch_lasx", feature = "have_builtin_ctz"))]
TEST_COMPARE256!(lasx, compare256_lasx, test_cpu_features.loongarch.has_lasx);
