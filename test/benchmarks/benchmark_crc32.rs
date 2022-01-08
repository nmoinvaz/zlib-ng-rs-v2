/* benchmark_crc32.rs -- benchmark crc32 variants
 * Copyright (C) 2022 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::{Benchmark, Fixture, State, range};
use std::ffi::{c_int, c_uchar};
use std::hint::black_box;
use z::cpu_features::*;
use z::zutil_p::*;

const MAX_RANDOM_INTS: usize = 1024 * 1024;
const MAX_RANDOM_INTS_SIZE: usize = MAX_RANDOM_INTS * size_of::<u32>();

type crc32_func = unsafe fn(crc32: u32, buf: *const c_uchar, len: u64) -> u32;

unsafe extern "C" {
    fn rand() -> c_int;
}

struct crc32 {
    random_ints: *mut u32,
}

impl Fixture for crc32 {
    unsafe fn new(state: &State) -> Self {
        let random_ints = zng_alloc(MAX_RANDOM_INTS_SIZE) as *mut u32;
        assert!(!random_ints.is_null());

        for i in 0..MAX_RANDOM_INTS {
            *random_ints.add(i) = rand() as u32;
        }
        crc32 { random_ints }
    }

    unsafe fn tear_down(&mut self, state: &State) {
        zng_free(self.random_ints as _);
    }
}

impl crc32 {
    unsafe fn bench(&mut self, state: &mut State, crc32: crc32_func) {
        let mut hash: u32 = 0;
        let len = state.range() as u64;

        state.iterate(|| hash = crc32(hash, self.random_ints as *const c_uchar, len));

        black_box(hash);
    }
}

macro_rules! BENCHMARK_CRC32 {
    ($list:expr, $name:ident, $fptr:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, crc32, $name, $fptr, $support_flag != 0, range(8, 1, MAX_RANDOM_INTS_SIZE as i64))
    };
}

/* CRC32 fold does a memory copy while hashing */
#[cfg(all(feature = "x86_pclmulqdq_crc", not(any(feature = "arm_acle_crc_hash", feature = "power8_vsx_crc32", feature = "s390_crc32_vx"))))]
unsafe fn crc32_pclmulqdq(crc32: u32, buf: *const c_uchar, len: u64) -> u32 {
    let mut crc_state: z::crc32_fold::crc32_fold = std::mem::zeroed();
    crc32_fold_reset_pclmulqdq(&mut crc_state);
    crc32_fold_copy_pclmulqdq(&mut crc_state, buf as *mut u8, buf, len as usize);
    crc32_fold_final_pclmulqdq(&mut crc_state)
}

pub fn register(list: &mut Vec<Benchmark>) {
    BENCHMARK_CRC32!(list, byfour, crc32_byfour, 1);

    #[cfg(feature = "arm_acle_crc_hash")]
    BENCHMARK_CRC32!(list, acle, crc32_acle, arm_cpu_has_crc32);
    #[cfg(all(feature = "power8_vsx_crc32", not(feature = "arm_acle_crc_hash")))]
    BENCHMARK_CRC32!(list, power8, crc32_power8, power_cpu_has_arch_2_07);
    #[cfg(all(feature = "s390_crc32_vx", not(any(feature = "arm_acle_crc_hash", feature = "power8_vsx_crc32"))))]
    BENCHMARK_CRC32!(list, vx, s390_crc32_vx, s390_cpu_has_vx);
    #[cfg(all(feature = "x86_pclmulqdq_crc", not(any(feature = "arm_acle_crc_hash", feature = "power8_vsx_crc32", feature = "s390_crc32_vx"))))]
    BENCHMARK_CRC32!(list, pclmulqdq, crc32_pclmulqdq, x86_cpu_has_pclmulqdq);
}
