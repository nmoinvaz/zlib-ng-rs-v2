/* power_functions.rs -- POWER implementations for arch-specific functions.
 * Copyright (C) 2020 Matheus Castanho <msc@linux.ibm.com>, IBM
 * Copyright (C) 2021 Mika T. Lindqvist <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "ppc_vmx")]
pub use crate::adler32_vmx::{adler32_copy_vmx, adler32_vmx};
#[cfg(feature = "ppc_vmx")]
pub use crate::slide_hash_vmx::slide_hash_vmx;
#[cfg(feature = "power8_vsx")]
pub use crate::adler32_power8::{adler32_copy_power8, adler32_power8};
#[cfg(feature = "power8_vsx")]
pub use crate::chunkset_power8::{chunkmemset_safe_power8, inflate_fast_power8};
#[cfg(feature = "power8_vsx_crc32")]
pub use crate::crc32_power8::{crc32_copy_power8, crc32_power8};
#[cfg(feature = "power8_vsx")]
pub use crate::slide_hash_power8::slide_hash_power8;
#[cfg(feature = "power9")]
pub use crate::compare256_power9::compare256_power9;
#[cfg(feature = "power9")]
pub use crate::compare256_power9::longest_match_power9;
#[cfg(feature = "power9")]
pub use crate::compare256_power9::longest_match_slow_power9;

#[cfg(feature = "disable_runtime_cpu_detection")]
pub const native: crate::generic_functions::native_s = {
    #[allow(unused_mut)]
    let mut ft = crate::generic_functions::native;
    // Power - VMX
    #[cfg(all(feature = "ppc_vmx", target_feature = "altivec"))]
    {
        ft.adler32 = adler32_vmx;
        ft.adler32_copy = adler32_copy_vmx;
        ft.slide_hash = slide_hash_vmx;
    }
    // Power8 - VSX
    #[cfg(all(feature = "power8_vsx", target_feature = "power8-vector", target_feature = "vsx"))]
    {
        ft.adler32 = adler32_power8;
        ft.adler32_copy = adler32_copy_power8;
        ft.chunkmemset_safe = chunkmemset_safe_power8;
        ft.inflate_fast = inflate_fast_power8;
        ft.slide_hash = slide_hash_power8;
    }
    #[cfg(all(feature = "power8_vsx_crc32", target_feature = "power8-vector", target_feature = "vsx"))]
    {
        ft.crc32 = crc32_power8;
        ft.crc32_copy = crc32_copy_power8;
    }
    // Power9
    #[cfg(all(feature = "power9", target_feature = "power9-vector"))]
    {
        ft.compare256 = compare256_power9;
        ft.longest_match = longest_match_power9;
        ft.longest_match_slow = longest_match_slow_power9;
    }
    ft
};
