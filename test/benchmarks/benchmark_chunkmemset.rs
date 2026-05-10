/* benchmark_chunkmemset.rs -- benchmark chunkmemset_safe variants
 * Copyright (C) 2026 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use crate::{Benchmark, Fixture, State};
use std::hint::black_box;
use z::arch_functions::*;
use z::zutil::*;

const BUFSIZE: usize = 8192;
const BENCH_MAX_DIST: usize = 64;

type chunkmemset_safe_func = unsafe fn(out: *mut u8, from: *mut u8, len: usize, left: usize) -> *mut u8;

struct chunkmemset {
    buf: *mut u8,
}

impl Fixture for chunkmemset {
    unsafe fn new(state: &State) -> Self {
        let buf = zng_alloc_aligned(BUFSIZE as u32, 64) as *mut u8;
        if buf.is_null() {
            state.skip_with_error("malloc failed");
            return chunkmemset { buf };
        }
        for i in 0..BUFSIZE {
            *buf.add(i) = (i & 0xFF) as u8;
        }
        chunkmemset { buf }
    }

    unsafe fn tear_down(&mut self, _: &State) {
        zng_free_aligned(self.buf as _);
    }
}

impl chunkmemset {
    unsafe fn bench(&mut self, state: &mut State, chunkmemset_safe: chunkmemset_safe_func) {
        let dist: usize = state.arg(0) as usize;
        let len: usize = state.arg(1) as usize;
        let out: *mut u8 = self.buf.wrapping_add(BENCH_MAX_DIST);
        let from: *mut u8 = out.wrapping_sub(dist);
        let left: usize = BUFSIZE - BENCH_MAX_DIST;

        state.iterate(|| {
            let result: *mut u8 = chunkmemset_safe(out, from, len, left);
            black_box(result);
        });
    }
}

macro_rules! BENCHMARK_CHUNKMEMSET {
    ($list:expr, $name:ident, $fn:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, chunkmemset, $name, $fn, $support_flag != 0, vec![
            vec![1, 32],   /* memset path */
            vec![1, 258],
            vec![2, 16],   /* fast vdupq, small */
            vec![2, 64],   /* fast vdupq, main loop */
            vec![2, 258],
            vec![3, 16],   /* magazine (TBL/PERMUTE) small */
            vec![3, 64],
            vec![3, 258],
            vec![4, 16],   /* fast vdupq u32 */
            vec![4, 258],
            vec![6, 16],   /* magazine, half-chunk on AVX2 */
            vec![6, 258],
            vec![8, 16],   /* fast vdupq u64 */
            vec![8, 258],
            vec![15, 258], /* magazine, dist near chunk */
            vec![16, 258], /* dist == chunk_t boundary */
            vec![32, 64],  /* chunkcopy direct */
            vec![32, 258],
            vec![8, 3],    /* dist >= len bypass (no fold) */
            vec![15, 8],   /* dist >= len bypass */
        ])
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    if CHUNKSET_FALLBACK {
        BENCHMARK_CHUNKMEMSET!(list, c, chunkmemset_safe_c, 1);
    }

    #[cfg(feature = "disable_runtime_cpu_detection")]
    BENCHMARK_CHUNKMEMSET!(list, native, z::arch_functions::native.chunkmemset_safe, 1);
    #[cfg(not(feature = "disable_runtime_cpu_detection"))]
    {
        #[cfg(feature = "arm_neon")]
        BENCHMARK_CHUNKMEMSET!(list, neon, chunkmemset_safe_neon, test_cpu_features.arm.has_neon);

        #[cfg(feature = "x86_sse2")]
        BENCHMARK_CHUNKMEMSET!(list, sse2, chunkmemset_safe_sse2, test_cpu_features.x86.has_sse2);
        #[cfg(feature = "x86_ssse3")]
        BENCHMARK_CHUNKMEMSET!(list, ssse3, chunkmemset_safe_ssse3, test_cpu_features.x86.has_ssse3);
        #[cfg(feature = "x86_avx2")]
        BENCHMARK_CHUNKMEMSET!(list, avx2, chunkmemset_safe_avx2, test_cpu_features.x86.has_avx2);
        #[cfg(feature = "x86_avx512")]
        BENCHMARK_CHUNKMEMSET!(list, avx512, chunkmemset_safe_avx512, test_cpu_features.x86.has_avx512_common);

        #[cfg(feature = "power8_vsx")]
        BENCHMARK_CHUNKMEMSET!(list, power8, chunkmemset_safe_power8, test_cpu_features.power.has_arch_2_07);

        #[cfg(feature = "riscv_rvv")]
        BENCHMARK_CHUNKMEMSET!(list, rvv, chunkmemset_safe_rvv, test_cpu_features.riscv.has_rvv);

        #[cfg(feature = "loongarch_lsx")]
        BENCHMARK_CHUNKMEMSET!(list, lsx, chunkmemset_safe_lsx, test_cpu_features.loongarch.has_lsx);
        #[cfg(feature = "loongarch_lasx")]
        BENCHMARK_CHUNKMEMSET!(list, lasx, chunkmemset_safe_lasx, test_cpu_features.loongarch.has_lasx);
    }
}
