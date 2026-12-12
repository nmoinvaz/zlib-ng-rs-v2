/* benchmark_adler32_copy.rs -- benchmark adler32 (elided copy) variants
 * Copyright (C) 2022 Nathan Moinvaziri, Adam Stylinski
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

struct adler32_copy {
    testdata: *mut u32,
    dstbuf: *mut u8,
    dstalloc: *mut u8,
}

impl Fixture for adler32_copy {
    unsafe fn new(state: &State) -> Self {
        let testdata = zng_alloc_aligned(BUFSIZE as _, 64) as *mut u32;
        let dstalloc = zng_alloc_aligned((BUFSIZE + 4096) as _, 64) as *mut u8;
        if testdata.is_null() || dstalloc.is_null() {
            state.skip_with_error("malloc failed");
            return adler32_copy { testdata, dstbuf: dstalloc, dstalloc };
        }
        let dstbuf = dstalloc.add((testdata as usize + DST_OFFSET).wrapping_sub(dstalloc as usize) & 4095);

        for i in 0..BUFSIZE / size_of::<u32>() {
            *testdata.add(i) = rand() as u32;
        }
        adler32_copy { testdata, dstbuf, dstalloc }
    }

    unsafe fn tear_down(&mut self, _: &State) {
        zng_free_aligned(self.testdata as _);
        zng_free_aligned(self.dstalloc as _);
    }
}

impl adler32_copy {
    // Benchmark Adler32_copy, with rolling buffer misalignment for consistent results
    unsafe fn bench(&mut self, state: &mut State, adler32_copy: adler32_copy_func, DO_ALIGNED: c_int) {
        let mut misalign: usize = 0;
        let mut hash: u32 = 0;
        let len = state.range() as usize;

        state.iterate(|| {
            hash = adler32_copy(hash, self.dstbuf.add(misalign), (self.testdata as *const u8).add(misalign), len);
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
macro_rules! BENCHMARK_ADLER32_COPY_MISALIGNED {
    ($list:expr, $name:ident, $copyfunc:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, adler32_copy, $name, "", ($copyfunc, 0), $support_flag != 0, vec![32, 512, 8 << 10, 32 << 10, 64 << 10])
    };
}

// Aligned
macro_rules! BENCHMARK_ADLER32_COPY_ALIGNED {
    ($list:expr, $name:ident, $copyfunc:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, adler32_copy, $name, "_aligned", ($copyfunc, 1), $support_flag != 0, vec![32, 512, 8 << 10, 32 << 10, 64 << 10])
    };
}

// Adler32 + memcpy benchmarks for reference
#[cfg(feature = "hash_baseline")]
macro_rules! BENCHMARK_ADLER32_MEMCPY_MISALIGNED {
    ($list:expr, $name:ident, $hashfunc:expr, $support_flag:expr) => {{
        unsafe fn copy(init_sum: u32, dst: *mut u8, buf: *const u8, len: usize) -> u32 {
            copy_nonoverlapping(buf, dst, len);
            $hashfunc(init_sum, buf, len)
        }
        BENCHMARK_F!($list, adler32_copy, $name, "_memcpy", (copy, 0), $support_flag != 0, vec![32, 512, 8 << 10, 32 << 10, 64 << 10])
    }};
}

#[cfg(feature = "hash_baseline")]
macro_rules! BENCHMARK_ADLER32_MEMCPY_ALIGNED {
    ($list:expr, $name:ident, $hashfunc:expr, $support_flag:expr) => {{
        unsafe fn copy(init_sum: u32, dst: *mut u8, buf: *const u8, len: usize) -> u32 {
            copy_nonoverlapping(buf, dst, len);
            $hashfunc(init_sum, buf, len)
        }
        BENCHMARK_F!($list, adler32_copy, $name, "_memcpy_aligned", (copy, 1), $support_flag != 0, vec![32, 512, 8 << 10, 32 << 10, 64 << 10])
    }};
}

// Queue both misaligned and aligned for each benchmark
macro_rules! BENCHMARK_ADLER32_COPY_ONLY {
    ($list:expr, $name:ident, $copyfunc:expr, $support_flag:expr) => {
        BENCHMARK_ADLER32_COPY_MISALIGNED!($list, $name, $copyfunc, $support_flag);
        BENCHMARK_ADLER32_COPY_ALIGNED!($list, $name, $copyfunc, $support_flag);
    };
}

// Optionally also benchmark using memcpy with normal hash function for baseline
#[cfg(feature = "hash_baseline")]
macro_rules! BENCHMARK_ADLER32_COPY {
    ($list:expr, $name:ident, $hashfunc:expr, $copyfunc:expr, $support_flag:expr) => {
        BENCHMARK_ADLER32_COPY_MISALIGNED!($list, $name, $copyfunc, $support_flag);
        BENCHMARK_ADLER32_COPY_ALIGNED!($list, $name, $copyfunc, $support_flag);
        BENCHMARK_ADLER32_MEMCPY_MISALIGNED!($list, $name, $copyfunc, $support_flag);
        BENCHMARK_ADLER32_MEMCPY_ALIGNED!($list, $name, $copyfunc, $support_flag);
    };
}
#[cfg(not(feature = "hash_baseline"))]
macro_rules! BENCHMARK_ADLER32_COPY {
    ($list:expr, $name:ident, $hashfunc:expr, $copyfunc:expr, $support_flag:expr) => {
        BENCHMARK_ADLER32_COPY_ONLY!($list, $name, $copyfunc, $support_flag);
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    if ADLER32_FALLBACK {
        BENCHMARK_ADLER32_COPY!(list, c, adler32_c, adler32_copy_c, 1);
    }

    #[cfg(feature = "disable_runtime_cpu_detection")]
    BENCHMARK_ADLER32_COPY!(list, native, z::arch_functions::native.adler32, z::arch_functions::native.adler32_copy, 1);
    #[cfg(not(feature = "disable_runtime_cpu_detection"))]
    {
        #[cfg(feature = "arm_neon")]
        BENCHMARK_ADLER32_COPY!(list, neon, adler32_neon, adler32_copy_neon, test_cpu_features.arm.has_neon);
        #[cfg(feature = "arm_neon_dotprod")]
        BENCHMARK_ADLER32_COPY!(list, neon_dotprod, adler32_neon_dotprod, adler32_copy_neon_dotprod, (test_cpu_features.arm.has_neon != 0 && test_cpu_features.arm.has_dotprod != 0) as i32);

        #[cfg(feature = "mips_msa")]
        BENCHMARK_ADLER32_COPY!(list, msa, adler32_msa, adler32_copy_msa, test_cpu_features.mips.has_msa);
        #[cfg(feature = "ppc_vmx")]
        BENCHMARK_ADLER32_COPY!(list, vmx, adler32_vmx, adler32_copy_vmx, test_cpu_features.power.has_altivec);
        #[cfg(feature = "power8_vsx")]
        BENCHMARK_ADLER32_COPY!(list, power8, adler32_power8, adler32_copy_power8, test_cpu_features.power.has_arch_2_07);

        #[cfg(feature = "riscv_rvv")]
        BENCHMARK_ADLER32_COPY!(list, rvv, adler32_rvv, adler32_copy_rvv, test_cpu_features.riscv.has_rvv);

        #[cfg(feature = "x86_ssse3")]
        BENCHMARK_ADLER32_COPY!(list, ssse3, adler32_ssse3, adler32_copy_ssse3, test_cpu_features.x86.has_ssse3);
        // There is no adler32_sse42, so only test the copy variant
        #[cfg(feature = "x86_sse42")]
        BENCHMARK_ADLER32_COPY_ONLY!(list, sse42, adler32_copy_sse42, test_cpu_features.x86.has_sse42);
        #[cfg(feature = "x86_avx2")]
        BENCHMARK_ADLER32_COPY!(list, avx2, adler32_avx, adler32_copy_avx2, test_cpu_features.x86.has_avx2);
        /*
        #[cfg(feature = "x86_avx2vnni")]
        BENCHMARK_ADLER32_COPY!(list, avx2vnni, adler32_avx2_vnni, adler32_copy_avx2_vnni, test_cpu_features.x86.has_avx2vnni);
        */
        #[cfg(feature = "x86_avx512")]
        BENCHMARK_ADLER32_COPY!(list, avx512, adler32_avx512, adler32_copy_avx512, test_cpu_features.x86.has_avx512_common);
        #[cfg(feature = "x86_avx512vnni")]
        BENCHMARK_ADLER32_COPY!(list, avx512_vnni, adler32_avx512_vnni, adler32_copy_avx512_vnni, test_cpu_features.x86.has_avx512vnni);

        #[cfg(feature = "loongarch_lsx")]
        BENCHMARK_ADLER32_COPY!(list, lsx, adler32_lsx, adler32_copy_lsx, test_cpu_features.loongarch.has_lsx);
        #[cfg(feature = "loongarch_lasx")]
        BENCHMARK_ADLER32_COPY!(list, lasx, adler32_lasx, adler32_copy_lasx, test_cpu_features.loongarch.has_lasx);
    }
}
