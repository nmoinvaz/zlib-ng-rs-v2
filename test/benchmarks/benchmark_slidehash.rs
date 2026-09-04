/* benchmark_slidehash.rs -- benchmark slide_hash variants
 * Copyright (C) 2022 Adam Stylinski, Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use crate::{Benchmark, Fixture, State, range};
use std::ffi::{c_int, c_void};
use std::hint::black_box;
use z::arch_functions::*;
use z::deflate::*;
use z::zutil::*;

const MAX_RANDOM_INTS: usize = 32768;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
    fn rand() -> c_int;
}

struct slide_hash {
    l0: *mut u16,
    l1: *mut u16,
    s_g: *mut deflate_state,
}

impl Fixture for slide_hash {
    /**
     * @brief Prepare the benchmark fixture by allocating and initializing working data.
     *
     * Allocates two 64-byte-aligned arrays of `u16` (one of size HASH_SIZE, one of size MAX_RANDOM_INTS),
     * fills them with pseudorandom `u16` values, allocates a `deflate_state` structure, and sets
     * its `head` and `prev` pointers to the allocated arrays.
     *
     * @param state Benchmark-provided state object from Google Benchmark (supplied by the framework).
     */
    unsafe fn new(_: &State) -> Self {
        let l0 = zng_alloc_aligned((HASH_SIZE as usize * size_of::<u16>()) as u32, 64) as *mut u16;

        for i in 0..HASH_SIZE as usize {
            *l0.add(i) = rand() as u16;
        }

        let l1 = zng_alloc_aligned((MAX_RANDOM_INTS * size_of::<u16>()) as u32, 64) as *mut u16;

        for i in 0..MAX_RANDOM_INTS {
            *l1.add(i) = rand() as u16;
        }

        let s = malloc(size_of::<deflate_state>()) as *mut deflate_state;
        (*s).head = l0;
        (*s).prev = l1;
        slide_hash { l0, l1, s_g: s }
    }

    unsafe fn tear_down(&mut self, _: &State) {
        zng_free_aligned(self.l0 as _);
        zng_free_aligned(self.l1 as _);
        free(self.s_g as _);
    }
}

impl slide_hash {
    unsafe fn bench(&mut self, state: &mut State, slide_hash: slide_hash_func) {
        (*self.s_g).w_size = state.range() as u32;
        (*self.s_g).slide_len = (*self.s_g).w_size;

        state.iterate(|| {
            slide_hash(self.s_g);
            black_box(self.s_g);
        });
    }
}

macro_rules! BENCHMARK_SLIDEHASH {
    ($list:expr, $name:ident, $fptr:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, slide_hash, $name, $fptr, $support_flag != 0, range(2, 512, MAX_RANDOM_INTS as i64))
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    if SLIDE_HASH_FALLBACK {
        BENCHMARK_SLIDEHASH!(list, c, slide_hash_c, 1);
    }

    #[cfg(feature = "disable_runtime_cpu_detection")]
    BENCHMARK_SLIDEHASH!(list, native, z::arch_functions::native.slide_hash, 1);
    #[cfg(not(feature = "disable_runtime_cpu_detection"))]
    {
        #[cfg(feature = "arm_simd")]
        BENCHMARK_SLIDEHASH!(list, armv6, slide_hash_armv6, test_cpu_features.arm.has_simd);
        #[cfg(feature = "arm_neon")]
        BENCHMARK_SLIDEHASH!(list, neon, slide_hash_neon, test_cpu_features.arm.has_neon);
        #[cfg(feature = "mips_msa")]
        BENCHMARK_SLIDEHASH!(list, msa, slide_hash_msa, test_cpu_features.mips.has_msa);
        #[cfg(feature = "power8_vsx")]
        BENCHMARK_SLIDEHASH!(list, power8, slide_hash_power8, test_cpu_features.power.has_arch_2_07);
        #[cfg(feature = "ppc_vmx")]
        BENCHMARK_SLIDEHASH!(list, vmx, slide_hash_vmx, test_cpu_features.power.has_altivec);
        #[cfg(feature = "s390_vx")]
        BENCHMARK_SLIDEHASH!(list, vx, slide_hash_vx, test_cpu_features.s390.has_vx);
        #[cfg(feature = "riscv_rvv")]
        BENCHMARK_SLIDEHASH!(list, rvv, slide_hash_rvv, test_cpu_features.riscv.has_rvv);
        #[cfg(feature = "x86_sse2")]
        BENCHMARK_SLIDEHASH!(list, sse2, slide_hash_sse2, test_cpu_features.x86.has_sse2);
        #[cfg(feature = "x86_avx2")]
        BENCHMARK_SLIDEHASH!(list, avx2, slide_hash_avx2, test_cpu_features.x86.has_avx2);
        #[cfg(feature = "loongarch_lsx")]
        BENCHMARK_SLIDEHASH!(list, lsx, slide_hash_lsx, test_cpu_features.loongarch.has_lsx);
        #[cfg(feature = "loongarch_lasx")]
        BENCHMARK_SLIDEHASH!(list, lasx, slide_hash_lasx, test_cpu_features.loongarch.has_lasx);
    }
}
