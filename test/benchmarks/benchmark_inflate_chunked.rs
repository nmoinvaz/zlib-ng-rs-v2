/* benchmark_inflate_chunked.rs -- benchmark inflate() with various output buffer sizes
 * Copyright (C) 2026 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::compressible_data_p::gen_compressible_data;
use crate::{Benchmark, Fixture, State};
use std::ffi::{c_int, c_void};
use std::mem::zeroed;
use std::ptr::null_mut;
use z::MIN;
use z::zbuild::z_uintmax_t;
use z::zconf::MAX_MEM_LEVEL;
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

const TOTAL_SIZE: usize = 256 * 1024;

struct inflate_chunked {
    inbuff: *mut u8,
    outbuff: *mut u8,
    compressed: *mut u8,
    compressed_size: z_uintmax_t,
}

impl Fixture for inflate_chunked {
    unsafe fn new(state: &State) -> Self {
        let mut err: c_int;
        let mut this = inflate_chunked { inbuff: null_mut(), outbuff: null_mut(), compressed: null_mut(), compressed_size: 0 };
        this.outbuff = malloc(TOTAL_SIZE) as *mut u8;
        if this.outbuff.is_null() {
            state.skip_with_error("malloc failed");
            return this;
        }

        this.inbuff = gen_compressible_data(TOTAL_SIZE);
        if this.inbuff.is_null() {
            free(this.outbuff as _);
            this.outbuff = null_mut();
            state.skip_with_error("gen_compressible_data() failed");
            return this;
        }

        let mut strm: z_stream = zeroed();

        err = deflateInit2(&mut strm, Z_BEST_COMPRESSION, Z_DEFLATED, -15, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY);
        if err != Z_OK {
            state.skip_with_error("deflateInit2 failed");
            return this;
        }

        this.compressed_size = deflateBound(&mut strm, TOTAL_SIZE as _) as z_uintmax_t;
        this.compressed = malloc(this.compressed_size as usize) as *mut u8;
        if this.compressed.is_null() {
            state.skip_with_error("malloc failed");
            deflateEnd(&mut strm);
            return this;
        }

        strm.avail_in = TOTAL_SIZE as u32;
        strm.next_in = this.inbuff;
        strm.next_out = this.compressed;
        strm.avail_out = this.compressed_size as u32;

        err = deflate(&mut strm, Z_FINISH);
        if err != Z_STREAM_END {
            state.skip_with_error("deflate did not return Z_STREAM_END");
            deflateEnd(&mut strm);
            return this;
        }

        this.compressed_size = strm.total_out as z_uintmax_t;
        deflateEnd(&mut strm);
        this
    }

    unsafe fn tear_down(&mut self, _: &State) {
        free(self.inbuff as _);
        free(self.outbuff as _);
        free(self.compressed as _);
    }
}

impl inflate_chunked {
    unsafe fn bench(&mut self, state: &mut State, _: ()) {
        let mut err: c_int;
        let max_chunk_size: u32 = state.range() as u32;

        let mut strm: z_stream = zeroed();

        err = inflateInit2(&mut strm, -15);
        if err != Z_OK {
            state.skip_with_error("inflateInit2 failed");
            return;
        }

        let mut error: Option<&'static str> = None;
        state.iterate(|| {
            if error.is_some() {
                return;
            }

            err = inflateReset(&mut strm);
            if err != Z_OK {
                error = Some("inflateReset failed");
                return;
            }

            strm.avail_in = self.compressed_size as u32;
            strm.next_in = self.compressed;

            /* Inflate chunk-by-chunk */
            let mut out_pos: *mut u8 = self.outbuff;
            let mut bytes_left: u32 = TOTAL_SIZE as u32;

            while bytes_left > 0 {
                let chunk_size: u32 = MIN!(bytes_left, max_chunk_size);
                strm.next_out = out_pos;
                strm.avail_out = chunk_size;

                err = inflate(&mut strm, Z_NO_FLUSH);
                if err == Z_STREAM_END {
                    break;
                }
                if err != Z_OK {
                    error = Some("inflate failed");
                    inflateEnd(&mut strm);
                    return;
                }

                let processed: u32 = chunk_size - strm.avail_out;
                if processed == 0 {
                    error = Some("inflate made no progress");
                    inflateEnd(&mut strm);
                    return;
                }
                out_pos = out_pos.add(processed as usize);
                bytes_left -= processed;
            }

            if err != Z_STREAM_END || strm.total_out as usize != TOTAL_SIZE {
                error = Some("inflate did not produce the full output");
                inflateEnd(&mut strm);
            }
        });
        if let Some(msg) = error {
            state.skip_with_error(msg);
            return;
        }

        inflateEnd(&mut strm);
    }
}

pub fn register(list: &mut Vec<Benchmark>) {
    /* Arg values are avail_out per inflate() call, simulating PNG row widths */
    BENCHMARK_F!(list, inflate_chunked, small_output_buf, (), true,
        vec![64, 128, 256, 512, 1024, 2048, 4096, 16384, 65536, 131072, 262144]);
}
