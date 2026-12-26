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
        /* deflateBound does not cover the empty stored blocks that sync flushing emits,
         * so reserve room for one marker per smallest chunk. */
        self.outbuff_size = deflateBound(null_mut(), MAX_SIZE as _) as z_uintmax_t + ((MAX_SIZE / 1024 + 1) * 16) as z_uintmax_t;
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

    unsafe fn bench(&mut self, state: &mut State, window_bits: c_int, strategy: c_int, sync: bool) {
        let mut err: c_int;
        let (size, chunk): (usize, usize);
        let level: c_int = state.arg(1) as c_int;

        /* Sync variants compress MAX_SIZE in Args(chunk)-sized pieces with Z_SYNC_FLUSH
         * between them. Whole-buffer variants are the degenerate case of one chunk. */
        if sync {
            size = MAX_SIZE;
            chunk = state.arg(0) as usize;
        } else {
            size = state.arg(0) as usize;
            chunk = size;
        }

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

            strm.next_out = self.outbuff;
            strm.avail_out = self.outbuff_size as u32;

            let mut offset: usize = 0;
            while offset < size {
                let len: usize = if size - offset < chunk { size - offset } else { chunk };
                strm.next_in = self.inbuff.add(offset);
                strm.avail_in = len as u32;
                offset += len;

                err = deflate(&mut strm, if offset < size { Z_SYNC_FLUSH } else { Z_FINISH });
                if err != Z_OK && err != Z_STREAM_END {
                    error = Some("deflate did not return Z_OK");
                    deflateEnd(&mut strm);
                    return;
                }
            }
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

    unsafe fn dispatch(&mut self, state: &mut State, data_type: test_data_type, window_bits: c_int, strategy: c_int, sync: bool) {
        self.do_set_up(state, data_type);
        if state.skipped() {
            return;
        }
        self.bench(state, window_bits, strategy, sync);
    }
}

fn DEFLATE_ARGS() -> Vec<Vec<i64>> {
    vec![
        vec![1024, 1], vec![1024, 2], vec![1024, 3], vec![1024, 6], vec![1024, 9],
        vec![16384, 1], vec![16384, 2], vec![16384, 3], vec![16384, 6], vec![16384, 9],
        vec![131072, 1], vec![131072, 2], vec![131072, 3], vec![131072, 6], vec![131072, 9],
        vec![1048576, 1], vec![1048576, 2], vec![1048576, 3], vec![1048576, 6], vec![1048576, 9],
    ]
}

/* Strategy benchmarks use fewer size/level combos to keep test count reasonable */
fn DEFLATE_STRATEGY_ARGS() -> Vec<Vec<i64>> {
    vec![
        vec![1024, 1], vec![1024, 6], vec![1024, 9],
        vec![1048576, 1], vec![1048576, 6], vec![1048576, 9],
    ]
}

/* Non-text data types use a reduced size/level ladder to keep the benchmark
   count down; the text variants keep the full ladders. */
fn DEFLATE_DATA_ARGS() -> Vec<Vec<i64>> {
    vec![
        vec![131072, 2], vec![131072, 3], vec![131072, 6], vec![131072, 9],
        vec![1048576, 2], vec![1048576, 3], vec![1048576, 6], vec![1048576, 9],
    ]
}

/* Sync-flush variants use Args(chunk, level), two cadences at the default level */
fn DEFLATE_SYNC_ARGS() -> Vec<Vec<i64>> {
    vec![vec![1024, 6], vec![4096, 6]]
}

/* Registered at runtime for the data types selected by --benchmark_data_types */
macro_rules! DEFLATE_REGISTER {
    ($list:expr, $mask:expr, $variant:ident, $data:ident, $wbits:expr, $strategy:expr, $sync:expr, $dt:expr, $args:expr) => {
        if $mask & (1 << $dt as u32) != 0 {
            $list.push(Benchmark {
                name: concat!("deflate_bench/", stringify!($variant), "/", stringify!($data)).to_string(),
                args: $args.into(),
                func: Box::new(|state| unsafe {
                    let mut fixture = deflate_bench::new(state);
                    fixture.dispatch(state, $dt, $wbits, $strategy, $sync);
                    fixture.tear_down(state);
                }),
            });
        }
    };
}

