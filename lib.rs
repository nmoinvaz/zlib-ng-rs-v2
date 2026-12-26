//! Rust translation of zlib. This is an altered version of zlib, not the original software.
//! See the copyright notice in zlib.rs.

/* The compiler has no stable inline assembly for MIPS. */
#![cfg_attr(feature = "mips_msa", feature(asm_experimental_arch))]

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
#[cfg(feature = "x86_avx2vnni")]
#[path = "arch/x86/adler32_avx2_vnni.rs"]
mod adler32_avx2_vnni;
#[path = "arch/generic/adler32_c.rs"]
mod adler32_c;
#[cfg(feature = "loongarch_lasx")]
#[path = "arch/loongarch/adler32_lasx.rs"]
mod adler32_lasx;
#[cfg(feature = "loongarch_lsx")]
#[path = "arch/loongarch/adler32_lsx.rs"]
mod adler32_lsx;
#[cfg(feature = "mips_msa")]
#[path = "arch/mips/adler32_msa.rs"]
mod adler32_msa;
#[cfg(feature = "arm_neon_dotprod")]
#[path = "arch/arm/adler32_neon_dotprod.rs"]
mod adler32_neon_dotprod;
#[cfg(feature = "arm_neon")]
#[path = "arch/arm/adler32_neon_tpl.rs"]
mod adler32_neon_tpl;
pub mod adler32_p;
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
#[cfg(feature = "arm_features")]
#[path = "arch/arm/arm_natives.rs"]
mod arm_natives;
#[cfg(any(feature = "arm_neon", feature = "loongarch_lsx", feature = "x86_ssse3"))]
#[path = "arch/shared/chunk_128bit_perm_idx_lut.rs"]
mod chunk_128bit_perm_idx_lut;
#[cfg(any(feature = "loongarch_lasx", feature = "x86_avx2"))]
#[path = "arch/shared/chunk_256bit_perm_idx_lut.rs"]
mod chunk_256bit_perm_idx_lut;
#[cfg(any(feature = "arm_neon", feature = "loongarch_lsx", feature = "x86_avx2", feature = "x86_ssse3"))]
#[path = "arch/shared/chunk_permute_table.rs"]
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
#[cfg(feature = "x86_avx2")]
#[path = "arch/x86/compare256_avx2.rs"]
mod compare256_avx2;
#[cfg(feature = "x86_avx512")]
#[path = "arch/x86/compare256_avx512.rs"]
mod compare256_avx512;
#[path = "arch/generic/compare256_c.rs"]
mod compare256_c;
#[cfg(feature = "loongarch_lasx")]
#[path = "arch/loongarch/compare256_lasx.rs"]
mod compare256_lasx;
#[cfg(feature = "loongarch_lsx")]
#[path = "arch/loongarch/compare256_lsx.rs"]
mod compare256_lsx;
#[cfg(feature = "arm_neon")]
#[path = "arch/arm/compare256_neon.rs"]
mod compare256_neon;
#[cfg(feature = "power9")]
#[path = "arch/power/compare256_power9.rs"]
mod compare256_power9;
pub mod compare256_rle;
#[cfg(feature = "riscv_rvv")]
#[path = "arch/riscv/compare256_rvv.rs"]
mod compare256_rvv;
#[cfg(feature = "x86_sse2")]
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
#[cfg(feature = "arm_crc32")]
#[path = "arch/arm/crc32_armv8_p.rs"]
mod crc32_armv8_p;
#[cfg(feature = "arm_pmull_eor3")]
#[path = "arch/arm/crc32_armv8_pmull_eor3.rs"]
mod crc32_armv8_pmull_eor3;
#[path = "arch/generic/crc32_braid_c.rs"]
mod crc32_braid_c;
mod crc32_braid_comb;
#[doc(hidden)]
pub mod crc32_braid_comb_p;
#[doc(hidden)]
pub mod crc32_braid_p;
mod crc32_braid_tbl;
#[cfg(not(feature = "without_chorba"))]
#[path = "arch/generic/crc32_chorba_c.rs"]
mod crc32_chorba_c;
mod crc32_chorba_p;
#[cfg(feature = "x86_sse2")]
#[path = "arch/x86/crc32_chorba_sse2.rs"]
mod crc32_chorba_sse2;
#[cfg(feature = "x86_sse41")]
#[path = "arch/x86/crc32_chorba_sse41.rs"]
mod crc32_chorba_sse41;
#[cfg(feature = "power8_vsx_crc32")]
#[path = "arch/power/crc32_constants.rs"]
mod crc32_constants;
#[cfg(any(feature = "arm_crc32", feature = "loongarch_crc"))]
#[path = "arch/shared/crc32_hw_common_tpl.rs"]
mod crc32_hw_common_tpl;
#[cfg(any(feature = "arm_crc32", feature = "loongarch_crc"))]
#[path = "arch/shared/crc32_hw_copy_impl_tpl.rs"]
mod crc32_hw_copy_impl_tpl;
#[cfg(feature = "loongarch_crc")]
#[path = "arch/loongarch/crc32_la.rs"]
mod crc32_la;
mod crc32_p;
#[cfg(feature = "x86_pclmulqdq_crc")]
#[path = "arch/x86/crc32_pclmulqdq_tpl.rs"]
mod crc32_pclmulqdq_tpl;
#[cfg(feature = "power8_vsx_crc32")]
#[path = "arch/power/crc32_power8.rs"]
mod crc32_power8;
#[cfg(feature = "s390_vx")]
#[path = "arch/s390/crc32_vx.rs"]
mod crc32_vx;
#[cfg(feature = "x86_pclmulqdq_crc")]
#[path = "arch/x86/crc32_pclmulqdq.rs"]
mod crc32_pclmulqdq;
#[cfg(feature = "x86_vpclmulqdq_avx2")]
#[path = "arch/x86/crc32_vpclmulqdq_avx2.rs"]
mod crc32_vpclmulqdq_avx2;
#[cfg(feature = "x86_vpclmulqdq_avx512")]
#[path = "arch/x86/crc32_vpclmulqdq_avx512.rs"]
mod crc32_vpclmulqdq_avx512;
#[cfg(feature = "riscv_crc32_zbc")]
#[path = "arch/riscv/crc32_zbc.rs"]
mod crc32_zbc;
#[doc(hidden)]
pub mod deflate;
mod deflate_fast;
mod deflate_huff;
#[cfg(not(feature = "no_medium_strategy"))]
mod deflate_medium;
#[cfg(not(feature = "no_medium_strategy"))]
mod deflate_medium_tpl;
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
mod inflate_buffers;
mod inflate_p;
#[doc(hidden)]
pub mod inftrees;
mod insert_string;
pub mod insert_string_p;
#[cfg(feature = "loongarch_lasx")]
#[path = "arch/loongarch/lasxintrin_ext.rs"]
mod lasxintrin_ext;
#[cfg(all(feature = "loongarch_features", not(feature = "disable_runtime_cpu_detection")))]
#[path = "arch/loongarch/loongarch_features.rs"]
mod loongarch_features;
#[cfg(feature = "loongarch_features")]
#[path = "arch/loongarch/loongarch_functions.rs"]
mod loongarch_functions;
#[cfg(feature = "loongarch_features")]
#[path = "arch/loongarch/loongarch_natives.rs"]
mod loongarch_natives;
#[cfg(feature = "loongarch_lsx")]
#[path = "arch/loongarch/lsxintrin_ext.rs"]
mod lsxintrin_ext;
mod match_tpl;
#[cfg(all(feature = "mips_features", not(feature = "disable_runtime_cpu_detection")))]
#[path = "arch/mips/mips_features.rs"]
mod mips_features;
#[cfg(feature = "mips_features")]
#[path = "arch/mips/mips_functions.rs"]
mod mips_functions;
#[cfg(feature = "mips_features")]
#[path = "arch/mips/mips_natives.rs"]
mod mips_natives;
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
#[cfg(any(feature = "ppc_features", feature = "power_features"))]
#[path = "arch/power/power_natives.rs"]
mod power_natives;
#[cfg(all(feature = "riscv_features", not(feature = "disable_runtime_cpu_detection")))]
#[path = "arch/riscv/riscv_features.rs"]
mod riscv_features;
#[cfg(feature = "riscv_features")]
#[path = "arch/riscv/riscv_functions.rs"]
mod riscv_functions;
#[cfg(feature = "riscv_features")]
#[path = "arch/riscv/riscv_natives.rs"]
mod riscv_natives;
#[cfg(all(feature = "s390_features", not(feature = "disable_runtime_cpu_detection")))]
#[path = "arch/s390/s390_features.rs"]
mod s390_features;
#[cfg(feature = "s390_features")]
#[path = "arch/s390/s390_functions.rs"]
mod s390_functions;
#[cfg(feature = "s390_features")]
#[path = "arch/s390/s390_natives.rs"]
mod s390_natives;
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
#[cfg(feature = "mips_msa")]
#[path = "arch/mips/slide_hash_msa.rs"]
mod slide_hash_msa;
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
#[cfg(feature = "s390_vx")]
#[path = "arch/s390/slide_hash_vx.rs"]
mod slide_hash_vx;
#[cfg(any(feature = "ppc_vmx", feature = "power8_vsx"))]
#[path = "arch/power/slide_ppc_tpl.rs"]
mod slide_ppc_tpl;
#[doc(hidden)]
pub mod trees;
mod trees_emit;
mod trees_tbl;
mod uncompr;
#[cfg(feature = "s390_vx")]
#[path = "arch/s390/vx_intrins.rs"]
mod vx_intrins;
#[cfg(all(feature = "x86_features", not(feature = "disable_runtime_cpu_detection")))]
#[path = "arch/x86/x86_features.rs"]
mod x86_features;
#[cfg(feature = "x86_features")]
#[path = "arch/x86/x86_functions.rs"]
mod x86_functions;
#[cfg(all(target_arch = "x86", feature = "x86_sse2"))]
#[path = "arch/x86/x86_intrins.rs"]
mod x86_intrins;
#[cfg(feature = "x86_features")]
#[path = "arch/x86/x86_natives.rs"]
mod x86_natives;
pub mod zconf;
pub mod zlib;
pub mod zmemory;
#[doc(hidden)]
pub mod zutil_p;
