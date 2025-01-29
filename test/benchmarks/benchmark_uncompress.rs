/* benchmark_uncompress.rs -- benchmark uncompress()
 * Copyright (C) 2024 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::{Benchmark, Fixture, State};
use std::hint::black_box;
use std::process::abort;
use std::ptr::{copy_nonoverlapping, null_mut};
use z::zbuild::z_uintmax_t;
use z::zlib::*;
use z::zutil_p::*;

const MAX_SIZE: usize = 1024 * 1024;
const NUM_TESTS: usize = 6;

struct uncompress_bench {
    maxlen: usize,
    inbuff: *mut u8,
    outbuff: *mut u8,
    compressed_buff: [*mut u8; NUM_TESTS],
    compressed_sizes: [z_uintmax_t; NUM_TESTS],
    sizes: [i64; NUM_TESTS],
}

impl Fixture for uncompress_bench {
    unsafe fn new(state: &State) -> Self {
        let sizes: [i64; NUM_TESTS] = [1, 64, 1024, 16384, 128 * 1024, 1024 * 1024];
        let mut compressed_buff: [*mut u8; NUM_TESTS] = [null_mut(); NUM_TESTS];
        let mut compressed_sizes: [z_uintmax_t; NUM_TESTS] = [0; NUM_TESTS];
        let teststr: [u8; 42] = *b"Hello hello World broken Test tast mello.\0";
        let maxlen = MAX_SIZE;

        let inbuff = zng_alloc(MAX_SIZE + 1) as *mut u8;
        assert!(!inbuff.is_null());

        let outbuff = zng_alloc(MAX_SIZE + 1) as *mut u8;
        assert!(!outbuff.is_null());

        // Initialize input buffer
        let mut pos = 0;
        for _ in (0..MAX_SIZE - 42).step_by(42) {
            copy_nonoverlapping(teststr.as_ptr(), inbuff.add(pos), teststr.len());
            pos += teststr.len() - 1;
        }

        // Compress data into different buffers
        for i in 0..NUM_TESTS {
            compressed_buff[i] = zng_alloc(MAX_SIZE + 1) as *mut u8;
            assert!(!compressed_buff[i].is_null());

            let mut compressed_size = maxlen as z_uintmax_t;
            let err = compress(compressed_buff[i], &mut compressed_size, inbuff, sizes[i] as z_uintmax_t);
            if err != Z_OK {
                eprintln!("Compression failed with error {}", err);
                abort();
            }
            compressed_sizes[i] = compressed_size;
        }
        uncompress_bench { maxlen, inbuff, outbuff, compressed_buff, compressed_sizes, sizes }
    }

    unsafe fn tear_down(&mut self, state: &State) {
        zng_free(self.inbuff as _);
        zng_free(self.outbuff as _);

        for i in 0..NUM_TESTS {
            zng_free(self.compressed_buff[i] as _);
        }
    }
}

impl uncompress_bench {
    unsafe fn bench(&mut self, state: &mut State, _: ()) {
        let mut err = 0;
        let range = state.range();

        state.iterate(|| {
            let mut index = 0;
            while self.sizes[index] != range {
                index += 1;
            }

            let mut out_size = self.maxlen as z_uintmax_t;
            err = uncompress(self.outbuff, &mut out_size, self.compressed_buff[index], self.compressed_sizes[index]);
        });

        black_box(err);
    }
}

macro_rules! BENCHMARK_UNCOMPRESS {
    ($list:expr, $name:ident) => {
        BENCHMARK_F!($list, uncompress_bench, $name, (), true, vec![1, 64, 1024, 16 << 10, 128 << 10, 1024 << 10])
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    BENCHMARK_UNCOMPRESS!(list, uncompress_bench);
}
