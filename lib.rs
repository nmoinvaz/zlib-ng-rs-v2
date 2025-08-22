//! Rust translation of zlib. This is an altered version of zlib, not the original software.
//! See the copyright notice in zlib.rs.

#[macro_use]
mod zlib_name_mangling;
#[doc(hidden)]
#[macro_use]
pub mod zbuild;
#[macro_use]
pub mod zutil;

#[cfg(any(feature = "arm_crc32", feature = "arm_simd"))]
#[path = "arch/arm/acle_intrins.rs"]
mod acle_intrins;
#[path = "arch/generic/adler32_c.rs"]
mod adler32_c;
#[path = "arch/generic/adler32_fold_c.rs"]
pub mod adler32_fold_c;
#[cfg(feature = "loongarch_lasx")]
#[path = "arch/loongarch/adler32_lasx.rs"]
mod adler32_lasx;
#[cfg(feature = "loongarch_lsx")]
#[path = "arch/loongarch/adler32_lsx.rs"]
mod adler32_lsx;
mod adler32_p;
mod adler32;
#[cfg(feature = "x86_avx2")]
#[path = "arch/x86/adler32_avx2.rs"]
mod adler32_avx2;
#[cfg(any(feature = "x86_avx2", feature = "x86_avx512vnni"))]
#[path = "arch/x86/adler32_avx2_p.rs"]
mod adler32_avx2_p;
#[cfg(feature = "x86_avx512")]
#[path = "arch/x86/adler32_avx512.rs"]
mod adler32_avx512;
#[cfg(any(feature = "x86_avx512", feature = "x86_avx512vnni"))]
#[path = "arch/x86/adler32_avx512_p.rs"]
mod adler32_avx512_p;
#[cfg(feature = "x86_avx512vnni")]
#[path = "arch/x86/adler32_avx512_vnni.rs"]
mod adler32_avx512_vnni;
#[cfg(feature = "arm_neon")]
#[path = "arch/arm/adler32_neon.rs"]
mod adler32_neon;
#[cfg(feature = "power8_vsx")]
#[path = "arch/power/adler32_power8.rs"]
mod adler32_power8;
#[cfg(feature = "riscv_rvv")]
#[path = "arch/riscv/adler32_rvv.rs"]
mod adler32_rvv;
#[cfg(feature = "x86_sse42")]
#[path = "arch/x86/adler32_sse42.rs"]
mod adler32_sse42;
#[cfg(feature = "x86_ssse3")]
#[path = "arch/x86/adler32_ssse3.rs"]
mod adler32_ssse3;
#[cfg(feature = "x86_ssse3")]
#[path = "arch/x86/adler32_ssse3_p.rs"]
mod adler32_ssse3_p;
#[cfg(feature = "ppc_vmx")]
#[path = "arch/power/adler32_vmx.rs"]
mod adler32_vmx;
#[doc(hidden)]
pub mod arch_functions;
#[cfg(all(feature = "arm_features", not(feature = "disable_runtime_cpu_detection")))]
#[path = "arch/arm/arm_features.rs"]
mod arm_features;
#[cfg(feature = "arm_features")]
#[path = "arch/arm/arm_functions.rs"]
mod arm_functions;
#[cfg(all(feature = "x86_sse2", not(feature = "without_chorba")))]
#[path = "arch/x86/chorba_sse2.rs"]
mod chorba_sse2;
#[cfg(all(feature = "x86_sse41", not(feature = "without_chorba")))]
#[path = "arch/x86/chorba_sse41.rs"]
mod chorba_sse41;
#[cfg(any(feature = "arm_neon", feature = "loongarch_lsx", feature = "x86_ssse3"))]
#[path = "arch/generic/chunk_128bit_perm_idx_lut.rs"]
mod chunk_128bit_perm_idx_lut;
#[cfg(any(feature = "loongarch_lasx", feature = "x86_avx2"))]
#[path = "arch/generic/chunk_256bit_perm_idx_lut.rs"]
mod chunk_256bit_perm_idx_lut;
#[cfg(any(feature = "arm_neon", feature = "loongarch_lsx", feature = "x86_avx2", feature = "x86_ssse3"))]
#[path = "arch/generic/chunk_permute_table.rs"]
mod chunk_permute_table;
#[cfg(feature = "x86_avx2")]
#[path = "arch/x86/chunkset_avx2.rs"]
mod chunkset_avx2;
#[cfg(feature = "x86_avx512")]
#[path = "arch/x86/chunkset_avx512.rs"]
mod chunkset_avx512;
#[path = "arch/generic/chunkset_c.rs"]
mod chunkset_c;
#[cfg(feature = "loongarch_lasx")]
#[path = "arch/loongarch/chunkset_lasx.rs"]
mod chunkset_lasx;
#[cfg(feature = "loongarch_lsx")]
#[path = "arch/loongarch/chunkset_lsx.rs"]
mod chunkset_lsx;
#[cfg(feature = "arm_neon")]
#[path = "arch/arm/chunkset_neon.rs"]
mod chunkset_neon;
#[cfg(feature = "power8_vsx")]
#[path = "arch/power/chunkset_power8.rs"]
mod chunkset_power8;
#[cfg(feature = "riscv_rvv")]
#[path = "arch/riscv/chunkset_rvv.rs"]
mod chunkset_rvv;
#[cfg(feature = "x86_sse2")]
#[path = "arch/x86/chunkset_sse2.rs"]
mod chunkset_sse2;
#[cfg(feature = "x86_ssse3")]
#[path = "arch/x86/chunkset_ssse3.rs"]
mod chunkset_ssse3;
mod chunkset_tpl;
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
#[path = "arch/x86/compare256_avx2.rs"]
mod compare256_avx2;
#[cfg(all(feature = "x86_avx512", any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64"))))]
#[path = "arch/x86/compare256_avx512.rs"]
mod compare256_avx512;
#[path = "arch/generic/compare256_c.rs"]
mod compare256_c;
#[cfg(all(feature = "loongarch_lasx", feature = "have_builtin_ctz"))]
#[path = "arch/loongarch/compare256_lasx.rs"]
mod compare256_lasx;
#[cfg(all(feature = "loongarch_lsx", feature = "have_builtin_ctz"))]
#[path = "arch/loongarch/compare256_lsx.rs"]
mod compare256_lsx;
#[cfg(all(feature = "arm_neon", feature = "have_builtin_ctzll"))]
#[path = "arch/arm/compare256_neon.rs"]
mod compare256_neon;
#[path = "arch/generic/compare256_p.rs"]
pub mod compare256_p;
#[cfg(feature = "power9")]
#[path = "arch/power/compare256_power9.rs"]
mod compare256_power9;
pub mod compare256_rle;
#[cfg(feature = "riscv_rvv")]
#[path = "arch/riscv/compare256_rvv.rs"]
mod compare256_rvv;
#[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
#[path = "arch/x86/compare256_sse2.rs"]
mod compare256_sse2;
mod compress;
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[doc(hidden)]
pub mod cpu_features;
pub mod crc32;
#[cfg(feature = "arm_crc32")]
#[path = "arch/arm/crc32_armv8.rs"]
mod crc32_armv8;
#[path = "arch/generic/crc32_braid_c.rs"]
mod crc32_braid_c;
mod crc32_braid_comb;
#[doc(hidden)]
pub mod crc32_braid_comb_p;
#[doc(hidden)]
pub mod crc32_braid_p;
mod crc32_braid_tbl;
#[path = "arch/generic/crc32_c.rs"]
mod crc32_c;
#[cfg(not(feature = "without_chorba"))]
#[path = "arch/generic/crc32_chorba_c.rs"]
mod crc32_chorba_c;
#[cfg(feature = "power8_vsx_crc32")]
#[path = "arch/power/crc32_constants.rs"]
mod crc32_constants;
#[path = "arch/generic/crc32_fold_c.rs"]
pub mod crc32_fold_c;
#[cfg(feature = "loongarch_crc")]
#[path = "arch/loongarch/crc32_la.rs"]
mod crc32_la;
#[cfg(feature = "power8_vsx_crc32")]
#[path = "arch/power/crc32_power8.rs"]
mod crc32_power8;
#[cfg(feature = "s390_crc32_vx")]
#[path = "arch/s390/crc32-vx.rs"]
mod crc32_vx;
#[cfg(feature = "x86_pclmulqdq_crc")]
#[path = "arch/x86/crc32_fold_pclmulqdq_tpl.rs"]
mod crc32_fold_pclmulqdq_tpl;
#[cfg(feature = "x86_vpclmulqdq_crc")]
#[path = "arch/x86/crc32_fold_vpclmulqdq_tpl.rs"]
mod crc32_fold_vpclmulqdq_tpl;
#[cfg(feature = "x86_pclmulqdq_crc")]
#[path = "arch/x86/crc32_pclmulqdq.rs"]
mod crc32_pclmulqdq;
#[cfg(feature = "x86_pclmulqdq_crc")]
#[path = "arch/x86/crc32_pclmulqdq_tpl.rs"]
mod crc32_pclmulqdq_tpl;
#[cfg(feature = "x86_vpclmulqdq_crc")]
#[path = "arch/x86/crc32_vpclmulqdq.rs"]
mod crc32_vpclmulqdq;
#[cfg(feature = "riscv_crc32_zbc")]
#[path = "arch/riscv/crc32_zbc.rs"]
mod crc32_zbc;
#[doc(hidden)]
pub mod deflate;
mod deflate_fast;
mod deflate_huff;
#[cfg(not(feature = "no_medium_strategy"))]
mod deflate_medium;
pub mod deflate_p;
#[cfg(not(feature = "no_quick_strategy"))]
mod deflate_quick;
mod deflate_rle;
mod deflate_slow;
mod deflate_stored;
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
#[path = "arch/generic/generic_functions.rs"]
mod generic_functions;
#[cfg(feature = "with_gzfileop")]
mod gzguts;
#[cfg(feature = "with_gzfileop")]
mod gzlib;
#[cfg(feature = "with_gzfileop")]
mod gzread;
#[cfg(feature = "with_gzfileop")]
mod gzwrite;
mod infback;
mod inffast_tpl;
mod inffixed_tbl;
#[doc(hidden)]
pub mod inflate;
mod inflate_p;
#[doc(hidden)]
pub mod inftrees;
mod insert_string;
mod insert_string_roll;
mod insert_string_tpl;
#[cfg(feature = "loongarch_lasx")]
#[path = "arch/loongarch/lasxintrin_ext.rs"]
mod lasxintrin_ext;
#[cfg(all(feature = "loongarch_features", not(feature = "disable_runtime_cpu_detection")))]
#[path = "arch/loongarch/loongarch_features.rs"]
mod loongarch_features;
#[cfg(feature = "loongarch_features")]
#[path = "arch/loongarch/loongarch_functions.rs"]
mod loongarch_functions;
#[cfg(feature = "loongarch_lsx")]
#[path = "arch/loongarch/lsxintrin_ext.rs"]
mod lsxintrin_ext;
mod match_tpl;
#[cfg(feature = "arm_neon")]
#[path = "arch/arm/neon_intrins.rs"]
mod neon_intrins;
#[cfg(all(any(feature = "ppc_features", feature = "power_features"), not(feature = "disable_runtime_cpu_detection")))]
#[path = "arch/power/power_features.rs"]
mod power_features;
#[cfg(any(feature = "ppc_features", feature = "power_features"))]
#[path = "arch/power/power_functions.rs"]
mod power_functions;
#[cfg(feature = "power8_vsx_crc32")]
#[path = "arch/power/power_intrins.rs"]
mod power_intrins;
#[cfg(all(feature = "riscv_features", not(feature = "disable_runtime_cpu_detection")))]
#[path = "arch/riscv/riscv_features.rs"]
mod riscv_features;
#[cfg(feature = "riscv_features")]
#[path = "arch/riscv/riscv_functions.rs"]
mod riscv_functions;
#[cfg(all(feature = "s390_features", not(feature = "disable_runtime_cpu_detection")))]
#[path = "arch/s390/s390_features.rs"]
mod s390_features;
#[cfg(feature = "s390_features")]
#[path = "arch/s390/s390_functions.rs"]
mod s390_functions;
#[cfg(feature = "arm_simd")]
#[path = "arch/arm/slide_hash_armv6.rs"]
mod slide_hash_armv6;
#[cfg(feature = "x86_avx2")]
#[path = "arch/x86/slide_hash_avx2.rs"]
mod slide_hash_avx2;
#[path = "arch/generic/slide_hash_c.rs"]
mod slide_hash_c;
#[cfg(feature = "loongarch_lasx")]
#[path = "arch/loongarch/slide_hash_lasx.rs"]
mod slide_hash_lasx;
#[cfg(feature = "loongarch_lsx")]
#[path = "arch/loongarch/slide_hash_lsx.rs"]
mod slide_hash_lsx;
#[cfg(feature = "arm_neon")]
#[path = "arch/arm/slide_hash_neon.rs"]
mod slide_hash_neon;
#[cfg(feature = "power8_vsx")]
#[path = "arch/power/slide_hash_power8.rs"]
mod slide_hash_power8;
#[cfg(feature = "riscv_rvv")]
#[path = "arch/riscv/slide_hash_rvv.rs"]
mod slide_hash_rvv;
#[cfg(feature = "x86_sse2")]
#[path = "arch/x86/slide_hash_sse2.rs"]
mod slide_hash_sse2;
#[cfg(feature = "ppc_vmx")]
#[path = "arch/power/slide_hash_vmx.rs"]
mod slide_hash_vmx;
#[cfg(any(feature = "ppc_vmx", feature = "power8_vsx"))]
#[path = "arch/power/slide_ppc_tpl.rs"]
mod slide_ppc_tpl;
#[doc(hidden)]
pub mod trees;
mod trees_emit;
mod trees_tbl;
mod uncompr;
#[cfg(all(feature = "x86_features", not(feature = "disable_runtime_cpu_detection")))]
#[path = "arch/x86/x86_features.rs"]
mod x86_features;
#[cfg(feature = "x86_features")]
#[path = "arch/x86/x86_functions.rs"]
mod x86_functions;
#[cfg(all(target_arch = "x86", feature = "x86_sse2", not(feature = "without_chorba")))]
#[path = "arch/x86/x86_intrins.rs"]
mod x86_intrins;
pub mod zconf;
pub mod zlib;
pub mod zmemory;
#[doc(hidden)]
pub mod zutil_p;
