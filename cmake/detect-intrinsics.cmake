# detect-intrinsics.cmake -- Detect compiler intrinsics support
# Licensed under the Zlib license, see LICENSE.md for details

macro(check_armv8_compiler_flag)
    # Check whether compiler supports ARMv8 inline asm
    check_target_feature(crc HAVE_ARMV8_INLINE_ASM)
    # Check whether compiler supports ARMv8 intrinsics
    check_target_feature(crc HAVE_ARMV8_INTRIN)
endmacro()

macro(check_armv8_pmull_eor3_compiler_flag)
    # Check whether compiler supports ARMv8 PMULL + EOR3 intrinsics
    check_target_feature(aes,sha3 HAVE_ARMV8_PMULL_EOR3_INTRIN)
endmacro()

macro(check_armv6_compiler_flag)
    # Check whether compiler supports ARMv6 inline asm
    check_target_feature(v6 HAVE_ARMV6_INLINE_ASM)
endmacro()

macro(check_avx512_intrinsics)
    # Check whether compiler supports AVX512 intrinsics
    check_target_feature(avx512f,avx512dq,avx512bw,avx512vl,bmi2 HAVE_AVX512_INTRIN)
endmacro()

macro(check_avx2vnni_intrinsics)
    # Check whether compiler supports AVX2vnni intrinsics
    check_target_feature(avx2,avxvnni,bmi1,bmi2 HAVE_AVX2VNNI_INTRIN)
endmacro()

macro(check_avx512vnni_intrinsics)
    # Check whether compiler supports AVX512vnni intrinsics
    check_target_feature(avx512f,avx512dq,avx512bw,avx512vl,avx512vnni,bmi2 HAVE_AVX512VNNI_INTRIN)
endmacro()

macro(check_avx2_intrinsics)
    # Check whether compiler supports AVX2 intrinics
    check_target_feature(avx2,bmi2 HAVE_AVX2_INTRIN)
endmacro()

macro(check_neon_compiler_flag)
    # Check whether compiler supports NEON flag
    check_target_feature(neon NEON_AVAILABLE)
endmacro()

macro(check_neon_ld4_intrinsics)
    # Check whether compiler supports loading 4 neon vecs into a register range
    check_target_feature(neon NEON_HAS_LD4)
endmacro()

macro(check_neon_dotprod_compiler_flag)
    check_target_feature(dotprod NEON_HAS_DOTPROD)
endmacro()

macro(check_pclmulqdq_intrinsics)
    # Check whether compiler supports PCLMULQDQ intrinsics
    if(NOT (APPLE AND ARCH_32BIT))
        # The pclmul code currently crashes on Mac in 32bit mode. Avoid for now.
        check_target_feature(pclmulqdq HAVE_PCLMULQDQ_INTRIN)
    else()
        set(HAVE_PCLMULQDQ_INTRIN OFF)
    endif()
endmacro()

macro(check_vpclmulqdq_intrinsics)
    # Check whether compiler supports VPCLMULQDQ intrinsics
    if(NOT (APPLE AND ARCH_32BIT))
        check_target_feature(vpclmulqdq,avx2 HAVE_VPCLMULQDQ_INTRIN)
    else()
        set(HAVE_VPCLMULQDQ_INTRIN OFF)
    endif()
endmacro()

macro(check_msa_intrinsics)
    # Check if compiler supports MSA
    check_target_feature(msa HAVE_MSA_INTRIN)
endmacro()

macro(check_ppc_intrinsics)
    # Check if compiler supports AltiVec
    check_target_feature(altivec HAVE_ALTIVEC)

    # Check if we have what we need for AltiVec optimizations
    check_target_feature(altivec HAVE_VMX)
endmacro()

macro(check_power8_intrinsics)
    # Check if we have what we need for POWER8 optimizations
    check_target_feature(power8-vector HAVE_POWER8_INTRIN)
endmacro()

macro(check_rvv_intrinsics)
    # Check whether compiler supports RVV
    check_target_feature(v HAVE_RVV_INTRIN)
endmacro()

macro(check_riscv_zbc_ext)
    # Check whether compiler supports RISC-V Zbc inline asm
    # gcc-11 / clang-14 at least
    check_target_feature(zbc HAVE_RISCV_ZBC)
endmacro()

macro(check_s390_intrinsics)
    check_target_feature(vector HAVE_S390_INTRIN)
endmacro()

macro(check_power9_intrinsics)
    # Check if we have what we need for POWER9 optimizations
    check_target_feature(power9-vector HAVE_POWER9_INTRIN)
endmacro()

macro(check_sse2_intrinsics)
    # Check whether compiler supports SSE2 intrinsics
    check_target_feature(sse2 HAVE_SSE2_INTRIN)
endmacro()

macro(check_ssse3_intrinsics)
    # Check whether compiler supports SSSE3 intrinsics
    check_target_feature(ssse3 HAVE_SSSE3_INTRIN)
endmacro()

macro(check_sse41_intrinsics)
    # Check whether compiler supports SSE4.1 intrinsics
    check_target_feature(sse4.1 HAVE_SSE41_INTRIN)
endmacro()

macro(check_sse42_intrinsics)
    # Check whether compiler supports SSE4.2 intrinsics
    check_target_feature(sse4.2 HAVE_SSE42_INTRIN)
endmacro()

macro(check_s390_vx_intrinsics)
    # Check whether compiler supports S390 VX intrinsics
    check_target_feature(vector HAVE_S390_VX_INTRIN)
endmacro()

macro(check_la64_crc_intrinsics)
    # Check whether compiler supports "crc" intrinsic
    check_target_feature(lsx HAVE_LA64_CRC_INTRIN)
endmacro()

macro(check_lsx_intrinsics)
    # Check whether compiler supports LSX intrinsics
    check_target_feature(lsx HAVE_LSX_INTRIN)
endmacro()

macro(check_lasx_intrinsics)
    # Check whether compiler supports LASX intrinsics
    check_target_feature(lasx HAVE_LASX_INTRIN)
endmacro()
