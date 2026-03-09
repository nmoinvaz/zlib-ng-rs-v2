/* x86_natives.rs -- x86 compile-time feature detection macros.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub const X86_SSE2_NATIVE: bool = cfg!(all(feature = "x86_sse2", any(target_feature = "sse2", target_arch = "x86_64")));
pub const X86_SSSE3_NATIVE: bool = cfg!(all(feature = "x86_ssse3", target_feature = "ssse3"));
pub const X86_SSE41_NATIVE: bool = cfg!(all(feature = "x86_sse41", target_feature = "sse4.1"));
pub const X86_SSE42_NATIVE: bool = cfg!(all(feature = "x86_sse42", target_feature = "sse4.2"));
pub const X86_PCLMULQDQ_NATIVE: bool = cfg!(all(feature = "x86_pclmulqdq_crc", target_feature = "pclmulqdq"));
pub const X86_AVX2_NATIVE: bool = cfg!(all(feature = "x86_avx2", target_feature = "avx2"));
pub const X86_AVX512_NATIVE: bool = cfg!(all(feature = "x86_avx512", target_feature = "avx512f", target_feature = "avx512dq", target_feature = "avx512bw", target_feature = "avx512vl"));
pub const X86_AVX512VNNI_NATIVE: bool = cfg!(all(feature = "x86_avx512vnni", target_feature = "avx512vnni"));
pub const X86_VPCLMULQDQ_AVX2_NATIVE: bool = X86_AVX2_NATIVE && cfg!(all(feature = "x86_vpclmulqdq_avx2", target_feature = "vpclmulqdq"));
pub const X86_VPCLMULQDQ_AVX512_NATIVE: bool = X86_AVX512_NATIVE && cfg!(all(feature = "x86_vpclmulqdq_avx512", target_feature = "vpclmulqdq"));
