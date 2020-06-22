//! Rust translation of zlib. This is an altered version of zlib, not the original software.
//! See the copyright notice in zlib.rs.

#[macro_use]
pub mod zutil;

#[macro_use]
mod adler32_p;
mod adler32;
#[cfg(feature = "x86_avx2_adler32")]
#[path = "arch/x86/adler32_avx.rs"]
mod adler32_avx;
#[cfg(all(
    any(target_arch = "arm", target_arch = "aarch64"),
    target_feature = "neon",
    feature = "arm_neon_adler32"
))]
#[path = "arch/arm/adler32_neon.rs"]
mod adler32_neon;
#[cfg(feature = "power8_vsx_adler32")]
#[path = "arch/power/adler32_power8.rs"]
mod adler32_power8;
#[cfg(feature = "x86_ssse3_adler32")]
#[path = "arch/x86/adler32_ssse3.rs"]
mod adler32_ssse3;
#[cfg(feature = "arm_cpuid")]
#[path = "arch/arm/arm.rs"]
mod arm;
#[cfg(feature = "arm_cpuid")]
#[path = "arch/arm/armfeature.rs"]
mod armfeature;
mod compare258;
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
#[path = "arch/x86/compare258_avx.rs"]
mod compare258_avx;
#[cfg(feature = "x86_sse42_cmp_str")]
#[path = "arch/x86/compare258_sse.rs"]
mod compare258_sse;
mod compress;
mod crc32;
#[doc(hidden)]
pub mod crc32_p;
#[cfg(all(any(target_arch = "arm", target_arch = "aarch64"), any(target_feature = "crc", feature = "arm_acle_crc_hash")))]
#[path = "arch/arm/crc32_acle.rs"]
mod crc32_acle;
#[cfg(feature = "x86_pclmulqdq_crc")]
#[path = "arch/x86/crc_folding.rs"]
mod crc_folding;
#[doc(hidden)]
pub mod deflate;
mod deflate_fast;
#[cfg(not(feature = "no_medium_strategy"))]
mod deflate_medium;
mod deflate_p;
#[cfg(not(feature = "no_quick_strategy"))]
mod deflate_quick;
mod deflate_slow;
#[cfg(any(feature = "s390_dfltcc_deflate", feature = "s390_dfltcc_inflate"))]
#[path = "arch/s390/dfltcc_common.rs"]
mod dfltcc_common;
#[cfg(feature = "s390_dfltcc_deflate")]
#[path = "arch/s390/dfltcc_deflate.rs"]
mod dfltcc_deflate;
#[cfg(any(feature = "s390_dfltcc_deflate", feature = "s390_dfltcc_inflate"))]
#[path = "arch/s390/dfltcc_detail.rs"]
mod dfltcc_detail;
#[cfg(feature = "s390_dfltcc_inflate")]
#[path = "arch/s390/dfltcc_inflate.rs"]
mod dfltcc_inflate;
mod fallback_builtins;
mod functable;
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
mod inflate_p;
#[doc(hidden)]
pub mod inftrees;
mod insert_string;
#[cfg(all(any(target_arch = "arm", all(target_arch = "aarch64", target_feature = "crc")), feature = "arm_acle_crc_hash"))]
#[path = "arch/arm/insert_string_acle.rs"]
mod insert_string_acle;
#[cfg(feature = "x86_sse42_crc_hash")]
#[path = "arch/x86/insert_string_sse.rs"]
mod insert_string_sse;
mod insert_string_tpl;
mod match_tpl;
mod memcopy;
#[cfg(feature = "power_features")]
#[path = "arch/power/power.rs"]
mod power;
#[cfg(feature = "x86_avx2")]
#[path = "arch/x86/slide_avx.rs"]
mod slide_avx;
#[cfg(feature = "power8_vsx_slidehash")]
#[path = "arch/power/slide_hash_power8.rs"]
mod slide_hash_power8;
#[cfg(all(any(target_arch = "arm", target_arch = "aarch64"), target_feature = "neon", feature = "arm_neon_slidehash"))]
#[path = "arch/arm/slide_neon.rs"]
mod slide_neon;
#[cfg(feature = "x86_sse2")]
#[path = "arch/x86/slide_sse.rs"]
mod slide_sse;
#[doc(hidden)]
pub mod trees;
mod trees_emit;
#[doc(hidden)]
pub mod trees_p;
mod uncompr;
#[cfg(feature = "x86_cpuid")]
#[path = "arch/x86/x86.rs"]
mod x86;
#[doc(hidden)]
pub mod zbuild;
pub mod zconf;
pub mod zlib;
