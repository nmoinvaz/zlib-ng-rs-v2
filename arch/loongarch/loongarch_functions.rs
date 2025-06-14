/* loongarch_functions.rs -- LoongArch implementations for arch-specific functions.
 *
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "loongarch_crc")]
pub use crate::crc32_la::{crc32_fold_copy_loongarch64, crc32_fold_loongarch64, crc32_loongarch64};

#[cfg(feature = "loongarch_lsx")]
pub use crate::adler32_lsx::{adler32_fold_copy_lsx, adler32_lsx};
#[cfg(feature = "loongarch_lsx")]
pub use crate::chunkset_lsx::{chunkmemset_safe_lsx, chunksize_lsx, inflate_fast_lsx};
#[cfg(all(feature = "loongarch_lsx", feature = "have_builtin_ctz"))]
pub use crate::compare256_lsx::{compare256_lsx, longest_match_lsx, longest_match_slow_lsx};
#[cfg(feature = "loongarch_lsx")]
pub use crate::slide_hash_lsx::slide_hash_lsx;

#[cfg(feature = "loongarch_lasx")]
pub use crate::adler32_lasx::{adler32_fold_copy_lasx, adler32_lasx};
#[cfg(feature = "loongarch_lasx")]
pub use crate::chunkset_lasx::{chunkmemset_safe_lasx, chunksize_lasx, inflate_fast_lasx};
#[cfg(all(feature = "loongarch_lasx", feature = "have_builtin_ctz"))]
pub use crate::compare256_lasx::{compare256_lasx, longest_match_lasx, longest_match_slow_lasx};
#[cfg(feature = "loongarch_lasx")]
pub use crate::slide_hash_lasx::slide_hash_lasx;

#[cfg(feature = "disable_runtime_cpu_detection")]
pub const native: crate::generic_functions::native_s = {
    #[allow(unused_mut)]
    let mut ft = crate::generic_functions::native;
    // LOONGARCH - CRC32 - All known CPUs has crc instructions
    #[cfg(feature = "loongarch_crc")]
    {
        ft.crc32 = crc32_loongarch64;
        ft.crc32_fold = crc32_fold_loongarch64;
        ft.crc32_fold_copy = crc32_fold_copy_loongarch64;
    }
    #[cfg(all(feature = "loongarch_lsx", target_feature = "lsx"))]
    {
        ft.adler32 = adler32_lsx;
        ft.adler32_fold_copy = adler32_fold_copy_lsx;
        ft.slide_hash = slide_hash_lsx;
        #[cfg(feature = "have_builtin_ctz")]
        {
            ft.compare256 = compare256_lsx;
            ft.longest_match = longest_match_lsx;
            ft.longest_match_slow = longest_match_slow_lsx;
        }
        ft.chunksize = chunksize_lsx;
        ft.chunkmemset_safe = chunkmemset_safe_lsx;
        ft.inflate_fast = inflate_fast_lsx;
    }
    #[cfg(all(feature = "loongarch_lasx", target_feature = "lasx"))]
    {
        ft.adler32 = adler32_lasx;
        ft.adler32_fold_copy = adler32_fold_copy_lasx;
        ft.slide_hash = slide_hash_lasx;
        #[cfg(feature = "have_builtin_ctz")]
        {
            ft.compare256 = compare256_lasx;
            ft.longest_match = longest_match_lasx;
            ft.longest_match_slow = longest_match_slow_lasx;
        }
        ft.chunksize = chunksize_lasx;
        ft.chunkmemset_safe = chunkmemset_safe_lasx;
        ft.inflate_fast = inflate_fast_lasx;
    }
    ft
};
