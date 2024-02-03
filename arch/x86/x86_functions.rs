/* x86_functions.rs -- x86 implementations for arch-specific functions.
 * Copyright (C) 2013 Intel Corporation Jim Kukunas
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "x86_sse2")]
pub use crate::chunkset_sse2::{chunkmemset_safe_sse2, chunksize_sse2, inflate_fast_sse2};
#[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_sse2::compare256_sse2;
#[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_sse2::longest_match_sse2;
#[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_sse2::longest_match_slow_sse2;
#[cfg(feature = "x86_sse2")]
pub use crate::slide_hash_sse2::slide_hash_sse2;
#[cfg(feature = "x86_ssse3")]
pub use crate::adler32_ssse3::adler32_ssse3;
#[cfg(feature = "x86_ssse3")]
pub use crate::chunkset_ssse3::{chunkmemset_safe_ssse3, inflate_fast_ssse3};
#[cfg(feature = "x86_sse42")]
pub use crate::adler32_sse42::adler32_fold_copy_sse42;
#[cfg(feature = "x86_sse42")]
pub use crate::insert_string_sse42::insert_string_sse42;
#[cfg(feature = "x86_sse42")]
pub use crate::insert_string_sse42::quick_insert_string_sse42;
#[cfg(feature = "x86_sse42")]
pub use crate::insert_string_sse42::update_hash_sse42;
#[cfg(feature = "x86_avx2")]
pub use crate::adler32_avx2::adler32_avx2;
#[cfg(feature = "x86_avx2")]
pub use crate::adler32_avx2::adler32_fold_copy_avx2;
#[cfg(feature = "x86_avx2")]
pub use crate::chunkset_avx2::{chunkmemset_safe_avx2, chunksize_avx2, inflate_fast_avx2};
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_avx2::compare256_avx2;
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_avx2::longest_match_avx2;
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_avx2::longest_match_slow_avx2;
#[cfg(feature = "x86_avx2")]
pub use crate::slide_hash_avx2::slide_hash_avx2;
#[cfg(feature = "x86_avx512")]
pub use crate::adler32_avx512::adler32_avx512;
#[cfg(feature = "x86_avx512")]
pub use crate::adler32_avx512::adler32_fold_copy_avx512;
#[cfg(feature = "x86_avx512vnni")]
pub use crate::adler32_avx512_vnni::adler32_avx512_vnni;
#[cfg(feature = "x86_avx512vnni")]
pub use crate::adler32_avx512_vnni::adler32_fold_copy_avx512_vnni;
#[cfg(feature = "x86_pclmulqdq_crc")]
pub use crate::crc32_pclmulqdq::{crc32_fold_pclmulqdq, crc32_fold_pclmulqdq_copy, crc32_fold_pclmulqdq_final, crc32_fold_pclmulqdq_reset, crc32_pclmulqdq};
#[cfg(feature = "x86_vpclmulqdq_crc")]
pub use crate::crc32_vpclmulqdq::{crc32_fold_vpclmulqdq, crc32_fold_vpclmulqdq_copy, crc32_fold_vpclmulqdq_final, crc32_fold_vpclmulqdq_reset, crc32_vpclmulqdq};
