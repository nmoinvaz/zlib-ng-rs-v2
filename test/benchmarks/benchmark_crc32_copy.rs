/* benchmark_crc32_copy.rs -- benchmark for crc32 implementations with copying
 * Copyright (C) 2025 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use crate::{Benchmark, Fixture, State};
use std::ffi::c_int;
use std::hint::black_box;
#[cfg(feature = "hash_baseline")]
use std::ptr::copy_nonoverlapping;
use z::arch_functions::*;
use z::zutil::{zng_alloc_aligned, zng_free_aligned};

// Hash copy functions are used on strm->next_in buffers, we process
// 512-32k sizes (x2 for initial fill) at a time if enough data is available.
const BUFSIZE: usize = 65536 + 64;
// Byte offset of dstbuf from testdata within a 4 KB page. A load waits on any recent store whose
// address matches in the low 12 bits, so a small offset makes the copy stall (4K aliasing).
const DST_OFFSET: usize = 2048;

unsafe extern "C" {
    fn rand() -> c_int;
}

struct crc32_copy {
    testdata: *mut u32,
    dstbuf: *mut u8,
    dstalloc: *mut u8,
}

impl Fixture for crc32_copy {
    unsafe fn new(state: &State) -> Self {
        let testdata = zng_alloc_aligned(BUFSIZE as _, 64) as *mut u32;
        let dstalloc = zng_alloc_aligned((BUFSIZE + 4096) as _, 64) as *mut u8;
        if testdata.is_null() || dstalloc.is_null() {
            state.skip_with_error("malloc failed");
            return crc32_copy { testdata, dstbuf: dstalloc, dstalloc };
        }
        let dstbuf = dstalloc.add((testdata as usize + DST_OFFSET).wrapping_sub(dstalloc as usize) & 4095);

        for i in 0..BUFSIZE / size_of::<u32>() {
            *testdata.add(i) = rand() as u32;
        }
        crc32_copy { testdata, dstbuf, dstalloc }
    }

    unsafe fn tear_down(&mut self, _: &State) {
        zng_free_aligned(self.testdata as _);
        zng_free_aligned(self.dstalloc as _);
    }
}

impl crc32_copy {
    // Benchmark CRC32_copy, with rolling buffer misalignment for consistent results
    unsafe fn bench(&mut self, state: &mut State, crc32_copy: crc32_copy_func, DO_ALIGNED: c_int) {
        let mut misalign: usize = 0;
        let mut hash: u32 = 0;
        let len = state.range() as usize;

        state.iterate(|| {
            hash = crc32_copy(hash, self.dstbuf.add(misalign), (self.testdata as *const u8).add(misalign), len);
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

// Misaligned
macro_rules! BENCHMARK_CRC32_COPY_MISALIGNED {
    ($list:expr, $name:ident, $copyfunc:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, crc32_copy, $name, "", ($copyfunc, 0), $support_flag != 0, vec![32, 512, 8 << 10, 32 << 10, 64 << 10])
    };
}

// Aligned
macro_rules! BENCHMARK_CRC32_COPY_ALIGNED {
    ($list:expr, $name:ident, $copyfunc:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, crc32_copy, $name, "_aligned", ($copyfunc, 1), $support_flag != 0, vec![32, 512, 8 << 10, 32 << 10, 64 << 10])
    };
}

// CRC32 + memcpy benchmarks for reference
#[cfg(feature = "hash_baseline")]
macro_rules! BENCHMARK_CRC32_MEMCPY_MISALIGNED {
    ($list:expr, $name:ident, $hashfunc:expr, $support_flag:expr) => {{
        unsafe fn copy(init_sum: u32, dst: *mut u8, buf: *const u8, len: usize) -> u32 {
            copy_nonoverlapping(buf, dst, len);
            $hashfunc(init_sum, buf, len)
        }
        BENCHMARK_F!($list, crc32_copy, $name, "_memcpy", (copy, 0), $support_flag != 0, vec![32, 512, 8 << 10, 32 << 10, 64 << 10])
    }};
}

#[cfg(feature = "hash_baseline")]
macro_rules! BENCHMARK_CRC32_MEMCPY_ALIGNED {
    ($list:expr, $name:ident, $hashfunc:expr, $support_flag:expr) => {{
        unsafe fn copy(init_sum: u32, dst: *mut u8, buf: *const u8, len: usize) -> u32 {
            copy_nonoverlapping(buf, dst, len);
            $hashfunc(init_sum, buf, len)
        }
        BENCHMARK_F!($list, crc32_copy, $name, "_memcpy_aligned", (copy, 1), $support_flag != 0, vec![32, 512, 8 << 10, 32 << 10, 64 << 10])
    }};
}

// Queue both misaligned and aligned for each benchmark
macro_rules! BENCHMARK_CRC32_COPY_ONLY {
    ($list:expr, $name:ident, $copyfunc:expr, $support_flag:expr) => {
        BENCHMARK_CRC32_COPY_MISALIGNED!($list, $name, $copyfunc, $support_flag);
        BENCHMARK_CRC32_COPY_ALIGNED!($list, $name, $copyfunc, $support_flag);
    };
}

// Optionally also benchmark using memcpy with normal hash function for baseline
#[cfg(feature = "hash_baseline")]
macro_rules! BENCHMARK_CRC32_COPY {
    ($list:expr, $name:ident, $hashfunc:expr, $copyfunc:expr, $support_flag:expr) => {
        BENCHMARK_CRC32_COPY_MISALIGNED!($list, $name, $copyfunc, $support_flag);
        BENCHMARK_CRC32_COPY_ALIGNED!($list, $name, $copyfunc, $support_flag);
        BENCHMARK_CRC32_MEMCPY_MISALIGNED!($list, $name, $copyfunc, $support_flag);
        BENCHMARK_CRC32_MEMCPY_ALIGNED!($list, $name, $copyfunc, $support_flag);
    };
}
#[cfg(not(feature = "hash_baseline"))]
macro_rules! BENCHMARK_CRC32_COPY {
    ($list:expr, $name:ident, $hashfunc:expr, $copyfunc:expr, $support_flag:expr) => {
        BENCHMARK_CRC32_COPY_ONLY!($list, $name, $copyfunc, $support_flag);
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    // Base test
    if CRC32_BRAID_FALLBACK {
        BENCHMARK_CRC32_COPY!(list, braid, crc32_braid, crc32_copy_braid, 1);
    }
    #[cfg(not(feature = "without_chorba"))]
    if CRC32_CHORBA_FALLBACK {
        BENCHMARK_CRC32_COPY!(list, chorba, crc32_chorba, crc32_copy_chorba, 1);
    }

    // Native
    #[cfg(feature = "disable_runtime_cpu_detection")]
    BENCHMARK_CRC32_COPY!(list, native, z::arch_functions::native.crc32, z::arch_functions::native.crc32_copy, 1);

    // Optimized functions
    #[cfg(not(feature = "disable_runtime_cpu_detection"))]
    {
        #[cfg(feature = "x86_sse2")]
        BENCHMARK_CRC32_COPY!(list, chorba_sse2, crc32_chorba_sse2, crc32_copy_chorba_sse2, (CRC32_CHORBA_SSE_FALLBACK && test_cpu_features.x86.has_sse2 != 0) as i32);
        #[cfg(feature = "x86_sse41")]
        BENCHMARK_CRC32_COPY!(list, chorba_sse41, crc32_chorba_sse41, crc32_copy_chorba_sse41, (CRC32_CHORBA_SSE_FALLBACK && test_cpu_features.x86.has_sse41 != 0) as i32);
        #[cfg(feature = "arm_crc32")]
        BENCHMARK_CRC32_COPY!(list, armv8, crc32_armv8, crc32_copy_armv8, test_cpu_features.arm.has_crc32);
        #[cfg(feature = "arm_pmull_eor3")]
        BENCHMARK_CRC32_COPY!(list, armv8_pmull_eor3, crc32_armv8_pmull_eor3, crc32_copy_armv8_pmull_eor3, (test_cpu_features.arm.has_crc32 != 0 && test_cpu_features.arm.has_pmull != 0 && test_cpu_features.arm.has_eor3 != 0) as i32);
        #[cfg(feature = "loongarch_crc")]
        BENCHMARK_CRC32_COPY!(list, loongarch64, crc32_loongarch64, crc32_copy_loongarch64, test_cpu_features.loongarch.has_crc);
        #[cfg(feature = "power8_vsx_crc32")]
        BENCHMARK_CRC32_COPY!(list, power8, crc32_power8, crc32_copy_power8, test_cpu_features.power.has_arch_2_07);
        #[cfg(feature = "riscv_crc32_zbc")]
        BENCHMARK_CRC32_COPY!(list, riscv, crc32_riscv, crc32_copy_riscv64_zbc, test_cpu_features.riscv.has_zbc);
        #[cfg(feature = "s390_vx")]
        BENCHMARK_CRC32_COPY!(list, vx, crc32_s390_vx, crc32_copy_s390_vx, test_cpu_features.s390.has_vx);
        #[cfg(feature = "x86_pclmulqdq_crc")]
        BENCHMARK_CRC32_COPY!(list, pclmulqdq, crc32_pclmulqdq, crc32_copy_pclmulqdq, test_cpu_features.x86.has_pclmulqdq);
        #[cfg(feature = "x86_vpclmulqdq_avx2")]
        BENCHMARK_CRC32_COPY!(list, vpclmulqdq_avx2, crc32_vpclmulqdq_avx2, crc32_copy_vpclmulqdq_avx2, (test_cpu_features.x86.has_pclmulqdq != 0 && test_cpu_features.x86.has_avx2 != 0 && test_cpu_features.x86.has_vpclmulqdq != 0) as i32);
        #[cfg(feature = "x86_vpclmulqdq_avx512")]
        BENCHMARK_CRC32_COPY!(list, vpclmulqdq_avx512, crc32_vpclmulqdq_avx512, crc32_copy_vpclmulqdq_avx512, (test_cpu_features.x86.has_pclmulqdq != 0 && test_cpu_features.x86.has_avx512_common != 0 && test_cpu_features.x86.has_vpclmulqdq != 0) as i32);
    }
}
