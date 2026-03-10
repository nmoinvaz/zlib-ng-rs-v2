/* benchmark_crc32.rs -- benchmark crc32 variants
 * Copyright (C) 2022 Nathan Moinvaziri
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

struct crc32 {
    testdata: *mut u32,
}

impl Fixture for crc32 {
    unsafe fn new(state: &State) -> Self {
        let testdata = zng_alloc_aligned(BUFSIZE as _, 64) as *mut u32;
        if testdata.is_null() {
            state.skip_with_error("malloc failed");
            return crc32 { testdata };
        }

        for i in 0..BUFSIZE / size_of::<u32>() {
            *testdata.add(i) = rand() as u32;
        }
        crc32 { testdata }
    }

    unsafe fn tear_down(&mut self, _: &State) {
        zng_free_aligned(self.testdata as _);
    }
}

impl crc32 {
    // Benchmark CRC32, with rolling buffer misalignment for consistent results
    unsafe fn bench(&mut self, state: &mut State, crc32: crc32_func, DO_ALIGNED: c_int) {
        let mut misalign: usize = 0;
        let mut hash: u32 = 0;
        let len = state.range() as usize;

        state.iterate(|| {
            hash = crc32(hash, (self.testdata as *const u8).add(misalign), len);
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

macro_rules! BENCHMARK_CRC32_MISALIGNED {
    ($list:expr, $name:ident, $hashfunc:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, crc32, $name, "", ($hashfunc, 0), $support_flag != 0, vec![1, 8, 12, 16, 32, 64, 512, 4 << 10, 32 << 10, 256 << 10, 4096 << 10])
    };
}

// Aligned
macro_rules! BENCHMARK_CRC32_ALIGNED {
    ($list:expr, $name:ident, $hashfunc:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, crc32, $name, "_aligned", ($hashfunc, 1), $support_flag != 0, vec![8, 12, 16, 32, 64, 512, 4 << 10, 32 << 10, 256 << 10, 4096 << 10])
    };
}

// Queue both misaligned and aligned for each benchmark
macro_rules! BENCHMARK_CRC32 {
    ($list:expr, $name:ident, $hashfunc:expr, $support_flag:expr) => {
        BENCHMARK_CRC32_MISALIGNED!($list, $name, $hashfunc, $support_flag);
        BENCHMARK_CRC32_ALIGNED!($list, $name, $hashfunc, $support_flag);
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    if CRC32_BRAID_FALLBACK {
        BENCHMARK_CRC32!(list, braid, crc32_braid, 1);
    }
    #[cfg(not(feature = "without_chorba"))]
    if CRC32_CHORBA_FALLBACK {
        BENCHMARK_CRC32!(list, chorba_c, crc32_chorba, 1);
    }

    #[cfg(feature = "disable_runtime_cpu_detection")]
    BENCHMARK_CRC32!(list, native, z::arch_functions::native.crc32, 1);
    #[cfg(not(feature = "disable_runtime_cpu_detection"))]
    {
        #[cfg(all(feature = "x86_sse2", not(feature = "without_chorba")))]
        BENCHMARK_CRC32!(list, chorba_sse2, crc32_chorba_sse2, (CRC32_CHORBA_FALLBACK && test_cpu_features.x86.has_sse2 != 0) as i32);
        #[cfg(all(feature = "x86_sse41", not(feature = "without_chorba")))]
        BENCHMARK_CRC32!(list, chorba_sse41, crc32_chorba_sse41, (CRC32_CHORBA_FALLBACK && test_cpu_features.x86.has_sse41 != 0) as i32);
        #[cfg(feature = "arm_crc32")]
        BENCHMARK_CRC32!(list, armv8, crc32_armv8, test_cpu_features.arm.has_crc32);
        #[cfg(feature = "arm_pmull_eor3")]
        BENCHMARK_CRC32!(list, armv8_pmull_eor3, crc32_armv8_pmull_eor3, (test_cpu_features.arm.has_crc32 != 0 && test_cpu_features.arm.has_pmull != 0 && test_cpu_features.arm.has_eor3 != 0) as i32);
        #[cfg(feature = "riscv_crc32_zbc")]
        BENCHMARK_CRC32!(list, riscv, crc32_riscv64_zbc, test_cpu_features.riscv.has_zbc);
        #[cfg(feature = "power8_vsx_crc32")]
        BENCHMARK_CRC32!(list, power8, crc32_power8, test_cpu_features.power.has_arch_2_07);
        #[cfg(feature = "s390_vx")]
        BENCHMARK_CRC32!(list, vx, crc32_s390_vx, test_cpu_features.s390.has_vx);
        #[cfg(feature = "x86_pclmulqdq_crc")]
        BENCHMARK_CRC32!(list, pclmulqdq, crc32_pclmulqdq, test_cpu_features.x86.has_pclmulqdq);
        #[cfg(feature = "x86_vpclmulqdq_avx2")]
        BENCHMARK_CRC32!(list, vpclmulqdq_avx2, crc32_vpclmulqdq_avx2, (test_cpu_features.x86.has_pclmulqdq != 0 && test_cpu_features.x86.has_avx2 != 0 && test_cpu_features.x86.has_vpclmulqdq != 0) as i32);
        #[cfg(feature = "x86_vpclmulqdq_avx512")]
        BENCHMARK_CRC32!(list, vpclmulqdq_avx512, crc32_vpclmulqdq_avx512, (test_cpu_features.x86.has_pclmulqdq != 0 && test_cpu_features.x86.has_avx512_common != 0 && test_cpu_features.x86.has_vpclmulqdq != 0) as i32);
        #[cfg(feature = "loongarch_crc")]
        BENCHMARK_CRC32!(list, loongarch64, crc32_loongarch64, test_cpu_features.loongarch.has_crc);
    }
}
