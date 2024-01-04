/* cpu_features.rs -- CPU architecture feature check
 * Copyright (C) 2017 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "arm_features")]
pub use crate::arm_features::*;
use crate::deflate::deflate_state;
#[cfg(any(feature = "ppc_features", feature = "power_features"))]
pub use crate::power_features::*;
#[cfg(feature = "riscv_features")]
pub use crate::riscv_features::*;
#[cfg(feature = "s390_features")]
pub use crate::s390_features::*;
#[cfg(feature = "x86_features")]
pub use crate::x86_features::*;
use core::ptr::write_bytes;

pub struct cpu_features {
    #[cfg(feature = "x86_features")]
    pub x86: x86_cpu_features,
    #[cfg(feature = "arm_features")]
    pub arm: arm_cpu_features,
    #[cfg(any(feature = "ppc_features", feature = "power_features"))]
    pub power: power_cpu_features,
    #[cfg(feature = "s390_features")]
    pub s390: s390_cpu_features,
    #[cfg(feature = "riscv_features")]
    pub riscv: riscv_cpu_features,
}

/* adler32 */
pub type adler32_func = unsafe fn(adler: u32, buf: *const u8, len: usize) -> u32;

pub use crate::adler32_c::adler32_c;
#[cfg(feature = "arm_neon")]
pub use crate::adler32_neon::adler32_neon;
#[cfg(feature = "ppc_vmx")]
pub use crate::adler32_vmx::adler32_vmx;
#[cfg(feature = "riscv_rvv")]
pub use crate::adler32_rvv::adler32_rvv;
#[cfg(feature = "x86_ssse3")]
pub use crate::adler32_ssse3::adler32_ssse3;
#[cfg(feature = "x86_avx2")]
pub use crate::adler32_avx2::adler32_avx2;
#[cfg(feature = "x86_avx512")]
pub use crate::adler32_avx512::adler32_avx512;
#[cfg(feature = "x86_avx512vnni")]
pub use crate::adler32_avx512_vnni::adler32_avx512_vnni;
#[cfg(feature = "power8_vsx")]
pub use crate::adler32_power8::adler32_power8;

/* adler32 folding */
#[cfg(feature = "riscv_rvv")]
pub use crate::adler32_rvv::adler32_fold_copy_rvv;
#[cfg(feature = "x86_sse42")]
pub use crate::adler32_sse42::adler32_fold_copy_sse42;
#[cfg(feature = "x86_avx2")]
pub use crate::adler32_avx2::adler32_fold_copy_avx2;
#[cfg(feature = "x86_avx512")]
pub use crate::adler32_avx512::adler32_fold_copy_avx512;
#[cfg(feature = "x86_avx512vnni")]
pub use crate::adler32_avx512_vnni::adler32_fold_copy_avx512_vnni;

/* CRC32 folding */
#[cfg(feature = "x86_pclmulqdq_crc")]
pub use crate::crc32_pclmulqdq::{crc32_fold_pclmulqdq, crc32_fold_pclmulqdq_copy, crc32_fold_pclmulqdq_final, crc32_fold_pclmulqdq_reset, crc32_pclmulqdq};
#[cfg(all(feature = "x86_pclmulqdq_crc", feature = "x86_vpclmulqdq_crc"))]
pub use crate::crc32_vpclmulqdq::{crc32_fold_vpclmulqdq, crc32_fold_vpclmulqdq_copy, crc32_fold_vpclmulqdq_final, crc32_fold_vpclmulqdq_reset, crc32_vpclmulqdq};

/* memory chunking */
pub use crate::chunkset_c::{chunkmemset_safe_c, chunksize_c, inflate_fast_c};
#[cfg(feature = "x86_sse2")]
pub use crate::chunkset_sse2::{chunkmemset_safe_sse2, chunksize_sse2, inflate_fast_sse2};
#[cfg(all(feature = "x86_ssse3", feature = "x86_sse2"))]
pub use crate::chunkset_ssse3::{chunkmemset_safe_ssse3, inflate_fast_ssse3};
#[cfg(feature = "x86_avx2")]
pub use crate::chunkset_avx2::{chunkmemset_safe_avx2, chunksize_avx2, inflate_fast_avx2};
#[cfg(feature = "arm_neon")]
pub use crate::chunkset_neon::{chunkmemset_safe_neon, chunksize_neon, inflate_fast_neon};
#[cfg(feature = "power8_vsx")]
pub use crate::chunkset_power8::{chunkmemset_safe_power8, chunksize_power8, inflate_fast_power8};
#[cfg(feature = "riscv_rvv")]
pub use crate::chunkset_rvv::{chunkmemset_safe_rvv, chunksize_rvv, inflate_fast_rvv};

/* CRC32 */
pub type crc32_func = unsafe fn(crc32: u32, buf: *const u8, len: usize) -> u32;