macro_rules! DEFLATE_REGISTER_ALL_DATA {
    ($list:expr, $mask:expr, $variant:ident, $wbits:expr, $strategy:expr, $sync:expr, $text_args:expr, $data_args:expr) => {
        DEFLATE_REGISTER!($list, $mask, $variant, text, $wbits, $strategy, $sync, TEST_DATA_TEXT, $text_args);
        DEFLATE_REGISTER!($list, $mask, $variant, short_match, $wbits, $strategy, $sync, TEST_DATA_SHORT_MATCH, $data_args);
        DEFLATE_REGISTER!($list, $mask, $variant, dna, $wbits, $strategy, $sync, TEST_DATA_DNA, $data_args);
        DEFLATE_REGISTER!($list, $mask, $variant, random, $wbits, $strategy, $sync, TEST_DATA_RANDOM, $data_args);
        DEFLATE_REGISTER!($list, $mask, $variant, literals, $wbits, $strategy, $sync, TEST_DATA_LITERALS, $data_args);
        DEFLATE_REGISTER!($list, $mask, $variant, mixed, $wbits, $strategy, $sync, TEST_DATA_MIXED, $data_args);
        DEFLATE_REGISTER!($list, $mask, $variant, realistic_rgb, $wbits, $strategy, $sync, TEST_DATA_REALISTIC_RGB, $data_args);
        DEFLATE_REGISTER!($list, $mask, $variant, striped_rgb, $wbits, $strategy, $sync, TEST_DATA_STRIPED_RGB, $data_args);
        DEFLATE_REGISTER!($list, $mask, $variant, logfile, $wbits, $strategy, $sync, TEST_DATA_LOGFILE, $data_args);
    };
}

pub fn deflate_register_data_types(list: &mut Vec<Benchmark>, mask: u32) {
    /* Parameterized deflate with zlib wrapping (includes adler32 checksum) */
    DEFLATE_REGISTER_ALL_DATA!(list, mask, level, MAX_WBITS, Z_DEFAULT_STRATEGY, false, DEFLATE_ARGS(), DEFLATE_DATA_ARGS());
    /* Parameterized raw deflate without checksum */
    DEFLATE_REGISTER_ALL_DATA!(list, mask, nocrc, -MAX_WBITS, Z_DEFAULT_STRATEGY, false, DEFLATE_ARGS(), DEFLATE_DATA_ARGS());
    /* Parameterized deflate with filtered strategy */
    DEFLATE_REGISTER_ALL_DATA!(list, mask, filtered, MAX_WBITS, Z_FILTERED, false, DEFLATE_STRATEGY_ARGS(), DEFLATE_DATA_ARGS());
    /* Parameterized deflate with Huffman-only strategy */
    DEFLATE_REGISTER_ALL_DATA!(list, mask, huffman, MAX_WBITS, Z_HUFFMAN_ONLY, false, DEFLATE_STRATEGY_ARGS(), DEFLATE_DATA_ARGS());
    /* Parameterized deflate with RLE strategy */
    DEFLATE_REGISTER_ALL_DATA!(list, mask, rle, MAX_WBITS, Z_RLE, false, DEFLATE_STRATEGY_ARGS(), DEFLATE_DATA_ARGS());
    /* Parameterized deflate with fixed Huffman codes */
    DEFLATE_REGISTER_ALL_DATA!(list, mask, fixed, MAX_WBITS, Z_FIXED, false, DEFLATE_STRATEGY_ARGS(), DEFLATE_DATA_ARGS());
    /* Parameterized deflate with periodic Z_SYNC_FLUSH, cutting many small blocks so
       tree construction is a much larger share of the work than whole-buffer runs show */
    DEFLATE_REGISTER_ALL_DATA!(list, mask, sync_flush, MAX_WBITS, Z_DEFAULT_STRATEGY, true, DEFLATE_SYNC_ARGS(), DEFLATE_SYNC_ARGS());
}
