/* benchmark_deflate.rs -- benchmark deflate() with various levels and raw mode
 * Copyright (C) 2026 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::test_data_p::*;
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
    /* Real setup runs from dispatch() so each variant can pass its data type. */
    unsafe fn new(_: &State) -> Self {
        deflate_bench {
            inbuff: null_mut(),
            outbuff: null_mut(),
            outbuff_size: 0,
        }
    }

    unsafe fn tear_down(&mut self, _: &State) {
        free(self.inbuff as _);
        free(self.outbuff as _);
    }
}

impl deflate_bench {
    unsafe fn do_set_up(&mut self, state: &State, data_type: test_data_type) {
        self.outbuff_size = deflateBound(null_mut(), MAX_SIZE as _) as z_uintmax_t;
        self.outbuff = malloc(self.outbuff_size as usize) as *mut u8;
        if self.outbuff.is_null() {
            state.skip_with_error("malloc failed");
            return;
        }

        self.inbuff = gen_test_data(data_type, MAX_SIZE);
        if self.inbuff.is_null() {
            free(self.outbuff as _);
            self.outbuff = null_mut();
            state.skip_with_error("gen_test_data() failed");
            return;
        }
    }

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

    unsafe fn dispatch(&mut self, state: &mut State, data_type: test_data_type, window_bits: c_int, strategy: c_int) {
        self.do_set_up(state, data_type);
        if state.skipped() {
            return;
        }
        self.bench(state, window_bits, strategy);
    }
}

fn DEFLATE_ARGS() -> Vec<Vec<i64>> {
    vec![
        vec![1024, 1], vec![1024, 3], vec![1024, 6], vec![1024, 9],
        vec![16384, 1], vec![16384, 3], vec![16384, 6], vec![16384, 9],
        vec![131072, 1], vec![131072, 3], vec![131072, 6], vec![131072, 9],
        vec![1048576, 1], vec![1048576, 3], vec![1048576, 6], vec![1048576, 9],
    ]
}

/* Strategy benchmarks use fewer size/level combos to keep test count reasonable */
fn DEFLATE_STRATEGY_ARGS() -> Vec<Vec<i64>> {
    vec![
        vec![1024, 1], vec![1024, 6], vec![1024, 9],
        vec![1048576, 1], vec![1048576, 6], vec![1048576, 9],
    ]
}

macro_rules! DEFLATE_VARIANT {
    ($list:expr, $variant:ident, $data:ident, $wbits:expr, $strategy:expr, $dt:expr, $args:expr) => {
        $list.push(Benchmark {
            name: concat!("deflate_bench/", stringify!($variant), "/", stringify!($data)).to_string(),
            args: $args.into(),
            func: Box::new(|state| unsafe {
                let mut fixture = deflate_bench::new(state);
                fixture.dispatch(state, $dt, $wbits, $strategy);
                fixture.tear_down(state);
            }),
        });
    };
}

macro_rules! DEFLATE_ALL_DATA {
    ($list:expr, $variant:ident, $wbits:expr, $strategy:expr, $args:expr) => {
        DEFLATE_VARIANT!($list, $variant, text, $wbits, $strategy, TEST_DATA_TEXT, $args);
        DEFLATE_VARIANT!($list, $variant, short_match, $wbits, $strategy, TEST_DATA_SHORT_MATCH, $args);
        DEFLATE_VARIANT!($list, $variant, dna, $wbits, $strategy, TEST_DATA_DNA, $args);
        DEFLATE_VARIANT!($list, $variant, random, $wbits, $strategy, TEST_DATA_RANDOM, $args);
        DEFLATE_VARIANT!($list, $variant, literals, $wbits, $strategy, TEST_DATA_LITERALS, $args);
        DEFLATE_VARIANT!($list, $variant, mixed, $wbits, $strategy, TEST_DATA_MIXED, $args);
        DEFLATE_VARIANT!($list, $variant, realistic_rgb, $wbits, $strategy, TEST_DATA_REALISTIC_RGB, $args);
        DEFLATE_VARIANT!($list, $variant, striped_rgb, $wbits, $strategy, TEST_DATA_STRIPED_RGB, $args);
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    /* Parameterized deflate with zlib wrapping (includes adler32 checksum) */
    DEFLATE_ALL_DATA!(list, level, MAX_WBITS, Z_DEFAULT_STRATEGY, DEFLATE_ARGS());
    /* Parameterized raw deflate without checksum */
    DEFLATE_ALL_DATA!(list, nocrc, -MAX_WBITS, Z_DEFAULT_STRATEGY, DEFLATE_ARGS());
    /* Parameterized deflate with filtered strategy */
    DEFLATE_ALL_DATA!(list, filtered, MAX_WBITS, Z_FILTERED, DEFLATE_STRATEGY_ARGS());
    /* Parameterized deflate with Huffman-only strategy */
    DEFLATE_ALL_DATA!(list, huffman, MAX_WBITS, Z_HUFFMAN_ONLY, DEFLATE_STRATEGY_ARGS());
    /* Parameterized deflate with RLE strategy */
    DEFLATE_ALL_DATA!(list, rle, MAX_WBITS, Z_RLE, DEFLATE_STRATEGY_ARGS());
    /* Parameterized deflate with fixed Huffman codes */
    DEFLATE_ALL_DATA!(list, fixed, MAX_WBITS, Z_FIXED, DEFLATE_STRATEGY_ARGS());
}
