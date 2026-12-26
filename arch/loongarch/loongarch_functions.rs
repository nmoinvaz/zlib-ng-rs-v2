/* loongarch_functions.rs -- LoongArch implementations for arch-specific functions.
 *
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub use crate::loongarch_natives::*;

#[cfg(feature = "loongarch_crc")]
pub use crate::crc32_la::{crc32_loongarch64, crc32_copy_loongarch64};

pub const CRC32_BRAID_FALLBACK: bool = !LOONGARCH_CRC_NATIVE;
pub const CRC32_CHORBA_FALLBACK: bool = CRC32_BRAID_FALLBACK && cfg!(not(feature = "without_chorba"));

#[cfg(feature = "loongarch_lsx")]
pub use crate::adler32_lsx::{adler32_copy_lsx, adler32_lsx};
#[cfg(feature = "loongarch_lsx")]
pub use crate::chunkset_lsx::{chunkmemset_safe_lsx, inflate_fast_lsx, inflate_fast_safe_lsx};
#[cfg(feature = "loongarch_lsx")]
pub use crate::compare256_lsx::{compare256_lsx, longest_match_lsx, longest_match_slow_knuth_lsx, longest_match_slow_roll_lsx};
#[cfg(feature = "loongarch_lsx")]
pub use crate::slide_hash_lsx::{slide_hash_head_lsx, slide_hash_lsx};

pub const ADLER32_FALLBACK: bool = !LOONGARCH_LSX_NATIVE;
pub const CHUNKSET_FALLBACK: bool = !LOONGARCH_LSX_NATIVE;
pub const COMPARE256_FALLBACK: bool = !LOONGARCH_LSX_NATIVE;
pub const SLIDE_HASH_FALLBACK: bool = !LOONGARCH_LSX_NATIVE;

#[cfg(feature = "loongarch_lasx")]
pub use crate::adler32_lasx::{adler32_copy_lasx, adler32_lasx};
#[cfg(feature = "loongarch_lasx")]
pub use crate::chunkset_lasx::{chunkmemset_safe_lasx, inflate_fast_lasx, inflate_fast_safe_lasx};
#[cfg(feature = "loongarch_lasx")]
pub use crate::compare256_lasx::{compare256_lasx, longest_match_lasx, longest_match_slow_knuth_lasx, longest_match_slow_roll_lasx};
#[cfg(feature = "loongarch_lasx")]
pub use crate::slide_hash_lasx::{slide_hash_head_lasx, slide_hash_lasx};

#[cfg(feature = "disable_runtime_cpu_detection")]
pub const native: crate::generic_functions::native_s = {
    #[allow(unused_mut)]
    let mut ft = crate::generic_functions::native;
    // LOONGARCH - CRC32
    #[cfg(feature = "loongarch_crc")]
    if LOONGARCH_CRC_NATIVE {
        ft.crc32 = crc32_loongarch64;
        ft.crc32_copy = crc32_copy_loongarch64;
    }
    #[cfg(feature = "loongarch_lsx")]
    if LOONGARCH_LSX_NATIVE {
        ft.adler32 = adler32_lsx;
        ft.adler32_copy = adler32_copy_lsx;
        ft.chunkmemset_safe = chunkmemset_safe_lsx;
        ft.compare256 = compare256_lsx;
        ft.inflate_fast = inflate_fast_lsx;
        ft.inflate_fast_safe = inflate_fast_safe_lsx;
        ft.longest_match = longest_match_lsx;
        ft.longest_match_slow_knuth = longest_match_slow_knuth_lsx;
        ft.longest_match_slow_roll = longest_match_slow_roll_lsx;
        ft.slide_hash = slide_hash_lsx;
        ft.slide_hash_head = slide_hash_head_lsx;
    }
    #[cfg(feature = "loongarch_lasx")]
    if LOONGARCH_LASX_NATIVE {
        ft.adler32 = adler32_lasx;
        ft.adler32_copy = adler32_copy_lasx;
        ft.chunkmemset_safe = chunkmemset_safe_lasx;
        ft.compare256 = compare256_lasx;
        ft.inflate_fast = inflate_fast_lasx;
        ft.inflate_fast_safe = inflate_fast_safe_lasx;
        ft.longest_match = longest_match_lasx;
        ft.longest_match_slow_knuth = longest_match_slow_knuth_lasx;
        ft.longest_match_slow_roll = longest_match_slow_roll_lasx;
        ft.slide_hash = slide_hash_lasx;
        ft.slide_hash_head = slide_hash_head_lasx;
    }
    ft
};
