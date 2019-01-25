//! Rust translation of zlib. This is an altered version of zlib, not the original software.
//! See the copyright notice in zlib.rs.

#[macro_use]
pub mod zutil;

mod adler32;
#[cfg(all(
    any(target_arch = "arm", target_arch = "aarch64"),
    target_feature = "neon",
    not(target_env = "msvc"),
    feature = "arm_neon_adler32"
))]
#[cfg_attr(target_arch = "arm", path = "arch/arm/adler32_neon.rs")]
#[cfg_attr(target_arch = "aarch64", path = "arch/aarch64/adler32_neon.rs")]
mod adler32_neon;
#[cfg(any(target_arch = "arm", all(target_arch = "aarch64", not(target_env = "msvc"))))]
#[cfg_attr(target_arch = "arm", path = "arch/arm/arm.rs")]
#[cfg_attr(target_arch = "aarch64", path = "arch/aarch64/arm.rs")]
mod arm;
#[cfg(any(target_arch = "arm", all(target_arch = "aarch64", not(target_env = "msvc"))))]
#[cfg_attr(target_arch = "arm", path = "arch/arm/armfeature.rs")]
#[cfg_attr(target_arch = "aarch64", path = "arch/aarch64/armfeature.rs")]
mod armfeature;
mod compress;
mod crc32;
#[cfg(all(any(target_arch = "arm", target_arch = "aarch64"), any(target_feature = "crc", feature = "arm_acle_crc_hash")))]
#[cfg_attr(target_arch = "arm", path = "arch/arm/crc32_acle.rs")]
#[cfg_attr(target_arch = "aarch64", path = "arch/aarch64/crc32_acle.rs")]
mod crc32_acle;
#[cfg(feature = "x86_pclmulqdq_crc")]
#[path = "arch/x86/crc_folding.rs"]
mod crc_folding;
#[cfg(all(feature = "unaligned_ok", target_env = "msvc"))]
#[cfg_attr(target_arch = "arm", path = "arch/arm/ctzl.rs")]
#[cfg_attr(not(target_arch = "arm"), path = "arch/x86/ctzl.rs")]
mod ctzl;
mod deflate;
mod deflate_fast;
#[cfg(not(feature = "no_medium_strategy"))]
mod deflate_medium;
mod deflate_p;
#[cfg(feature = "x86_quick_strategy")]
#[path = "arch/x86/deflate_quick.rs"]
mod deflate_quick;
mod deflate_slow;
mod functable;
#[cfg(any(target_arch = "arm", all(target_arch = "aarch64", not(target_env = "msvc"))))]
#[cfg_attr(target_arch = "arm", path = "arch/arm/fill_window_arm.rs")]
#[cfg_attr(target_arch = "aarch64", path = "arch/aarch64/fill_window_arm.rs")]
mod fill_window_arm;
#[cfg(feature = "x86_sse2_fill_window")]
#[path = "arch/x86/fill_window_sse.rs"]
mod fill_window_sse;
#[cfg(feature = "with_gzfileop")]
mod gzclose;
#[cfg(feature = "with_gzfileop")]
mod gzguts;
#[cfg(feature = "with_gzfileop")]
mod gzlib;
#[cfg(feature = "with_gzfileop")]
mod gzread;
#[cfg(feature = "with_gzfileop")]
mod gzwrite;
mod infback;
mod inffast;
mod inffixed;
#[doc(hidden)]
pub mod inflate;
#[doc(hidden)]
pub mod inftrees;
#[cfg(all(any(target_arch = "arm", all(target_arch = "aarch64", target_feature = "crc")), feature = "arm_acle_crc_hash"))]
#[cfg_attr(target_arch = "arm", path = "arch/arm/insert_string_acle.rs")]
#[cfg_attr(target_arch = "aarch64", path = "arch/aarch64/insert_string_acle.rs")]
mod insert_string_acle;
#[cfg(feature = "x86_sse4_2_crc_hash")]
#[path = "arch/x86/insert_string_sse.rs"]
mod insert_string_sse;
mod match_p;
mod memcopy;
mod trees;
mod uncompr;
#[cfg(feature = "x86_cpuid")]
#[path = "arch/x86/x86.rs"]
mod x86;
#[doc(hidden)]
pub mod zbuild;
pub mod zconf;
pub mod zlib;