pub use crate::crc32_braid_c::crc32_braid;
#[cfg(feature = "arm_acle")]
pub use crate::crc32_acle::crc32_acle;
#[cfg(feature = "power8_vsx_crc32")]
pub use crate::crc32_power8::crc32_power8;
#[cfg(feature = "s390_crc32_vx")]
pub use crate::crc32_vx::crc32_s390_vx;

/* compare256 */
pub type compare256_func = unsafe fn(src0: *const u8, src1: *const u8) -> u32;

pub use crate::compare256_c::compare256_c;
pub use crate::compare256_c::compare256_unaligned_16;
#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
pub use crate::compare256_c::compare256_unaligned_32;
#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
pub use crate::compare256_c::compare256_unaligned_64;
#[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_sse2::compare256_sse2;
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_avx2::compare256_avx2;
#[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
pub use crate::compare256_neon::compare256_neon;
#[cfg(feature = "power9")]
pub use crate::compare256_power9::compare256_power9;
#[cfg(feature = "riscv_rvv")]
pub use crate::compare256_rvv::compare256_rvv;

/* insert_string */
pub use crate::insert_string_c::insert_string_c;
#[cfg(feature = "arm_acle")]
pub use crate::insert_string_acle::insert_string_acle;
#[cfg(feature = "x86_sse42")]
pub use crate::insert_string_sse42::insert_string_sse42;

/* longest_match */
pub use crate::compare256_c::longest_match_c;
pub use crate::compare256_c::longest_match_unaligned_16;
#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
pub use crate::compare256_c::longest_match_unaligned_32;
#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
pub use crate::compare256_c::longest_match_unaligned_64;
#[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_sse2::longest_match_sse2;
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_avx2::longest_match_avx2;
#[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
pub use crate::compare256_neon::longest_match_neon;
#[cfg(feature = "power9")]
pub use crate::compare256_power9::longest_match_power9;
#[cfg(feature = "riscv_rvv")]
pub use crate::compare256_rvv::longest_match_rvv;

/* longest_match_slow */
pub use crate::compare256_c::longest_match_slow_c;
pub use crate::compare256_c::longest_match_slow_unaligned_16;
#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
pub use crate::compare256_c::longest_match_slow_unaligned_32;
#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
pub use crate::compare256_c::longest_match_slow_unaligned_64;
#[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_sse2::longest_match_slow_sse2;
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_avx2::longest_match_slow_avx2;
#[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
pub use crate::compare256_neon::longest_match_slow_neon;
#[cfg(feature = "power9")]
pub use crate::compare256_power9::longest_match_slow_power9;
#[cfg(feature = "riscv_rvv")]
pub use crate::compare256_rvv::longest_match_slow_rvv;

/* quick_insert_string */
pub use crate::insert_string_c::quick_insert_string_c;
#[cfg(feature = "arm_acle")]
pub use crate::insert_string_acle::quick_insert_string_acle;
#[cfg(feature = "x86_sse42")]
pub use crate::insert_string_sse42::quick_insert_string_sse42;

/* slide_hash */
pub type slide_hash_func = unsafe fn(s: *mut deflate_state);

pub use crate::slide_hash_c::slide_hash_c;
#[cfg(feature = "x86_sse2")]
pub use crate::slide_hash_sse2::slide_hash_sse2;
#[cfg(feature = "arm_simd")]
pub use crate::slide_hash_armv6::slide_hash_armv6;
#[cfg(feature = "arm_neon")]
pub use crate::slide_hash_neon::slide_hash_neon;
#[cfg(feature = "ppc_vmx")]
pub use crate::slide_hash_vmx::slide_hash_vmx;
#[cfg(feature = "power8_vsx")]
pub use crate::slide_hash_power8::slide_hash_power8;
#[cfg(feature = "riscv_rvv")]
pub use crate::slide_hash_rvv::slide_hash_rvv;
#[cfg(feature = "x86_avx2")]
pub use crate::slide_hash_avx2::slide_hash_avx2;

/* update_hash */
pub use crate::insert_string_c::update_hash_c;
#[cfg(feature = "arm_acle")]
pub use crate::insert_string_acle::update_hash_acle;
#[cfg(feature = "x86_sse42")]
pub use crate::insert_string_sse42::update_hash_sse42;

pub unsafe fn cpu_check_features(features: *mut cpu_features) {
    write_bytes(features, 0, 1);
    #[cfg(feature = "x86_features")]
    x86_check_features(&raw mut (*features).x86);
    #[cfg(feature = "arm_features")]
    arm_check_features(&raw mut (*features).arm);
    #[cfg(any(feature = "ppc_features", feature = "power_features"))]
    power_check_features(&raw mut (*features).power);
    #[cfg(feature = "s390_features")]
    s390_check_features(&raw mut (*features).s390);
    #[cfg(feature = "riscv_features")]
    riscv_check_features(&raw mut (*features).riscv);
}
