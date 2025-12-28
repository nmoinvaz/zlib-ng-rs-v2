/* benchmark_crc32.rs -- benchmark crc32 variants
 * Copyright (C) 2022 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use crate::{Benchmark, Fixture, State};
use std::ffi::{c_int, c_uchar};
use std::hint::black_box;
use z::arch_functions::*;
use z::zutil_p::*;

const MAX_RANDOM_INTS: usize = 1024 * 1024;
const MAX_RANDOM_INTS_SIZE: usize = MAX_RANDOM_INTS * size_of::<u32>();

unsafe extern "C" {
    fn rand() -> c_int;
}

struct crc32 {
    random_ints: *mut u32,
}

impl Fixture for crc32 {
    unsafe fn new(_: &State) -> Self {
        let random_ints = zng_alloc(MAX_RANDOM_INTS_SIZE) as *mut u32;
        assert!(!random_ints.is_null());

        for i in 0..MAX_RANDOM_INTS {
            *random_ints.add(i) = rand() as u32;
        }
        crc32 { random_ints }
    }

    unsafe fn tear_down(&mut self, _: &State) {
        zng_free(self.random_ints as _);
    }
}

impl crc32 {
    unsafe fn bench(&mut self, state: &mut State, crc32: crc32_func) {
        let mut hash: u32 = 0;
        let len = state.range() as usize;

        state.iterate(|| hash = crc32(hash, self.random_ints as *const c_uchar, len));

        black_box(hash);
    }
}

macro_rules! BENCHMARK_CRC32 {
    ($list:expr, $name:ident, $fptr:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, crc32, $name, $fptr, $support_flag != 0, vec![1, 8, 12, 16, 32, 64, 512, 4 << 10, 32 << 10, 256 << 10, 4096 << 10])
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    BENCHMARK_CRC32!(list, braid, crc32_braid, 1);

    #[cfg(feature = "disable_runtime_cpu_detection")]
    BENCHMARK_CRC32!(list, native, z::arch_functions::native.crc32, 1);
    #[cfg(not(feature = "disable_runtime_cpu_detection"))]
    {
        #[cfg(not(feature = "without_chorba"))]
        BENCHMARK_CRC32!(list, chorba_c, crc32_chorba, 1);
        #[cfg(feature = "x86_sse2")]
        BENCHMARK_CRC32!(list, chorba_sse2, crc32_chorba_sse2, test_cpu_features.x86.has_sse2);
        #[cfg(feature = "x86_sse41")]
        BENCHMARK_CRC32!(list, chorba_sse41, crc32_chorba_sse41, test_cpu_features.x86.has_sse41);
        #[cfg(feature = "arm_crc32")]
        BENCHMARK_CRC32!(list, armv8, crc32_armv8, test_cpu_features.arm.has_crc32);
        #[cfg(feature = "arm_pmull_eor3")]
        BENCHMARK_CRC32!(list, armv8_pmull_eor3, crc32_armv8_pmull_eor3, (test_cpu_features.arm.has_crc32 != 0 && test_cpu_features.arm.has_pmull != 0 && test_cpu_features.arm.has_eor3 != 0) as i32);
        #[cfg(feature = "riscv_crc32_zbc")]
        BENCHMARK_CRC32!(list, riscv, crc32_riscv64_zbc, test_cpu_features.riscv.has_zbc);
        #[cfg(feature = "power8_vsx_crc32")]
        BENCHMARK_CRC32!(list, power8, crc32_power8, test_cpu_features.power.has_arch_2_07);
        #[cfg(feature = "s390_crc32_vx")]
        BENCHMARK_CRC32!(list, vx, crc32_s390_vx, test_cpu_features.s390.has_vx);
        /* CRC32 fold does a memory copy while hashing */
        #[cfg(feature = "x86_pclmulqdq_crc")]
        BENCHMARK_CRC32!(list, pclmulqdq, crc32_pclmulqdq, test_cpu_features.x86.has_pclmulqdq);
        /* CRC32 fold does a memory copy while hashing */
        #[cfg(feature = "x86_vpclmulqdq_crc")]
        BENCHMARK_CRC32!(list, vpclmulqdq, crc32_vpclmulqdq, (test_cpu_features.x86.has_pclmulqdq != 0 && test_cpu_features.x86.has_avx512_common != 0 && test_cpu_features.x86.has_vpclmulqdq != 0) as i32);
        #[cfg(feature = "loongarch_crc")]
        BENCHMARK_CRC32!(list, loongarch64, crc32_loongarch64, test_cpu_features.loongarch.has_crc);
    }
}
