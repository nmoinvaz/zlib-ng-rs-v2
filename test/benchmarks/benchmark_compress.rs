/* benchmark_compress.rs -- benchmark compress()
 * Copyright (C) 2024-2025 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::compressible_data_p::gen_compressible_data;
use crate::{Benchmark, Fixture, State};
use std::ffi::c_void;
use std::hint::black_box;
use std::process::abort;
use std::ptr::null_mut;
use z::zbuild::z_uintmax_t;
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

const MAX_SIZE: usize = 64 * 1024;

struct compress_bench {
    inbuff: *mut u8,
    outbuff: *mut u8,
}

impl Fixture for compress_bench {
    unsafe fn new(state: &State) -> Self {
        let mut this = compress_bench { inbuff: null_mut(), outbuff: null_mut() };
        this.outbuff = malloc(MAX_SIZE + 16) as *mut u8;
        if this.outbuff.is_null() {
            state.skip_with_error("malloc failed");
            return this;
        }

        // Initialize input buffer with highly compressible data, interspersed
        // with small amounts of random data and 3-byte matches.
        this.inbuff = gen_compressible_data(MAX_SIZE);
        if this.inbuff.is_null() {
            free(this.outbuff as _);
            this.outbuff = null_mut();
            state.skip_with_error("gen_compressible_data() failed");
            return this;
        }
        this
    }

    unsafe fn tear_down(&mut self, _: &State) {
        free(self.inbuff as _);
        free(self.outbuff as _);
    }
}

impl compress_bench {
    unsafe fn bench(&mut self, state: &mut State, _: ()) {
        let mut err = 0;
        let len = state.range() as z_uintmax_t;

        state.iterate(|| {
            let mut compressed_size = (MAX_SIZE + 16) as z_uintmax_t;
            err = compress(self.outbuff, &mut compressed_size, self.inbuff, len);
            if err != Z_OK {
                eprintln!("compress() failed with error {}", err);
                abort();
            }

            // Prevent the result from being optimized away
            black_box(err);
        });
    }
}

macro_rules! BENCHMARK_COMPRESS {
    ($list:expr, $name:ident) => {
        BENCHMARK_F!($list, compress_bench, $name, (), true, vec![1, 16, 48, 256, 1 << 10, 4 << 10, 16 << 10, 64 << 10])
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    BENCHMARK_COMPRESS!(list, compress_bench);
}
