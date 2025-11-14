/* benchmark_crc32_fold_copy.rs -- benchmark for crc32 implementations doing folded copying
 * Copyright (C) 2025 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use crate::{Benchmark, Fixture, State};
use std::ffi::{c_int, c_void};
use std::hint::black_box;
use std::ptr::copy_nonoverlapping;
use z::arch_functions::*;
use z::crc32::crc32_fold;

const BUFSIZE: usize = 32768 + 16 + 16;

unsafe extern "C" {
    fn rand() -> c_int;
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

#[repr(align(16))]
struct aligned16<T>(T);

// We have no function that gives us direct access to these, so we have a local implementation for benchmarks
unsafe fn crc32_fold_copy_braid(crc: *mut crc32_fold, dst: *mut u8, src: *const u8, len: usize) {
    (*crc).value = crc32_braid((*crc).value, src, len);
    copy_nonoverlapping(src, dst, len);
}
#[cfg(not(feature = "without_chorba"))]
unsafe fn crc32_fold_copy_chorba(crc: *mut crc32_fold, dst: *mut u8, src: *const u8, len: usize) {
    (*crc).value = crc32_chorba((*crc).value, src, len);
    copy_nonoverlapping(src, dst, len);
}
#[cfg(feature = "x86_sse2")]
unsafe fn crc32_fold_copy_chorba_sse2(crc: *mut crc32_fold, dst: *mut u8, src: *const u8, len: usize) {
    (*crc).value = crc32_chorba_sse2((*crc).value, src, len);
    copy_nonoverlapping(src, dst, len);
}
#[cfg(feature = "x86_sse41")]
unsafe fn crc32_fold_copy_chorba_sse41(crc: *mut crc32_fold, dst: *mut u8, src: *const u8, len: usize) {
    (*crc).value = crc32_chorba_sse41((*crc).value, src, len);
    copy_nonoverlapping(src, dst, len);
}

struct crc32_fc {
    testdata: *mut u32,
    dstbuf: *mut u8,
    crc: u32,
}

impl Fixture for crc32_fc {
    unsafe fn new(state: &State) -> Self {
        let testdata = malloc(BUFSIZE) as *mut u32;
        let dstbuf = malloc(BUFSIZE) as *mut u8;
        assert!(!testdata.is_null() && !dstbuf.is_null());

        for i in 0..BUFSIZE / size_of::<u32>() {
            *testdata.add(i) = rand() as u32;
        }
        crc32_fc { testdata, dstbuf, crc: 0 }
    }

    unsafe fn tear_down(&mut self, state: &State) {
        free(self.testdata as _);
        free(self.dstbuf as _);
    }
}

impl crc32_fc {
    unsafe fn bench(&mut self, state: &mut State, (fold_reset, fold_copy, fold_final): (crc32_fold_reset_func, crc32_fold_copy_func, crc32_fold_final_func)) {
        let mut crc_st: aligned16<crc32_fold> = std::mem::zeroed();
        let mut misalign: usize = 0;
        // Prepare an initial crc state
        fold_reset(&mut crc_st.0);
        self.crc = 0;

        // Benchmark the CRC32 fold copy operation
        let len = state.range() as usize;
        state.iterate(|| {
            fold_copy(&mut crc_st.0, self.dstbuf.add(misalign), (self.testdata as *const u8).add(misalign), len);
            misalign += 1;
            if misalign > 14 {
                misalign = 0;
            }
        });

        // Finalize the CRC32 calculation
        self.crc = fold_final(&mut crc_st.0);

        // Prevent the result from being optimized away
        black_box(self.crc);
    }
}

macro_rules! BENCHMARK_CRC32_FOLD {
    ($list:expr, $name:ident, $resfunc:expr, $copyfunc:expr, $finfunc:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, crc32_fc, $name, ($resfunc, $copyfunc, $finfunc), $support_flag != 0, vec![16, 48, 192, 512, 4 << 10, 16 << 10, 32 << 10])
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    // Generic
    BENCHMARK_CRC32_FOLD!(list, braid_c, crc32_fold_reset_c, crc32_fold_copy_braid, crc32_fold_final_c, 1);

    // Native
    #[cfg(feature = "disable_runtime_cpu_detection")]
    BENCHMARK_CRC32_FOLD!(list, native, z::arch_functions::native.crc32_fold_reset, z::arch_functions::native.crc32_fold_copy, z::arch_functions::native.crc32_fold_final, 1);

    // Optimized functions
    #[cfg(not(feature = "disable_runtime_cpu_detection"))]
    {
        #[cfg(not(feature = "without_chorba"))]
        BENCHMARK_CRC32_FOLD!(list, chorba_c, crc32_fold_reset_c, crc32_fold_copy_chorba, crc32_fold_final_c, 1);
        #[cfg(feature = "arm_crc32")]
        BENCHMARK_CRC32_FOLD!(list, armv8, crc32_fold_reset_c, crc32_fold_copy_armv8, crc32_fold_final_c, test_cpu_features.arm.has_crc32);
        #[cfg(feature = "x86_sse2")]
        BENCHMARK_CRC32_FOLD!(list, chorba_sse2, crc32_fold_reset_c, crc32_fold_copy_chorba_sse2, crc32_fold_final_c, test_cpu_features.x86.has_sse2);
        #[cfg(feature = "x86_sse41")]
        BENCHMARK_CRC32_FOLD!(list, chorba_sse41, crc32_fold_reset_c, crc32_fold_copy_chorba_sse41, crc32_fold_final_c, test_cpu_features.x86.has_sse41);
        #[cfg(feature = "x86_pclmulqdq_crc")]
        BENCHMARK_CRC32_FOLD!(list, pclmulqdq, crc32_fold_pclmulqdq_reset, crc32_fold_pclmulqdq_copy, crc32_fold_pclmulqdq_final, test_cpu_features.x86.has_pclmulqdq);
        #[cfg(feature = "x86_vpclmulqdq_crc")]
        BENCHMARK_CRC32_FOLD!(list, vpclmulqdq, crc32_fold_pclmulqdq_reset, crc32_fold_vpclmulqdq_copy, crc32_fold_pclmulqdq_final, (test_cpu_features.x86.has_pclmulqdq != 0 && test_cpu_features.x86.has_avx512_common != 0 && test_cpu_features.x86.has_vpclmulqdq != 0) as i32);
        #[cfg(feature = "loongarch_crc")]
        BENCHMARK_CRC32_FOLD!(list, loongarch64, crc32_fold_reset_c, crc32_fold_copy_loongarch64, crc32_fold_final_c, test_cpu_features.loongarch.has_crc);
    }
}
