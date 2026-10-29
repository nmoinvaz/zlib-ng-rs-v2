/* power_functions.rs -- POWER implementations for arch-specific functions.
 * Copyright (C) 2020 Matheus Castanho <msc@linux.ibm.com>, IBM
 * Copyright (C) 2021 Mika T. Lindqvist <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub use crate::power_natives::*;

#[cfg(feature = "ppc_vmx")]
pub use crate::adler32_vmx::{adler32_copy_vmx, adler32_vmx};
#[cfg(feature = "ppc_vmx")]
pub use crate::slide_hash_vmx::{slide_hash_head_vmx, slide_hash_vmx};
#[cfg(feature = "power8_vsx")]
pub use crate::adler32_power8::{adler32_copy_power8, adler32_power8};
#[cfg(feature = "power8_vsx")]
pub use crate::chunkset_power8::{chunkmemset_safe_power8, inflate_fast_power8, inflate_fast_safe_power8};
#[cfg(feature = "power8_vsx_crc32")]
pub use crate::crc32_power8::{crc32_copy_power8, crc32_power8};
#[cfg(feature = "power8_vsx")]
pub use crate::slide_hash_power8::{slide_hash_head_power8, slide_hash_power8};

pub const ADLER32_FALLBACK: bool = !PPC_VMX_NATIVE && !POWER8_VSX_NATIVE;
pub const SLIDE_HASH_FALLBACK: bool = !PPC_VMX_NATIVE && !POWER8_VSX_NATIVE;
pub const CHUNKSET_FALLBACK: bool = !POWER8_VSX_NATIVE;
pub const CRC32_BRAID_FALLBACK: bool = !POWER8_VSX_CRC32_NATIVE;
pub const CRC32_CHORBA_FALLBACK: bool = CRC32_BRAID_FALLBACK && cfg!(not(feature = "without_chorba"));

#[cfg(feature = "power9")]
pub use crate::compare256_power9::compare256_power9;
#[cfg(feature = "power9")]
pub use crate::compare256_power9::longest_match_power9;
#[cfg(feature = "power9")]
pub use crate::compare256_power9::longest_match_slow_knuth_power9;
#[cfg(feature = "power9")]
pub use crate::compare256_power9::longest_match_slow_roll_power9;

pub const COMPARE256_FALLBACK: bool = !POWER9_NATIVE;

#[cfg(feature = "disable_runtime_cpu_detection")]
pub const native: crate::generic_functions::native_s = {
    #[allow(unused_mut)]
    let mut ft = crate::generic_functions::native;
    // Power - VMX
    #[cfg(feature = "ppc_vmx")]
    if PPC_VMX_NATIVE {
        ft.adler32 = adler32_vmx;
        ft.adler32_copy = adler32_copy_vmx;
        ft.slide_hash = slide_hash_vmx;
        ft.slide_hash_head = slide_hash_head_vmx;
    }
    // Power8 - VSX
    #[cfg(feature = "power8_vsx")]
    if POWER8_VSX_NATIVE {
        ft.adler32 = adler32_power8;
        ft.adler32_copy = adler32_copy_power8;
        ft.chunkmemset_safe = chunkmemset_safe_power8;
        ft.inflate_fast = inflate_fast_power8;
        ft.inflate_fast_safe = inflate_fast_safe_power8;
        ft.slide_hash = slide_hash_power8;
        ft.slide_hash_head = slide_hash_head_power8;
    }
    #[cfg(feature = "power8_vsx_crc32")]
    if POWER8_VSX_CRC32_NATIVE {
        ft.crc32 = crc32_power8;
        ft.crc32_copy = crc32_copy_power8;
    }
    // Power9
    #[cfg(feature = "power9")]
    if POWER9_NATIVE {
        ft.compare256 = compare256_power9;
        ft.longest_match = longest_match_power9;
        ft.longest_match_slow_knuth = longest_match_slow_knuth_power9;
        ft.longest_match_slow_roll = longest_match_slow_roll_power9;
    }
    ft
};
