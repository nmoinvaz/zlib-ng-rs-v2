/* benchmark_inflate.rs -- benchmark inflate() without crc32/adler32
 * Copyright (C) 2024-2025 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::compressible_data_p::gen_compressible_data;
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
const NUM_TESTS: usize = 6;

struct inflate_bench {
    inbuff: *mut u8,
    outbuff: *mut u8,
    compressed_buff: [*mut u8; NUM_TESTS],
    compressed_sizes: [z_uintmax_t; NUM_TESTS],
    sizes: [u32; NUM_TESTS],
}

impl Fixture for inflate_bench {
    unsafe fn new(state: &State) -> Self {
        let mut err: c_int;
        let mut this = inflate_bench {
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
        this.inbuff = gen_compressible_data(MAX_SIZE);
        if this.inbuff.is_null() {
            free(this.outbuff as _);
            this.outbuff = null_mut();
            state.skip_with_error("gen_compressible_data() failed");
            return this;
        }

        // Initialize Deflate state
        let mut strm: z_stream = zeroed();

        err = deflateInit2(&mut strm, Z_BEST_COMPRESSION, Z_DEFLATED, -15, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY);
        if err != Z_OK {
            state.skip_with_error("deflateInit2 did not return Z_OK");
            return this;
        }

        // Compress data into different buffers
        for i in 0..NUM_TESTS {
            this.compressed_buff[i] = malloc(this.sizes[i] as usize + 64) as *mut u8;
            if this.compressed_buff[i].is_null() {
                state.skip_with_error("malloc failed");
                return this;
            }

            strm.avail_in = this.sizes[i]; // Size of the input buffer
            strm.next_in = this.inbuff; // Pointer to the input buffer
            strm.next_out = this.compressed_buff[i]; // Pointer to the output buffer
            strm.avail_out = this.sizes[i] + 64; // Maximum size of the output buffer

            err = deflate(&mut strm, Z_FINISH); // Perform compression
            if err != Z_STREAM_END {
                state.skip_with_error("deflate did not return Z_STREAM_END");
                deflateEnd(&mut strm);
                return this;
            }

            this.compressed_sizes[i] = strm.total_out as z_uintmax_t; // Total compressed size

            err = deflateReset(&mut strm); // Reset Deflate state
            if err != Z_OK {
                state.skip_with_error("deflateReset did not return Z_OK");
                return this;
            }
        }

        err = deflateEnd(&mut strm); // Clean up the deflate stream
        if err != Z_OK {
            state.skip_with_error("deflateEnd did not return Z_OK");
        }
        this
    }

    unsafe fn tear_down(&mut self, _: &State) {
        free(self.inbuff as _);
        free(self.outbuff as _);

        for i in 0..NUM_TESTS {
            free(self.compressed_buff[i] as _);
        }
    }
}

impl inflate_bench {
    unsafe fn bench(&mut self, state: &mut State, _: ()) {
        let mut err: c_int;
        let mut index = 0;
        while self.sizes[index] != state.range() as u32 {
            index += 1;
        }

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

            strm.avail_in = self.compressed_sizes[index] as u32; // Size of the input
            strm.next_in = self.compressed_buff[index]; // Pointer to the compressed data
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
}

macro_rules! BENCHMARK_INFLATE {
    ($list:expr, $name:ident) => {
        BENCHMARK_F!($list, inflate_bench, $name, (), true, vec![1, 64, 1024, 16 << 10, 128 << 10, 1024 << 10])
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    BENCHMARK_INFLATE!(list, inflate_nocrc);
}
