/* benchmark_compare256_rle.rs -- benchmark compare256_rle variants
 * Copyright (C) 2022 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::{Benchmark, Fixture, State};
use std::ffi::c_void;
use std::hint::black_box;
use z::compare256_rle::*;

const MAX_COMPARE_SIZE: usize = 256 + 64;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

struct compare256_rle {
    str1: *mut u8,
    str2: *mut u8,
}

impl Fixture for compare256_rle {
    unsafe fn new(state: &State) -> Self {
        let str1 = malloc(MAX_COMPARE_SIZE) as *mut u8;
        let str2 = malloc(MAX_COMPARE_SIZE) as *mut u8;
        if str1.is_null() || str2.is_null() {
            state.skip_with_error("malloc failed");
            return compare256_rle { str1, str2 };
        }

        str1.write_bytes(b'a', MAX_COMPARE_SIZE);
        str2.write_bytes(b'a', MAX_COMPARE_SIZE);
        compare256_rle { str1, str2 }
    }

    unsafe fn tear_down(&mut self, _: &State) {
        free(self.str1 as _);
        free(self.str2 as _);
    }
}

impl compare256_rle {
    // Benchmark compare256_rle, with rolling buffer misalignment for consistent results
    unsafe fn bench(&mut self, state: &mut State, compare256_rle: compare256_rle_func) {
        let mut misalign: usize = 0;
        let match_len: i32 = state.range() as i32 - 1;
        let mut len: u32 = 0;

        state.iterate(|| {
            *self.str2.add(match_len as usize + misalign) = 0;   // Set new match limit

            len = compare256_rle(self.str1.add(misalign), self.str2.add(misalign));

            *self.str2.add(match_len as usize + misalign) = b'a'; // Reset match limit

            if misalign >= 63 {
                misalign = 0;
            } else {
                misalign += 1;
            }

            // Prevent the result from being optimized away
            black_box(len);
        });
    }
}

macro_rules! BENCHMARK_COMPARE256_RLE {
    ($list:expr, $name:ident, $comparefunc:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, compare256_rle, $name, $comparefunc, $support_flag != 0, vec![1, 10, 40, 80, 100, 175, 256])
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    BENCHMARK_COMPARE256_RLE!(list, _8, compare256_rle_8, 1);
    BENCHMARK_COMPARE256_RLE!(list, _16, compare256_rle_16, 1);
    #[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
    BENCHMARK_COMPARE256_RLE!(list, _32, compare256_rle_32, 1);
    #[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_pointer_width = "64")))]
    BENCHMARK_COMPARE256_RLE!(list, _64, compare256_rle_64, 1);
}
