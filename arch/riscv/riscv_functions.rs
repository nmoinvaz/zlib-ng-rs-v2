/* riscv_functions.rs -- RISCV implementations for arch-specific functions.
 *
 * Copyright (C) 2023 SiFive, Inc. All rights reserved.
 * Contributed by Alex Chiang <alex.chiang@sifive.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "riscv_rvv")]
pub use crate::adler32_rvv::adler32_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::adler32_rvv::adler32_fold_copy_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::chunkset_rvv::{chunkmemset_safe_rvv, chunksize_rvv, inflate_fast_rvv};
#[cfg(feature = "riscv_rvv")]
pub use crate::compare256_rvv::compare256_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::compare256_rvv::longest_match_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::compare256_rvv::longest_match_slow_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::slide_hash_rvv::slide_hash_rvv;
