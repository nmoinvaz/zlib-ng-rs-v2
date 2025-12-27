/* benchmark_uncompress.rs -- benchmark uncompress()
 * Copyright (C) 2024-2025 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::compressible_data_p::gen_compressible_data;
use crate::{Benchmark, Fixture, State};
use std::ffi::{c_int, c_void};
use std::process::abort;
use std::ptr::null_mut;
use z::zbuild::z_uintmax_t;
use z::zlib::*;
use z::zutil_p::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

const MAX_SIZE: usize = 1024 * 1024;
const NUM_TESTS: usize = 6;

struct uncompress_bench {
    inbuff: *mut u8,
    outbuff: *mut u8,
    compressed_buff: [*mut u8; NUM_TESTS],
    compressed_sizes: [z_uintmax_t; NUM_TESTS],
    sizes: [u32; NUM_TESTS],
}

impl Fixture for uncompress_bench {
    unsafe fn new(state: &State) -> Self {
        let mut this = uncompress_bench {
            inbuff: null_mut(),
            outbuff: null_mut(),
            compressed_buff: [null_mut(); NUM_TESTS],
            compressed_sizes: [0; NUM_TESTS],
            sizes: [1, 64, 1024, 16384, 128 * 1024, 1024 * 1024],
        };
        this.outbuff = malloc(MAX_SIZE + 16) as *mut u8;
        if this.outbuff.is_null() {
            state.skip_with_error("malloc failed");
            return this;
        }

        // Initialize input buffer with highly compressible data, interspersed
        // with small amounts of random data and 3-byte matches.
        this.inbuff = gen_compressible_data(MAX_SIZE as c_int);
        if this.inbuff.is_null() {
            free(this.outbuff as _);
            this.outbuff = null_mut();
            state.skip_with_error("gen_compressible_data() failed");
            return this;
        }

        // Compress data into different buffers
        for i in 0..NUM_TESTS {
            this.compressed_buff[i] = zng_alloc(this.sizes[i] as usize + 64) as *mut u8;
            assert!(!this.compressed_buff[i].is_null());

            let mut compressed_size = (this.sizes[i] + 64) as z_uintmax_t;
            let err = compress2(this.compressed_buff[i], &mut compressed_size, this.inbuff, this.sizes[i] as z_uintmax_t, Z_BEST_COMPRESSION);
            if err != Z_OK {
                eprintln!("compress() failed with error {}", err);
                abort();
            }
            this.compressed_sizes[i] = compressed_size;
        }
        this
    }

    unsafe fn tear_down(&mut self, _: &State) {
        free(self.inbuff as _);
        free(self.outbuff as _);

        for i in 0..NUM_TESTS {
            zng_free(self.compressed_buff[i] as _);
        }
    }
}

impl uncompress_bench {
    unsafe fn bench(&mut self, state: &mut State, _: ()) {
        let range = state.range() as u32;

        state.iterate(|| {
            let mut index = 0;
            while self.sizes[index] != range {
                index += 1;
            }

            let mut out_size = MAX_SIZE as z_uintmax_t;
            let err = uncompress(self.outbuff, &mut out_size, self.compressed_buff[index], self.compressed_sizes[index]);
            if err != Z_OK {
                eprintln!("uncompress() failed with error {}", err);
                abort();
            }
        });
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
