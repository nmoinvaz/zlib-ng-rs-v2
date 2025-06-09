/* loongarch_functions.rs -- LoongArch implementations for arch-specific functions.
 *
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "loongarch_crc")]
pub use crate::crc32_la::crc32_loongarch64;

#[cfg(feature = "disable_runtime_cpu_detection")]
pub const native: crate::generic_functions::native_s = {
    #[allow(unused_mut)]
    let mut ft = crate::generic_functions::native;
    // LOONGARCH - CRC32 - All known CPUs has crc instructions
    #[cfg(feature = "loongarch_crc")]
    {
        ft.crc32 = crc32_loongarch64;
    }
    ft
};
