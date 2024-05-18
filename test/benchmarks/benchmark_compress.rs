/* benchmark_compress.rs -- benchmark compress()
 * Copyright (C) 2024 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::{Benchmark, Fixture, State};
use std::hint::black_box;
use std::ptr::copy_nonoverlapping;
use z::zbuild::z_uintmax_t;
use z::zlib::*;
use z::zutil_p::*;

const MAX_SIZE: usize = 32 * 1024;

struct compress_bench {
    maxlen: z_uintmax_t,
    inbuff: *mut u8,
    outbuff: *mut u8,
}

impl Fixture for compress_bench {
    unsafe fn new(state: &State) -> Self {
        let teststr: [u8; 42] = *b"Hello hello World broken Test tast mello.\0";
        let maxlen = MAX_SIZE as z_uintmax_t;

        let inbuff = zng_alloc(MAX_SIZE + 1) as *mut u8;
        assert!(!inbuff.is_null());

        let outbuff = zng_alloc(MAX_SIZE + 1) as *mut u8;
        assert!(!outbuff.is_null());

        let mut pos = 0;
        for _ in (0..MAX_SIZE - 42).step_by(42) {
            copy_nonoverlapping(teststr.as_ptr(), inbuff.add(pos), teststr.len());
            pos += teststr.len() - 1;
        }
        compress_bench { maxlen, inbuff, outbuff }
    }

    unsafe fn tear_down(&mut self, state: &State) {
        zng_free(self.inbuff as _);
        zng_free(self.outbuff as _);
    }
}

impl compress_bench {
    unsafe fn bench(&mut self, state: &mut State, _: ()) {
        let mut err = 0;
        let len = state.range() as z_uintmax_t;

        state.iterate(|| err = compress(self.outbuff, &mut self.maxlen, self.inbuff, len));

        black_box(err);
    }
}

macro_rules! BENCHMARK_COMPRESS {
    ($list:expr, $name:ident) => {
        BENCHMARK_F!($list, compress_bench, $name, (), true, vec![1, 8, 16, 32, 64, 512, 4 << 10, 32 << 10])
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    BENCHMARK_COMPRESS!(list, compress_bench);
}
