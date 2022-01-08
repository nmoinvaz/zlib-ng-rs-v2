/* benchmark_adler32.rs -- benchmark adler32 variants
 * Copyright (C) 2022 Nathan Moinvaziri, Adam Stylinski
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::{Benchmark, Fixture, State, range};
use std::ffi::{c_int, c_uchar};
use std::hint::black_box;
use z::cpu_features::*;
use z::zutil_p::*;

const MAX_RANDOM_INTS: usize = 1024 * 1024;
const MAX_RANDOM_INTS_SIZE: usize = MAX_RANDOM_INTS * size_of::<u32>();

type adler32_func = unsafe fn(adler: u32, buf: *const c_uchar, len: usize) -> u32;

unsafe extern "C" {
    fn rand() -> c_int;
}

struct adler32 {
    random_ints: *mut u32,
}

impl Fixture for adler32 {
    unsafe fn new(state: &State) -> Self {
        /* Control the alignment so that we have the best case scenario for loads. With
         * AVX512, unaligned loads can mean we're crossing a cacheline boundary at every load.
         * And while this is a realistic scenario, it makes it difficult to compare benchmark
         * to benchmark because one allocation could have been aligned perfectly for the loads
         * while the subsequent one happened to not be. This is not to be advantageous to AVX512
         * (indeed, all lesser SIMD implementations benefit from this aligned allocation), but to
         * control the _consistency_ of the results */
        let random_ints = zng_alloc(MAX_RANDOM_INTS_SIZE) as *mut u32;
        assert!(!random_ints.is_null());

        for i in 0..MAX_RANDOM_INTS {
            *random_ints.add(i) = rand() as u32;
        }
        adler32 { random_ints }
    }

    unsafe fn tear_down(&mut self, state: &State) {
        zng_free(self.random_ints as _);
    }
}

impl adler32 {
    unsafe fn bench(&mut self, state: &mut State, adler32: adler32_func) {
        let mut hash: u32 = 0;
        let len = state.range() as usize;

        state.iterate(|| hash = adler32(hash, self.random_ints as *const c_uchar, len));

        black_box(hash);
    }
}

macro_rules! BENCHMARK_ADLER32 {
    ($list:expr, $name:ident, $fptr:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, adler32, $name, $fptr, $support_flag != 0, range(8, 2048, MAX_RANDOM_INTS_SIZE as i64))
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    BENCHMARK_ADLER32!(list, c, adler32_c, 1);

    #[cfg(feature = "arm_neon_adler32")]
    BENCHMARK_ADLER32!(list, neon, adler32_neon, arm_has_neon);
    #[cfg(all(feature = "power8_vsx_adler32", not(feature = "arm_neon_adler32")))]
    BENCHMARK_ADLER32!(list, power8, adler32_power8, power_cpu_has_arch_2_07);
    #[cfg(all(feature = "ppc_vmx_adler32", not(any(feature = "arm_neon_adler32", feature = "power8_vsx_adler32"))))]
    BENCHMARK_ADLER32!(list, vmx, adler32_vmx, power_cpu_has_altivec);

    #[cfg(feature = "x86_ssse3_adler32")]
    BENCHMARK_ADLER32!(list, ssse3, adler32_ssse3, x86_cpu_has_ssse3);
    #[cfg(feature = "x86_sse41_adler32")]
    BENCHMARK_ADLER32!(list, sse41, adler32_sse41, x86_cpu_has_sse41);
    #[cfg(feature = "x86_avx2_adler32")]
    BENCHMARK_ADLER32!(list, avx2, adler32_avx2, x86_cpu_has_avx2);
    #[cfg(feature = "x86_avx512_adler32")]
    BENCHMARK_ADLER32!(list, avx512, adler32_avx512, x86_cpu_has_avx512);
    #[cfg(feature = "x86_avx512vnni_adler32")]
    BENCHMARK_ADLER32!(list, avx512_vnni, adler32_avx512_vnni, x86_cpu_has_avx512vnni);
}
