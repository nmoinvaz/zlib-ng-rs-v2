/* benchmark_compare256.rs -- benchmark compare256 variants
 * Copyright (C) 2022 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use crate::{Benchmark, Fixture, State};
use std::ffi::c_void;
use std::hint::black_box;
use z::arch_functions::*;
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use z::compare256_p::*;
#[allow(unused_imports)]
use z::zbuild::*;

const MAX_COMPARE_SIZE: usize = 256 + 64;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

struct compare256 {
    str1: *mut u8,
    str2: *mut u8,
}

impl Fixture for compare256 {
    unsafe fn new(state: &State) -> Self {
        let str1 = malloc(MAX_COMPARE_SIZE) as *mut u8;
        let str2 = malloc(MAX_COMPARE_SIZE) as *mut u8;
        if str1.is_null() || str2.is_null() {
            state.skip_with_error("malloc failed");
            return compare256 { str1, str2 };
        }

        str1.write_bytes(b'a', MAX_COMPARE_SIZE);
        str2.write_bytes(b'a', MAX_COMPARE_SIZE);
        compare256 { str1, str2 }
    }

    unsafe fn tear_down(&mut self, _: &State) {
        free(self.str1 as _);
        free(self.str2 as _);
    }
}

impl compare256 {
    // Benchmark compare256, with rolling buffer misalignment for consistent results
    unsafe fn bench(&mut self, state: &mut State, compare256: compare256_func) {
        let mut misalign: usize = 0;
        let match_len: i32 = state.range() as i32 - 1;
        let mut len: u32 = 0;

        state.iterate(|| {
            *self.str2.add(match_len as usize + misalign) = 0;   // Set new match limit

            len = compare256(self.str1.add(misalign), self.str2.add(misalign));

            *self.str2.add(match_len as usize + misalign) = b'a'; // Reset match limit

            if misalign >= 63 {
                misalign = 0;
            } else {
                misalign += 1;
            }

            // Prevent the result from being optimized away
            black_box(len);
        });
    }
}

macro_rules! BENCHMARK_COMPARE256 {
    ($list:expr, $name:ident, $comparefunc:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, compare256, $name, $comparefunc, $support_flag != 0, vec![1, 10, 40, 80, 100, 175, 256])
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    #[cfg(feature = "disable_runtime_cpu_detection")]
    BENCHMARK_COMPARE256!(list, native, z::arch_functions::native.compare256, 1);
    #[cfg(not(feature = "disable_runtime_cpu_detection"))]
    {
        BENCHMARK_COMPARE256!(list, _8, compare256_8, 1);
        BENCHMARK_COMPARE256!(list, _16, compare256_16, 1);
        #[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
        BENCHMARK_COMPARE256!(list, _32, compare256_32, 1);
        #[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_pointer_width = "64")))]
        BENCHMARK_COMPARE256!(list, _64, compare256_64, 1);
        #[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
        BENCHMARK_COMPARE256!(list, sse2, compare256_sse2, test_cpu_features.x86.has_sse2);
        #[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
        BENCHMARK_COMPARE256!(list, avx2, compare256_avx2, test_cpu_features.x86.has_avx2);
        #[cfg(all(feature = "x86_avx512", any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_pointer_width = "64"))))]
        BENCHMARK_COMPARE256!(list, avx512, compare256_avx512, test_cpu_features.x86.has_avx512_common);
        #[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
        BENCHMARK_COMPARE256!(list, neon, compare256_neon, test_cpu_features.arm.has_neon);
        #[cfg(feature = "power9")]
        BENCHMARK_COMPARE256!(list, power9, compare256_power9, test_cpu_features.power.has_arch_3_00);
        #[cfg(feature = "riscv_rvv")]
        BENCHMARK_COMPARE256!(list, rvv, compare256_rvv, test_cpu_features.riscv.has_rvv);
        #[cfg(all(feature = "loongarch_lsx", feature = "have_builtin_ctz"))]
        BENCHMARK_COMPARE256!(list, lsx, compare256_lsx, test_cpu_features.loongarch.has_lsx);
        #[cfg(all(feature = "loongarch_lasx", feature = "have_builtin_ctz"))]
        BENCHMARK_COMPARE256!(list, lasx, compare256_lasx, test_cpu_features.loongarch.has_lasx);
    }
}
