/* benchmark_deflate.rs -- benchmark deflate() with various levels and raw mode
 * Copyright (C) 2026 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::compressible_data_p::gen_compressible_data;
use crate::{Benchmark, Fixture, State};
use std::ffi::{c_int, c_void};
use std::mem::zeroed;
use std::ptr::null_mut;
use z::zbuild::z_uintmax_t;
use z::zconf::{MAX_MEM_LEVEL, MAX_WBITS};
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

const MAX_SIZE: usize = 1024 * 1024;

/* Parameterized deflate benchmark: Args(size, level) */
struct deflate_bench {
    inbuff: *mut u8,
    outbuff: *mut u8,
    outbuff_size: z_uintmax_t,
}

impl Fixture for deflate_bench {
    unsafe fn new(state: &State) -> Self {
        let mut this = deflate_bench {
            inbuff: null_mut(),
            outbuff: null_mut(),
            outbuff_size: 0,
        };
        this.outbuff_size = deflateBound(null_mut(), MAX_SIZE as _) as z_uintmax_t;
        this.outbuff = malloc(this.outbuff_size as usize) as *mut u8;
        if this.outbuff.is_null() {
            state.skip_with_error("malloc failed");
            return this;
        }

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

impl deflate_bench {
    unsafe fn bench(&mut self, state: &mut State, window_bits: c_int, strategy: c_int) {
        let mut err: c_int;
        let size: usize = state.arg(0) as usize;
        let level: c_int = state.arg(1) as c_int;

        let mut strm: z_stream = zeroed();

        err = deflateInit2(&mut strm, level, Z_DEFLATED, window_bits, MAX_MEM_LEVEL, strategy);
        if err != Z_OK {
            state.skip_with_error("deflateInit2 did not return Z_OK");
            return;
        }

        let mut error: Option<&'static str> = None;
        state.iterate(|| {
            if error.is_some() {
                return;
            }

            err = deflateReset(&mut strm);
            if err != Z_OK {
                error = Some("deflateReset did not return Z_OK");
                deflateEnd(&mut strm);
                return;
            }

            strm.avail_in = size as u32;
            strm.next_in = self.inbuff;
            strm.next_out = self.outbuff;
            strm.avail_out = self.outbuff_size as u32;

            err = deflate(&mut strm, Z_FINISH);
            if err != Z_STREAM_END {
                error = Some("deflate did not return Z_STREAM_END");
                deflateEnd(&mut strm);
            }
        });
        if let Some(msg) = error {
            state.skip_with_error(msg);
            return;
        }

        err = deflateEnd(&mut strm);
        if err != Z_OK {
            state.skip_with_error("deflateEnd did not return Z_OK");
            return;
        }

        state.counters.insert("compressed", strm.total_out as f64);
        state.counters.insert("ratio", size as f64 / strm.total_out as f64);
    }
}

macro_rules! BENCHMARK_DEFLATE {
    ($list:expr, $name:ident, $window_bits:expr) => {
        BENCHMARK_F!($list, deflate_bench, $name, "", ($window_bits, Z_DEFAULT_STRATEGY), true, vec![
            vec![1024, 1], vec![1024, 3], vec![1024, 6], vec![1024, 9],
            vec![16384, 1], vec![16384, 3], vec![16384, 6], vec![16384, 9],
            vec![131072, 1], vec![131072, 3], vec![131072, 6], vec![131072, 9],
            vec![1048576, 1], vec![1048576, 3], vec![1048576, 6], vec![1048576, 9],
        ])
    };
}

/* Strategy benchmarks use fewer size/level combos to keep test count reasonable */
macro_rules! BENCHMARK_DEFLATE_STRATEGY {
    ($list:expr, $name:ident, $strategy:expr) => {
        BENCHMARK_F!($list, deflate_bench, $name, "", (MAX_WBITS, $strategy), true, vec![
            vec![1024, 1], vec![1024, 6], vec![1024, 9],
            vec![1048576, 1], vec![1048576, 6], vec![1048576, 9],
        ])
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    /* Parameterized deflate with zlib wrapping (includes adler32 checksum) */
    BENCHMARK_DEFLATE!(list, deflate_level, MAX_WBITS);

    /* Parameterized raw deflate without checksum */
    BENCHMARK_DEFLATE!(list, deflate_nocrc, -MAX_WBITS);

    /* Parameterized deflate with filtered strategy */
    BENCHMARK_DEFLATE_STRATEGY!(list, deflate_filtered, Z_FILTERED);

    /* Parameterized deflate with Huffman-only strategy */
    BENCHMARK_DEFLATE_STRATEGY!(list, deflate_huffman, Z_HUFFMAN_ONLY);

    /* Parameterized deflate with RLE strategy */
    BENCHMARK_DEFLATE_STRATEGY!(list, deflate_rle, Z_RLE);

    /* Parameterized deflate with fixed Huffman codes */
    BENCHMARK_DEFLATE_STRATEGY!(list, deflate_fixed, Z_FIXED);
}
