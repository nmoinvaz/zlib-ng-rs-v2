/* benchmark_adler32_copy.rs -- benchmark adler32 (elided copy) variants
 * Copyright (C) 2022 Nathan Moinvaziri, Adam Stylinski
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use crate::{Benchmark, Fixture, State, range};
use std::ffi::{c_int, c_uchar};
use std::hint::black_box;
use std::ptr::copy_nonoverlapping;
use z::arch_functions::*;
use z::zutil_p::*;

const MAX_RANDOM_INTS: usize = 1024 * 1024;
const MAX_RANDOM_INTS_SIZE: usize = MAX_RANDOM_INTS * size_of::<u32>();

type adler32_cpy_func = unsafe fn(adler: u32, dst: *mut c_uchar, buf: *const u8, len: usize) -> u32;

unsafe extern "C" {
    fn rand() -> c_int;
}

struct adler32_copy {
    random_ints_src: *mut u32,
    random_ints_dst: *mut u32,
}

impl Fixture for adler32_copy {
    unsafe fn new(state: &State) -> Self {
        /* Control the alignment so that we have the best case scenario for loads. With
         * AVX512, unaligned loads can mean we're crossing a cacheline boundary at every load.
         * And while this is a realistic scenario, it makes it difficult to compare benchmark
         * to benchmark because one allocation could have been aligned perfectly for the loads
         * while the subsequent one happened to not be. This is not to be advantageous to AVX512
         * (indeed, all lesser SIMD implementations benefit from this aligned allocation), but to
         * control the _consistency_ of the results */
        let random_ints_src = zng_alloc(MAX_RANDOM_INTS_SIZE) as *mut u32;
        let random_ints_dst = zng_alloc(MAX_RANDOM_INTS_SIZE) as *mut u32;
        assert!(!random_ints_src.is_null() && !random_ints_dst.is_null());

        for i in 0..MAX_RANDOM_INTS {
            *random_ints_src.add(i) = rand() as u32;
        }
        adler32_copy { random_ints_src, random_ints_dst }
    }

    unsafe fn tear_down(&mut self, state: &State) {
        zng_free(self.random_ints_src as _);
        zng_free(self.random_ints_dst as _);
    }
}

impl adler32_copy {
    unsafe fn bench(&mut self, state: &mut State, adler32_func: adler32_cpy_func) {
        let mut hash: u32 = 0;
        let len = state.range() as usize;

        state.iterate(|| hash = adler32_func(hash, self.random_ints_dst as *mut c_uchar, self.random_ints_src as *const c_uchar, len));

        black_box(hash);
    }
}

macro_rules! BENCHMARK_ADLER32_COPY {
    ($list:expr, $name:ident, $fptr:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, adler32_copy, $name, $fptr, $support_flag != 0, range(8, 8192, MAX_RANDOM_INTS_SIZE as i64))
    };
}

macro_rules! BENCHMARK_ADLER32_BASELINE_COPY {
    ($list:expr, $name:ident, $fptr:expr, $support_flag:expr) => {{
        unsafe fn copy(init_sum: u32, dst: *mut c_uchar, buf: *const u8, len: usize) -> u32 {
            copy_nonoverlapping(buf, dst, len);
            $fptr(init_sum, buf, len)
        }
        BENCHMARK_ADLER32_COPY!($list, $name, copy, $support_flag)
    }};
}

pub fn register(list: &mut Vec<Benchmark>) {
    BENCHMARK_ADLER32_BASELINE_COPY!(list, c, adler32_c, 1);

    #[cfg(feature = "disable_runtime_cpu_detection")]
    BENCHMARK_ADLER32_BASELINE_COPY!(list, native, z::arch_functions::native.adler32, 1);
    #[cfg(not(feature = "disable_runtime_cpu_detection"))]
    {
        #[cfg(feature = "arm_neon")]
        {
            /* If we inline this copy for neon, the function would go here */
            BENCHMARK_ADLER32_COPY!(list, neon, adler32_fold_copy_neon, test_cpu_features.arm.has_neon);
            BENCHMARK_ADLER32_BASELINE_COPY!(list, neon_copy_baseline, adler32_neon, test_cpu_features.arm.has_neon);
        }

        #[cfg(feature = "ppc_vmx")]
        //BENCHMARK_ADLER32_COPY!(list, vmx_inline_copy, adler32_fold_copy_vmx, test_cpu_features.power.has_altivec);
        BENCHMARK_ADLER32_BASELINE_COPY!(list, vmx_copy_baseline, adler32_vmx, test_cpu_features.power.has_altivec);
        #[cfg(feature = "power8_vsx")]
        //BENCHMARK_ADLER32_COPY!(list, power8_inline_copy, adler32_fold_copy_power8, test_cpu_features.power.has_arch_2_07);
        BENCHMARK_ADLER32_BASELINE_COPY!(list, power8, adler32_power8, test_cpu_features.power.has_arch_2_07);

        #[cfg(feature = "riscv_rvv")]
        //BENCHMARK_ADLER32_COPY!(list, rvv, adler32_rvv, test_cpu_features.riscv.has_rvv);
        BENCHMARK_ADLER32_BASELINE_COPY!(list, rvv, adler32_rvv, test_cpu_features.riscv.has_rvv);

        #[cfg(feature = "x86_sse42")]
        {
            BENCHMARK_ADLER32_BASELINE_COPY!(list, sse42_baseline, adler32_ssse3, test_cpu_features.x86.has_ssse3);
            BENCHMARK_ADLER32_COPY!(list, sse42, adler32_fold_copy_sse42, test_cpu_features.x86.has_sse42);
        }
        #[cfg(feature = "x86_avx2")]
        {
            BENCHMARK_ADLER32_BASELINE_COPY!(list, avx2_baseline, adler32_avx2, test_cpu_features.x86.has_avx2);
            BENCHMARK_ADLER32_COPY!(list, avx2, adler32_fold_copy_avx2, test_cpu_features.x86.has_avx2);
        }
        #[cfg(feature = "x86_avx512")]
        {
            BENCHMARK_ADLER32_BASELINE_COPY!(list, avx512_baseline, adler32_avx512, test_cpu_features.x86.has_avx512_common);
            BENCHMARK_ADLER32_COPY!(list, avx512, adler32_fold_copy_avx512, test_cpu_features.x86.has_avx512_common);
        }
        #[cfg(feature = "x86_avx512vnni")]
        {
            BENCHMARK_ADLER32_BASELINE_COPY!(list, avx512_vnni_baseline, adler32_avx512_vnni, test_cpu_features.x86.has_avx512vnni);
            BENCHMARK_ADLER32_COPY!(list, avx512_vnni, adler32_fold_copy_avx512_vnni, test_cpu_features.x86.has_avx512vnni);
        }

        #[cfg(feature = "loongarch_lsx")]
        {
            BENCHMARK_ADLER32_BASELINE_COPY!(list, lsx_baseline, adler32_lsx, test_cpu_features.loongarch.has_lsx);
            BENCHMARK_ADLER32_COPY!(list, lsx, adler32_fold_copy_lsx, test_cpu_features.loongarch.has_lsx);
        }
        #[cfg(feature = "loongarch_lasx")]
        {
            BENCHMARK_ADLER32_BASELINE_COPY!(list, lasx_baseline, adler32_lasx, test_cpu_features.loongarch.has_lasx);
            BENCHMARK_ADLER32_COPY!(list, lasx, adler32_fold_copy_lasx, test_cpu_features.loongarch.has_lasx);
        }
    }
}
