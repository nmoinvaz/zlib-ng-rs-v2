/* benchmark_adler32.rs -- benchmark adler32 variants
 * Copyright (C) 2022 Nathan Moinvaziri, Adam Stylinski
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use crate::{Benchmark, Fixture, State};
use std::ffi::c_int;
use std::hint::black_box;
use z::arch_functions::*;
use z::zutil::{zng_alloc_aligned, zng_free_aligned};

const BUFSIZE: usize = (4 * 1024 * 1024) + 64;

unsafe extern "C" {
    fn rand() -> c_int;
}

struct adler32 {
    testdata: *mut u32,
}

impl Fixture for adler32 {
    unsafe fn new(state: &State) -> Self {
        let testdata = zng_alloc_aligned(BUFSIZE as _, 64) as *mut u32;
        if testdata.is_null() {
            state.skip_with_error("malloc failed");
            return adler32 { testdata };
        }

        for i in 0..BUFSIZE / size_of::<u32>() {
            *testdata.add(i) = rand() as u32;
        }
        adler32 { testdata }
    }

    unsafe fn tear_down(&mut self, _: &State) {
        zng_free_aligned(self.testdata as _);
    }
}

impl adler32 {
    // Benchmark Adler32, with rolling buffer misalignment for consistent results
    unsafe fn bench(&mut self, state: &mut State, adler32: adler32_func, DO_ALIGNED: c_int) {
        let mut misalign: usize = 0;
        let mut hash: u32 = 0;
        let len = state.range() as usize;

        state.iterate(|| {
            hash = adler32(hash, (self.testdata as *const u8).add(misalign), len);
            if misalign >= 63 {
                misalign = 0;
            } else {
                misalign += if DO_ALIGNED != 0 { 16 } else { 1 };
            }

            // Prevent the result from being optimized away
            black_box(hash);
        });
    }
}

macro_rules! BENCHMARK_ADLER32_MISALIGNED {
    ($list:expr, $name:ident, $hashfunc:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, adler32, $name, "", ($hashfunc, 0), $support_flag != 0, vec![1, 8, 12, 16, 32, 64, 512, 4 << 10, 32 << 10, 256 << 10, 4096 << 10])
    };
}

// Aligned
macro_rules! BENCHMARK_ADLER32_ALIGNED {
    ($list:expr, $name:ident, $hashfunc:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, adler32, $name, "_aligned", ($hashfunc, 1), $support_flag != 0, vec![8, 12, 16, 32, 64, 512, 4 << 10, 32 << 10, 256 << 10, 4096 << 10])
    };
}

// Queue both misaligned and aligned for each benchmark
macro_rules! BENCHMARK_ADLER32 {
    ($list:expr, $name:ident, $hashfunc:expr, $support_flag:expr) => {
        BENCHMARK_ADLER32_MISALIGNED!($list, $name, $hashfunc, $support_flag);
        BENCHMARK_ADLER32_ALIGNED!($list, $name, $hashfunc, $support_flag);
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    if ADLER32_FALLBACK {
        BENCHMARK_ADLER32!(list, c, adler32_c, 1);
    }

    #[cfg(feature = "disable_runtime_cpu_detection")]
    BENCHMARK_ADLER32!(list, native, z::arch_functions::native.adler32, 1);
    #[cfg(not(feature = "disable_runtime_cpu_detection"))]
    {
        #[cfg(feature = "arm_neon")]
        BENCHMARK_ADLER32!(list, neon, adler32_neon, test_cpu_features.arm.has_neon);
        #[cfg(feature = "arm_neon_dotprod")]
        BENCHMARK_ADLER32!(list, neon_dotprod, adler32_neon_dotprod, (test_cpu_features.arm.has_neon != 0 && test_cpu_features.arm.has_dotprod != 0) as i32);

        #[cfg(feature = "mips_msa")]
        BENCHMARK_ADLER32!(list, msa, adler32_msa, test_cpu_features.mips.has_msa);
        #[cfg(feature = "ppc_vmx")]
        BENCHMARK_ADLER32!(list, vmx, adler32_vmx, test_cpu_features.power.has_altivec);
        #[cfg(feature = "power8_vsx")]
        BENCHMARK_ADLER32!(list, power8, adler32_power8, test_cpu_features.power.has_arch_2_07);

        #[cfg(feature = "riscv_rvv")]
        BENCHMARK_ADLER32!(list, rvv, adler32_rvv, test_cpu_features.riscv.has_rvv);

        #[cfg(feature = "x86_ssse3")]
        BENCHMARK_ADLER32!(list, ssse3, adler32_ssse3, test_cpu_features.x86.has_ssse3);
        #[cfg(feature = "x86_avx2")]
        BENCHMARK_ADLER32!(list, avx2, adler32_avx2, test_cpu_features.x86.has_avx2);
        #[cfg(feature = "x86_avx2vnni")]
        BENCHMARK_ADLER32!(list, avx2vnni, adler32_avx2_vnni, test_cpu_features.x86.has_avx2vnni);
        #[cfg(feature = "x86_avx512")]
        BENCHMARK_ADLER32!(list, avx512, adler32_avx512, test_cpu_features.x86.has_avx512_common);
        #[cfg(feature = "x86_avx512vnni")]
        BENCHMARK_ADLER32!(list, avx512_vnni, adler32_avx512_vnni, test_cpu_features.x86.has_avx512vnni);

        #[cfg(feature = "loongarch_lsx")]
        BENCHMARK_ADLER32!(list, lsx, adler32_lsx, test_cpu_features.loongarch.has_lsx);
        #[cfg(feature = "loongarch_lasx")]
        BENCHMARK_ADLER32!(list, lasx, adler32_lasx, test_cpu_features.loongarch.has_lasx);
    }
}
