/* mips_functions.rs -- MIPS implementations for arch-specific functions.
 * Copyright (C) 2026 Mika T. Lindqvist <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub use crate::mips_natives::*;

#[cfg(feature = "mips_msa")]
pub use crate::adler32_msa::{adler32_copy_msa, adler32_msa};
#[cfg(feature = "mips_msa")]
pub use crate::slide_hash_msa::slide_hash_msa;

pub const CHUNKSET_FALLBACK: bool = true;
pub const COMPARE256_FALLBACK: bool = true;
pub const CRC32_BRAID_FALLBACK: bool = true;
pub const CRC32_CHORBA_FALLBACK: bool = CRC32_BRAID_FALLBACK && cfg!(not(feature = "without_chorba"));

pub const ADLER32_FALLBACK: bool = !MIPS_MSA_NATIVE;
pub const SLIDE_HASH_FALLBACK: bool = !MIPS_MSA_NATIVE;

#[cfg(feature = "disable_runtime_cpu_detection")]
pub const native: crate::generic_functions::native_s = {
    #[allow(unused_mut)]
    let mut ft = crate::generic_functions::native;
    // MIPS - MSA
    #[cfg(feature = "mips_msa")]
    if MIPS_MSA_NATIVE {
        ft.adler32 = adler32_msa;
        ft.adler32_copy = adler32_copy_msa;
        ft.slide_hash = slide_hash_msa;
    }
    ft
};
