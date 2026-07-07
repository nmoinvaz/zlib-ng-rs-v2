/* benchmark_inflate.rs -- benchmark inflate() without crc32/adler32
 * Copyright (C) 2024-2025 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::test_data_p::*;
use crate::{Benchmark, Fixture, State};
use std::ffi::{c_int, c_void};
use std::mem::zeroed;
use std::ptr::null_mut;
use z::zbuild::z_uintmax_t;
use z::zconf::MAX_MEM_LEVEL;
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

const MAX_SIZE: usize = 1024 * 1024;

struct inflate_bench {
    inbuff: *mut u8,
    outbuff: *mut u8,
    compressed_buff: *mut u8,
    compressed_size: z_uintmax_t,
}

impl Fixture for inflate_bench {
    /* Real setup runs from dispatch() so each variant can pass its data type
       without the type needing to live in state.range. */
    unsafe fn new(_: &State) -> Self {
        inflate_bench {
            inbuff: null_mut(),
            outbuff: null_mut(),
            compressed_buff: null_mut(),
            compressed_size: 0,
        }
    }

    unsafe fn tear_down(&mut self, _: &State) {
        free(self.inbuff as _);
        free(self.outbuff as _);
        free(self.compressed_buff as _);
    }
}

impl inflate_bench {
    unsafe fn do_set_up(&mut self, state: &State, data_type: test_data_type) {
        let mut err: c_int;
        let size: u32 = state.range() as u32;
        self.outbuff = malloc(MAX_SIZE + 16) as *mut u8;
        if self.outbuff.is_null() {
            state.skip_with_error("malloc failed");
            return;
        }

        // Initialize input buffer with the selected type of test data
        self.inbuff = gen_test_data(data_type, MAX_SIZE);
        if self.inbuff.is_null() {
            free(self.outbuff as _);
            self.outbuff = null_mut();
            state.skip_with_error("input data generator failed");
            return;
        }

        // Initialize Deflate state
        let mut strm: z_stream = zeroed();

        err = deflateInit2(&mut strm, Z_BEST_COMPRESSION, Z_DEFLATED, -15, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY);
        if err != Z_OK {
            state.skip_with_error("deflateInit2 did not return Z_OK");
            return;
        }

        // Compress the size being benchmarked
        let buf_cap: usize = deflateBound(&mut strm, size as _) as usize;
        self.compressed_buff = malloc(buf_cap) as *mut u8;
        if self.compressed_buff.is_null() {
            state.skip_with_error("malloc failed");
            deflateEnd(&mut strm);
            return;
        }

        strm.avail_in = size; // Size of the input buffer
        strm.next_in = self.inbuff; // Pointer to the input buffer
        strm.next_out = self.compressed_buff; // Pointer to the output buffer
        strm.avail_out = buf_cap as u32; // Maximum size of the output buffer

        err = deflate(&mut strm, Z_FINISH); // Perform compression
        if err != Z_STREAM_END {
            state.skip_with_error("deflate did not return Z_STREAM_END");
            deflateEnd(&mut strm);
            return;
        }

        self.compressed_size = strm.total_out as z_uintmax_t; // Total compressed size

        err = deflateEnd(&mut strm); // Clean up the deflate stream
        if err != Z_OK {
            state.skip_with_error("deflateEnd did not return Z_OK");
        }
    }

    unsafe fn bench(&mut self, state: &mut State) {
        let mut err: c_int;

        // Initialize the inflate stream
        let mut strm: z_stream = zeroed();

        err = inflateInit2(&mut strm, -15); // Initialize the inflate state, no crc/adler
        if err != Z_OK {
            state.skip_with_error("inflateInit did not return Z_OK");
            return;
        }

        let mut error: Option<&'static str> = None;
        state.iterate(|| {
            if error.is_some() {
                return;
            }

            // Perform reset, avoids benchmarking inflateInit and inflateEnd
            err = inflateReset(&mut strm);
            if err != Z_OK {
                error = Some("inflateReset did not return Z_OK");
                return;
            }

            strm.avail_in = self.compressed_size as u32; // Size of the input
            strm.next_in = self.compressed_buff; // Pointer to the compressed data
            strm.avail_out = MAX_SIZE as u32; // Max size for output
            strm.next_out = self.outbuff; // Output buffer

            // Perform decompression
            err = z::zlib::inflate(&mut strm, Z_FINISH);
            if err != Z_STREAM_END {
                error = Some("inflate did not return Z_STREAM_END");
                inflateEnd(&mut strm);
            }
        });
        if let Some(msg) = error {
            state.skip_with_error(msg);
            return;
        }

        // Finalize the inflation process
        err = inflateEnd(&mut strm);
        if err != Z_OK {
            state.skip_with_error("inflateEnd did not return Z_OK");
        }
    }

    unsafe fn dispatch(&mut self, state: &mut State, data_type: test_data_type) {
        self.do_set_up(state, data_type);
        if state.skipped() {
            return;
        }
        self.bench(state);
    }
}

/* The text variant keeps the full size ladder for size-scaling studies; the
   other data types use a reduced ladder to keep the benchmark count down. */
fn INFLATE_SIZES_ARGS() -> Vec<i64> {
    vec![1, 64, 1024, 16 << 10, 128 << 10, 1024 << 10]
}

fn INFLATE_SIZES_DATA_ARGS() -> Vec<i64> {
    vec![16 << 10, 128 << 10, 1024 << 10]
}

/* Registered at runtime for the data types selected by --benchmark_data_types */
macro_rules! INFLATE_REGISTER {
    ($list:expr, $mask:expr, $name:ident, $dt:expr, $args:expr) => {
        if $mask & (1 << $dt as u32) != 0 {
            $list.push(Benchmark {
                name: concat!("inflate_bench/nocrc/", stringify!($name)).to_string(),
                args: $args.into(),
                func: Box::new(|state| unsafe {
                    let mut fixture = inflate_bench::new(state);
                    fixture.dispatch(state, $dt);
                    fixture.tear_down(state);
                }),
            });
        }
    };
}

pub fn inflate_register_data_types(list: &mut Vec<Benchmark>, mask: u32) {
    INFLATE_REGISTER!(list, mask, text, TEST_DATA_TEXT, INFLATE_SIZES_ARGS());
    INFLATE_REGISTER!(list, mask, short_match, TEST_DATA_SHORT_MATCH, INFLATE_SIZES_DATA_ARGS());
    INFLATE_REGISTER!(list, mask, dna, TEST_DATA_DNA, INFLATE_SIZES_DATA_ARGS());
    INFLATE_REGISTER!(list, mask, random, TEST_DATA_RANDOM, INFLATE_SIZES_DATA_ARGS());
    INFLATE_REGISTER!(list, mask, literals, TEST_DATA_LITERALS, INFLATE_SIZES_DATA_ARGS());
    INFLATE_REGISTER!(list, mask, mixed, TEST_DATA_MIXED, INFLATE_SIZES_DATA_ARGS());
    INFLATE_REGISTER!(list, mask, realistic_rgb, TEST_DATA_REALISTIC_RGB, INFLATE_SIZES_DATA_ARGS());
    INFLATE_REGISTER!(list, mask, striped_rgb, TEST_DATA_STRIPED_RGB, INFLATE_SIZES_DATA_ARGS());
}
