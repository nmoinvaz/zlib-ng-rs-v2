/* riscv_functions.rs -- RISCV implementations for arch-specific functions.
 *
 * Copyright (C) 2023 SiFive, Inc. All rights reserved.
 * Contributed by Alex Chiang <alex.chiang@sifive.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub use crate::riscv_natives::*;

pub const CRC32_BRAID_FALLBACK: bool = true; /* used by crc32_zbc */
pub const CRC32_CHORBA_FALLBACK: bool = CRC32_BRAID_FALLBACK && cfg!(not(feature = "without_chorba"));

#[cfg(feature = "riscv_rvv")]
pub use crate::adler32_rvv::adler32_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::adler32_rvv::adler32_copy_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::chunkset_rvv::{chunkmemset_safe_rvv, inflate_fast_rvv, inflate_fast_safe_rvv};
#[cfg(feature = "riscv_rvv")]
pub use crate::compare256_rvv::compare256_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::compare256_rvv::longest_match_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::compare256_rvv::longest_match_slow_knuth_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::compare256_rvv::longest_match_slow_roll_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::slide_hash_rvv::{slide_hash_head_rvv, slide_hash_rvv};

pub const ADLER32_FALLBACK: bool = !RISCV_RVV_NATIVE;
pub const CHUNKSET_FALLBACK: bool = !RISCV_RVV_NATIVE;
pub const COMPARE256_FALLBACK: bool = !RISCV_RVV_NATIVE;
pub const SLIDE_HASH_FALLBACK: bool = !RISCV_RVV_NATIVE;

#[cfg(feature = "riscv_crc32_zbc")]
pub use crate::crc32_zbc::{crc32_copy_riscv64_zbc, crc32_riscv64_zbc};

#[cfg(feature = "disable_runtime_cpu_detection")]
pub const native: crate::generic_functions::native_s = {
    #[allow(unused_mut)]
    let mut ft = crate::generic_functions::native;
    // RISCV - RVV
    #[cfg(feature = "riscv_rvv")]
    if RISCV_RVV_NATIVE {
        ft.adler32 = adler32_rvv;
        ft.adler32_copy = adler32_copy_rvv;
        ft.chunkmemset_safe = chunkmemset_safe_rvv;
        ft.compare256 = compare256_rvv;
        ft.inflate_fast = inflate_fast_rvv;
        ft.inflate_fast_safe = inflate_fast_safe_rvv;
        ft.longest_match = longest_match_rvv;
        ft.longest_match_slow_knuth = longest_match_slow_knuth_rvv;
        ft.longest_match_slow_roll = longest_match_slow_roll_rvv;
        ft.slide_hash = slide_hash_rvv;
        ft.slide_hash_head = slide_hash_head_rvv;
    }
    // RISCV - CRC32
    #[cfg(feature = "riscv_crc32_zbc")]
    if RISCV_ZBC_NATIVE {
        ft.crc32 = crc32_riscv64_zbc;
        ft.crc32_copy = crc32_copy_riscv64_zbc;
    }
    ft
};
