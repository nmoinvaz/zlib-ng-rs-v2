/* benchmark_compare256_rle.rs -- benchmark compare256_rle variants
 * Copyright (C) 2022 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::{Benchmark, Fixture, State, range};
use std::hint::black_box;
use z::compare256_rle::*;
use z::zbuild::*;
use z::zutil_p::*;

const MAX_COMPARE_SIZE: usize = 256;

struct compare256_rle {
    str1: *mut u8,
    str2: *mut u8,
}

impl Fixture for compare256_rle {
    unsafe fn new(state: &State) -> Self {
        let str1 = zng_alloc(MAX_COMPARE_SIZE) as *mut u8;
        assert!(!str1.is_null());
        str1.write_bytes(b'a', MAX_COMPARE_SIZE);

        let str2 = zng_alloc(MAX_COMPARE_SIZE) as *mut u8;
        assert!(!str2.is_null());
        str2.write_bytes(b'a', MAX_COMPARE_SIZE);
        compare256_rle { str1, str2 }
    }

    unsafe fn tear_down(&mut self, state: &State) {
        zng_free(self.str1 as _);
        zng_free(self.str2 as _);
    }
}

impl compare256_rle {
    unsafe fn bench(&mut self, state: &mut State, compare256_rle: compare256_rle_func) {
        let match_len: i32 = state.range() as i32 - 1;
        let mut len: u32 = 0;

        *self.str2.add(match_len as usize) = 0;
        state.iterate(|| len = compare256_rle(self.str1, self.str2));
        *self.str2.add(match_len as usize) = b'a';

        black_box(len);
    }
}

macro_rules! BENCHMARK_COMPARE256_RLE {
    ($list:expr, $name:ident, $fptr:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, compare256_rle, $name, $fptr, $support_flag != 0, range(8, 1, MAX_COMPARE_SIZE as i64))
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    BENCHMARK_COMPARE256_RLE!(list, c, compare256_rle_c, 1);

    if cfg!(target_endian = "little") && OPTIMAL_CMP >= 32 {
        BENCHMARK_COMPARE256_RLE!(list, unaligned_16, compare256_rle_unaligned_16, 1);
        #[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
        BENCHMARK_COMPARE256_RLE!(list, unaligned_32, compare256_rle_unaligned_32, 1);
        #[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
        if OPTIMAL_CMP >= 64 {
            BENCHMARK_COMPARE256_RLE!(list, unaligned_64, compare256_rle_unaligned_64, 1);
        }
    }
}
