/* test_compare256_rle.rs -- compare256_rle unit tests
 * Copyright (C) 2022 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use std::ffi::c_uint;
use std::ptr::{null_mut, write_bytes};
use z::compare256_rle::*;
use z::zbuild::*;
use z::zutil::*;

const MAX_COMPARE_SIZE: usize = 256;

/* Ensure that compare256_rle returns the correct match length */
#[inline]
unsafe fn compare256_rle_match_check(compare256_rle: compare256_rle_func) {
    let mut match_len: i32;
    let str1: [u8; 3] = [b'a', b'a', 0];
    let str2: *mut u8;

    str2 = zcalloc(null_mut(), 1, MAX_COMPARE_SIZE as c_uint) as *mut u8;
    assert!(!str2.is_null());
    write_bytes(str2, b'a', MAX_COMPARE_SIZE);

    for i in 0..=MAX_COMPARE_SIZE {
        if i < MAX_COMPARE_SIZE {
            *str2.add(i) = 0;
        }

        match_len = compare256_rle(str1.as_ptr(), str2) as i32;
        assert_eq!(match_len, i as i32);

        if i < MAX_COMPARE_SIZE {
            *str2.add(i) = b'a';
        }
    }

    zcfree(null_mut(), str2 as *mut _);
}

macro_rules! TEST_COMPARE256_RLE {
    ($name:ident, $func:expr, $support_flag:expr) => {
        #[test]
        fn $name() {
            unsafe {
                if $support_flag == 0 {
                    return;
                }
                compare256_rle_match_check($func);
            }
        }
    };
}

TEST_COMPARE256_RLE!(c, compare256_rle_c, 1);

TEST_COMPARE256_RLE!(unaligned_16, compare256_rle_unaligned_16, (cfg!(target_endian = "little") && OPTIMAL_CMP >= 32) as i32);
#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
TEST_COMPARE256_RLE!(unaligned_32, compare256_rle_unaligned_32, (cfg!(target_endian = "little") && OPTIMAL_CMP >= 32) as i32);
#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
TEST_COMPARE256_RLE!(unaligned_64, compare256_rle_unaligned_64, (cfg!(target_endian = "little") && OPTIMAL_CMP >= 64) as i32);
