/* benchmark_crc32_copy.rs -- benchmark for crc32 implementations with copying
 * Copyright (C) 2025 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use crate::{Benchmark, Fixture, State};
use std::ffi::{c_int, c_void};
use std::hint::black_box;
use z::arch_functions::*;

const BUFSIZE: usize = 32768 + 16 + 16;

unsafe extern "C" {
    fn rand() -> c_int;
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

struct crc32_copy {
    testdata: *mut u32,
    dstbuf: *mut u8,
}

impl Fixture for crc32_copy {
    unsafe fn new(_: &State) -> Self {
        let testdata = malloc(BUFSIZE) as *mut u32;
        let dstbuf = malloc(BUFSIZE) as *mut u8;
        assert!(!testdata.is_null() && !dstbuf.is_null());

        for i in 0..BUFSIZE / size_of::<u32>() {
            *testdata.add(i) = rand() as u32;
        }
        crc32_copy { testdata, dstbuf }
    }

    unsafe fn tear_down(&mut self, _: &State) {
        free(self.testdata as _);
        free(self.dstbuf as _);
    }
}

impl crc32_copy {
    unsafe fn bench(&mut self, state: &mut State, crc32_copy: crc32_copy_func) {
        let mut misalign: usize = 0;
        let mut crc: u32 = 0;

        // Benchmark the CRC32 copy operation
        let len = state.range() as usize;
        state.iterate(|| {
            crc = crc32_copy(crc, self.dstbuf.add(misalign), (self.testdata as *const u8).add(misalign), len);
            misalign += 1;
            if misalign > 14 {
                misalign = 0;
            }
        });

        // Prevent the result from being optimized away
        black_box(crc);
    }
}

macro_rules! BENCHMARK_CRC32_COPY {
    ($list:expr, $name:ident, $copyfunc:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, crc32_copy, $name, $copyfunc, $support_flag != 0, vec![16, 48, 192, 512, 4 << 10, 16 << 10, 32 << 10])
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    // Base test
    BENCHMARK_CRC32_COPY!(list, braid, crc32_copy_braid, 1);

    // Native
    #[cfg(feature = "disable_runtime_cpu_detection")]
    BENCHMARK_CRC32_COPY!(list, native, z::arch_functions::native.crc32_copy, 1);

    // Optimized functions
    #[cfg(not(feature = "disable_runtime_cpu_detection"))]
    {
        #[cfg(not(feature = "without_chorba"))]
        BENCHMARK_CRC32_COPY!(list, chorba, crc32_copy_chorba, 1);
        #[cfg(feature = "x86_sse2")]
        BENCHMARK_CRC32_COPY!(list, chorba_sse2, crc32_copy_chorba_sse2, test_cpu_features.x86.has_sse2);
        #[cfg(feature = "x86_sse41")]
        BENCHMARK_CRC32_COPY!(list, chorba_sse41, crc32_copy_chorba_sse41, test_cpu_features.x86.has_sse41);
        #[cfg(feature = "arm_crc32")]
        BENCHMARK_CRC32_COPY!(list, armv8, crc32_copy_armv8, test_cpu_features.arm.has_crc32);
        #[cfg(feature = "arm_pmull_eor3")]
        BENCHMARK_CRC32_COPY!(list, armv8_pmull_eor3, crc32_copy_armv8_pmull_eor3, (test_cpu_features.arm.has_crc32 != 0 && test_cpu_features.arm.has_pmull != 0 && test_cpu_features.arm.has_eor3 != 0) as i32);
        #[cfg(feature = "loongarch_crc")]
        BENCHMARK_CRC32_COPY!(list, loongarch, crc32_copy_loongarch64, test_cpu_features.loongarch.has_crc);
        #[cfg(feature = "power8_vsx_crc32")]
        BENCHMARK_CRC32_COPY!(list, power8, crc32_copy_power8, test_cpu_features.power.has_arch_2_07);
        #[cfg(feature = "riscv_crc32_zbc")]
        BENCHMARK_CRC32_COPY!(list, riscv, crc32_copy_riscv64_zbc, test_cpu_features.riscv.has_zbc);
        #[cfg(feature = "s390_crc32_vx")]
        BENCHMARK_CRC32_COPY!(list, vx, crc32_copy_s390_vx, test_cpu_features.s390.has_vx);
        #[cfg(feature = "x86_pclmulqdq_crc")]
        BENCHMARK_CRC32_COPY!(list, pclmulqdq, crc32_copy_pclmulqdq, test_cpu_features.x86.has_pclmulqdq);
        #[cfg(feature = "x86_vpclmulqdq_crc")]
        BENCHMARK_CRC32_COPY!(list, vpclmulqdq, crc32_copy_vpclmulqdq, (test_cpu_features.x86.has_pclmulqdq != 0 && test_cpu_features.x86.has_avx512_common != 0 && test_cpu_features.x86.has_vpclmulqdq != 0) as i32);
    }
}
