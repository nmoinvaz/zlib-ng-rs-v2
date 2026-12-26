cmake_minimum_required(VERSION 4.4)
message(STATUS "Using CMake version ${CMAKE_VERSION}")

# Parse the full version number from zlib.h.in and include in ZLIB_FULL_VERSION
file(READ ${CMAKE_CURRENT_SOURCE_DIR}/zlib.rs _zlib_h_contents)
string(REGEX REPLACE ".*const ZLIB_VERSION: &CStr = c\"([0-9]+.[0-9]+.[0-9]+).*\".*"
        "\\1" ZLIB_HEADER_VERSION ${_zlib_h_contents})
string(REGEX REPLACE ".*const ZLIBNG_VERSION: &CStr = c\"([-0-9A-Za-z.]+)\".*"
        "\\1" ZLIBNG_HEADER_VERSION ${_zlib_h_contents})
message(STATUS "ZLIB_HEADER_VERSION: ${ZLIB_HEADER_VERSION}")
message(STATUS "ZLIBNG_HEADER_VERSION: ${ZLIBNG_HEADER_VERSION}")

# CMake accepts only the value that its own version expects. This one is for 4.4 and 4.5.
if(NOT DEFINED CMAKE_EXPERIMENTAL_RUST)
    set(CMAKE_EXPERIMENTAL_RUST "b6fdddce-bf66-41a5-bc5f-077f6fa4d2a1")
endif()

project(zlib VERSION ${ZLIB_HEADER_VERSION} LANGUAGES C Rust)

include(cmake/rust.cmake)

include(CheckSymbolExists)
include(CheckFunctionExists)
include(CMakeDependentOption)
include(CMakePackageConfigHelpers)
include(CTest)
include(FeatureSummary)

# We need to enable C++ before trying to check for coverage
option(BUILD_TESTING "Build test binaries." ON) # Depends on CMP0077 (3.13)
if (DEFINED ZLIB_ENABLE_TESTS)
    message(DEPRECATION "ZLIB_ENABLE_TESTS is deprecated. Please use BUILD_TESTING instead.")
    if (NOT ZLIB_ENABLE_TESTS)
        set(BUILD_TESTING OFF)
    endif()
endif()
cmake_dependent_option(WITH_GTEST "Build gtest_zlib" ON "BUILD_TESTING" OFF)
cmake_dependent_option(WITH_FUZZERS "Build test/fuzz" OFF "BUILD_TESTING" OFF)
cmake_dependent_option(WITH_BENCHMARKS "Build test/benchmarks" OFF "BUILD_TESTING" OFF)

include(cmake/detect-arch.cmake)
include(cmake/detect-install-dirs.cmake)
include(cmake/detect-coverage.cmake)
include(cmake/detect-intrinsics.cmake)
include(cmake/detect-sanitizer.cmake)

if(CMAKE_TOOLCHAIN_FILE)
    message(STATUS "Using CMake toolchain: ${CMAKE_TOOLCHAIN_FILE}")
endif()

# Make sure we use an appropriate BUILD_TYPE by default, "Release" to be exact
# this should select the maximum generic optimisation on the current platform (i.e. -O3 for gcc/clang)
get_property(GENERATOR_IS_MULTI_CONFIG GLOBAL PROPERTY GENERATOR_IS_MULTI_CONFIG)
if(NOT GENERATOR_IS_MULTI_CONFIG)
    if(NOT CMAKE_BUILD_TYPE)
        set(CMAKE_BUILD_TYPE "Release" CACHE STRING
            "Choose the type of build, standard options are: Debug Release RelWithDebInfo MinSizeRel."
            FORCE)
        add_feature_info(CMAKE_BUILD_TYPE 1 "Build type: ${CMAKE_BUILD_TYPE} (default)")
    else()
        add_feature_info(CMAKE_BUILD_TYPE 1 "Build type: ${CMAKE_BUILD_TYPE} (selected)")
    endif()
endif()

#
# Options parsing
#
option(WITH_GZFILEOP "Compile with support for gzFile related functions" ON)
option(ZLIB_COMPAT "Compile with zlib compatible API" OFF)
option(ZLIB_ALIASES "Provide zlib compatible CMake targets" ON)
option(WITH_PIC "Compile static library with position independent code" OFF)
option(WITH_OPTIM "Build with optimisation" ON)
option(WITH_ALL_FALLBACKS "Build all generic fallback functions (Useful for Gbench)" OFF)
option(WITH_REDUCED_MEM "Reduced memory usage for special cases (reduces performance)" OFF)
option(WITH_NEW_STRATEGIES "Use new strategies" ON)
option(WITH_CRC32_CHORBA "Enable optimized CRC32 algorithm Chorba" ON)
option(WITH_NATIVE_INSTRUCTIONS
    "Instruct the compiler to use the full instruction set on this host (rustc -C target-cpu=native)" OFF)
option(WITH_RUNTIME_CPU_DETECTION "Build with runtime detection of CPU architecture" ON)
option(WITH_CODE_COVERAGE "Enable code coverage reporting" OFF)
option(WITH_INFLATE_STRICT "Build with strict inflate distance checking" OFF)
option(WITH_INFLATE_ALLOW_INVALID_DIST "Build with zero fill for inflate invalid distances" OFF)

set(ZLIB_SYMBOL_PREFIX "" CACHE STRING "Give this prefix to all publicly exported symbols.
Useful when embedding into a larger library.
Default is no prefix (empty prefix).")

# Add multi-choice option
set(WITH_SANITIZER OFF CACHE STRING "Enable sanitizer support")
set_property(CACHE WITH_SANITIZER PROPERTY STRINGS "OFF" "memory" "address" "undefined" "thread")

if(BASEARCH_ARM_FOUND)
    cmake_dependent_option(WITH_ARMV6 "Build with ARMv6 SIMD" ON ARCH_32BIT OFF)
    option(WITH_ARMV8 "Build with ARMv8 intrinsics" ON)
    option(WITH_NEON "Build with NEON intrinsics" ON)

    # Provided for backward compatibility
    if(DEFINED WITH_ACLE)
        set(WITH_ARMV8 ${WITH_ACLE})
    endif()
elseif(BASEARCH_MIPS_FOUND)
    option(WITH_MSA "Build with MSA optimizations for MIPS" ON)
elseif(BASEARCH_PPC_FOUND)
    option(WITH_ALTIVEC "Build with AltiVec (VMX) optimisations for PowerPC" ON)
    option(WITH_POWER8 "Build with optimisations for POWER8" ON)
    option(WITH_POWER9 "Build with optimisations for POWER9" ON)
elseif(BASEARCH_RISCV_FOUND)
    option(WITH_RVV "Build with RVV intrinsics" ON)
    option(WITH_RISCV_ZBC "Build with RISCV ZBC" ON)
elseif(BASEARCH_S360_FOUND)
    option(WITH_DFLTCC_DEFLATE "Build with DFLTCC intrinsics for compression on IBM Z" OFF)
    option(WITH_DFLTCC_INFLATE "Build with DFLTCC intrinsics for decompression on IBM Z" OFF)
    option(WITH_DFLTCC_ENV "Enable runtime DFLTCC enable/disable via the DFLTCC environment variable" OFF)
    option(WITH_S390_VX "Build with S390 VX intrinsics on IBM Z" ON)

    # Provided for backward compatibility
    if(DEFINED WITH_CRC32_VX)
        set(WITH_S390_VX ${WITH_CRC32_VX})
    endif()
elseif(BASEARCH_LOONGARCH_FOUND)
    option(WITH_CRC32_LA "Build with vectorized CRC32 on LoongArch" ON)
    option(WITH_LSX "Build with vectorized LSX on LoongArch" ON)
    cmake_dependent_option(WITH_LASX "Build with vectorized LASX on LoongArch" ON "WITH_LSX" OFF)
elseif(BASEARCH_E2K_FOUND)
    # Elbrus (e2k) is a VLIW architecture where performance is highly dependent on the compiler.
    # The e2k architecture versions are backward compatible: v4, v5 will work on v6 but with
    # less efficiency. It makes no sense to implement dynamic dispatching of functions - this will
    # lead to a decrease performance, not an increase.
    # Therefore the native build is used.

    set(WITH_NATIVE_INSTRUCTIONS ON)
    set(WITH_SSE2 ON)
    set(WITH_SSSE3 ON)
    set(WITH_SSE41 ON)
    set(WITH_SSE42 ON)

    if(ARCHVERSION LESS_EQUAL 5)
        set(NATIVEFLAG "-C target-feature=-avx,-pclmulqdq")
        set(WITH_PCLMULQDQ OFF)
    else()
        set(NATIVEFLAG "-C target-feature=-avx")
        set(WITH_PCLMULQDQ ON)
    endif()

    set(WITH_AVX2 OFF)
    set(WITH_AVX512 OFF)
    set(WITH_AVX512VNNI OFF)
    set(WITH_VPCLMULQDQ OFF)
elseif(BASEARCH_X86_FOUND)
    option(WITH_SSE2 "Build with SSE2" ON)
    cmake_dependent_option(WITH_SSSE3 "Build with SSSE3" ON "WITH_SSE2" OFF)
    cmake_dependent_option(WITH_SSE41 "Build with SSE41" ON "WITH_SSSE3" OFF)
    cmake_dependent_option(WITH_SSE42 "Build with SSE42" ON "WITH_SSE41" OFF)
    cmake_dependent_option(WITH_PCLMULQDQ "Build with PCLMULQDQ" ON "WITH_SSE42" OFF)
    cmake_dependent_option(WITH_AVX2 "Build with AVX2" ON "WITH_SSE42" OFF)
    cmake_dependent_option(WITH_AVX2VNNI "Build with AVX VNNI extensions" ON "WITH_AVX2" OFF)
    cmake_dependent_option(WITH_AVX512 "Build with AVX512" ON "WITH_AVX2" OFF)
    cmake_dependent_option(WITH_AVX512VNNI "Build with AVX512 VNNI extensions" ON "WITH_AVX512" OFF)
    cmake_dependent_option(WITH_VPCLMULQDQ "Build with VPCLMULQDQ" ON "WITH_PCLMULQDQ;WITH_AVX2" OFF)
endif()

option(INSTALL_UTILS "Copy minigzip, minideflate and zran during install" OFF)

mark_as_advanced(FORCE
    ZLIB_SYMBOL_PREFIX
    WITH_REDUCED_MEM
    WITH_CRC32_CHORBA
    WITH_ALL_FALLBACKS
    WITH_ARMV8 WITH_NEON
    WITH_ARMV6
    WITH_DFLTCC_DEFLATE
    WITH_DFLTCC_INFLATE
    WITH_S390_VX
    WITH_AVX2 WITH_SSE2
    WITH_SSSE3 WITH_SSE41 WITH_SSE42
    WITH_PCLMULQDQ
    WITH_ALTIVEC
    WITH_POWER8
    WITH_POWER9
    WITH_RVV
    WITH_RISCV_ZBC
    WITH_CRC32_LA
    WITH_LSX
    WITH_LASX
    WITH_INFLATE_STRICT
    WITH_INFLATE_ALLOW_INVALID_DIST
    INSTALL_UTILS
    )

if(ZLIB_COMPAT)
    add_feature(zlib_compat)
    set(WITH_GZFILEOP ON)
    set(SUFFIX "")
    set(ZLIB_FULL_VERSION ${ZLIB_HEADER_VERSION}.zlib-ng)
    set(EXPORT_NAME ZLIB)
else()
    set(SUFFIX "-ng")
    set(ZLIB_FULL_VERSION ${ZLIBNG_HEADER_VERSION})
    set(EXPORT_NAME zlib-ng)
endif()

if(WITH_GZFILEOP)
    add_feature(with_gzfileop)
endif()

if(NOT WITH_CRC32_CHORBA)
    add_feature(without_chorba)
endif()

# Set native march/mcpu
if(WITH_NATIVE_INSTRUCTIONS)
    if(NATIVE_ARCH_OVERRIDE)
        message(STATUS "WARNING: WITH_NATIVE_INSTRUCTIONS enabled, but running with NATIVE_ARCH_OVERRIDE: ${NATIVE_ARCH_OVERRIDE}")
        set(NATIVEFLAG "${NATIVE_ARCH_OVERRIDE}")
    elseif(NOT BASEARCH_E2K_FOUND)
        set(NATIVEFLAG "-C target-cpu=native")
    endif()
    if(NATIVEFLAG)
        # Apply flags to all source files and compilation checks
        string(APPEND CMAKE_Rust_FLAGS " ${NATIVEFLAG}")
        set(WITH_RUNTIME_CPU_DETECTION OFF)
    else()
        message(STATUS "Ignoring WITH_NATIVE_INSTRUCTIONS; not implemented yet on this configuration")
        set(WITH_NATIVE_INSTRUCTIONS OFF)
    endif()
endif()

# Compile without functable or CPU detection
if(NOT WITH_RUNTIME_CPU_DETECTION)
    add_feature(disable_runtime_cpu_detection)
endif()

# Set code coverage compiler flags
if(WITH_CODE_COVERAGE)
    add_code_coverage()
endif()

#
# Check for strerror
#
check_function_exists(strerror HAVE_STRERROR)
if(NOT HAVE_STRERROR)
    add_feature(no_strerror)
endif()

#
# Check whether a sanitizer was requested
#
message(STATUS "Checking for sanitizer option")

string(TOLOWER "${WITH_SANITIZER}" WITH_SANITIZER)
if(NOT WITH_SANITIZER)
    message(STATUS " sanitizer not enabled")
elseif(WITH_SANITIZER STREQUAL "address")
    add_address_sanitizer()
elseif(WITH_SANITIZER STREQUAL "memory")
    add_memory_sanitizer()
elseif(WITH_SANITIZER STREQUAL "thread")
    add_thread_sanitizer()
elseif(WITH_SANITIZER STREQUAL "undefined")
    add_undefined_sanitizer()
else()
    message(FATAL_ERROR "Unknown WITH_SANITIZER option: '${WITH_SANITIZER}'\n"
                    "WITH_SANITIZER must be one of: 'memory', 'address', 'undefined', 'thread'")
endif()

add_debug_feature(zlib_debug)

#
# Enable deflate_quick at level 1
#
if(NOT WITH_NEW_STRATEGIES)
    add_feature(no_quick_strategy)
endif()
#
# Enable deflate_medium at level 4-6
#
if(NOT WITH_NEW_STRATEGIES)
    add_feature(no_medium_strategy)
endif()
#
# Enable inflate compilation options
#
if(WITH_INFLATE_STRICT)
    add_feature(inflate_strict)
    message(STATUS "Inflate strict distance checking enabled")
endif()
if(WITH_INFLATE_ALLOW_INVALID_DIST)
    add_feature(inflate_allow_invalid_distance_toofar_arrr)
    message(STATUS "Inflate zero data for invalid distances enabled")
endif()
#
# Enable reduced memory configuration
#
if(WITH_REDUCED_MEM)
    add_feature(with_reduced_mem)
    message(STATUS "Configured for reduced memory environment")
endif()

set(GENERIC_ARCHDIR "arch/generic")

set(ZLIB_ARCH_SRCS)
set(ZLIB_ARCH_HDRS ${GENERIC_ARCHDIR}/generic_functions.rs)

if(BASEARCH_ARM_FOUND)
    set(ARCHDIR "arch/arm")
elseif(BASEARCH_MIPS_FOUND)
    set(ARCHDIR "arch/mips")
elseif(BASEARCH_PPC_FOUND)
    set(ARCHDIR "arch/power")
elseif(BASEARCH_RISCV_FOUND)
    set(ARCHDIR "arch/riscv")
elseif(BASEARCH_S360_FOUND)
    set(ARCHDIR "arch/s390")
elseif(BASEARCH_LOONGARCH_FOUND)
    set(ARCHDIR "arch/loongarch")
elseif(BASEARCH_E2K_FOUND)
    set(ARCHDIR "arch/x86")
elseif(BASEARCH_X86_FOUND)
    set(ARCHDIR "arch/x86")
    if(ARCH_32BIT)
        add_feature_info(SSE2 1 "Support the SSE2 instruction set")
    endif()
else()
    set(ARCHDIR ${GENERIC_ARCHDIR})
    message(STATUS "No optimized architecture: using ${ARCHDIR}")
endif()

if(WITH_OPTIM)
    add_feature(with_optim)
    if(BASEARCH_ARM_FOUND)
        add_feature(arm_features)
        list(APPEND ZLIB_ARCH_HDRS ${ARCHDIR}/arm_functions.rs)
        if(WITH_RUNTIME_CPU_DETECTION)
            list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/arm_features.rs)
        endif()

        if(WITH_NEON)
            check_neon_compiler_flag()
            if(NEON_AVAILABLE)
                add_feature(arm_neon)
                string(APPEND CMAKE_Rust_FLAGS " -C target-feature=+neon")
                set(NEON_SRCS ${ARCHDIR}/adler32_neon.rs ${ARCHDIR}/chunkset_neon.rs
                    ${ARCHDIR}/compare256_neon.rs ${ARCHDIR}/slide_hash_neon.rs)
                list(APPEND ZLIB_ARCH_SRCS ${NEON_SRCS})
                add_feature_info(NEON_ADLER32 1 "Support NEON instructions in adler32")
                add_feature_info(NEON_SLIDEHASH 1 "Support NEON instructions in slide_hash")
                check_neon_ld4_intrinsics()
                if(NEON_HAS_LD4)
                    add_feature(arm_neon_hasld4)
                endif()

                check_neon_dotprod_compiler_flag()
                if(NEON_HAS_DOTPROD AND ARCH_64BIT)
                    add_feature(arm_neon_dotprod)
                    set(NEON_DOTPROD_SRCS ${ARCHDIR}/adler32_neon_dotprod.rs)
                    list(APPEND ZLIB_ARCH_SRCS ${NEON_DOTPROD_SRCS})
                    add_feature_info(NEON_DOTPROD_ADLER32 1 "Support NEON DotProd instructions in adler32")
                endif()
            else()
                set(WITH_NEON OFF)
            endif()
        endif()
        if(WITH_ARMV6)
            check_armv6_compiler_flag()
            if(HAVE_ARMV6_INLINE_ASM)
                add_feature(arm_simd)
                set(ARMV6_SRCS ${ARCHDIR}/slide_hash_armv6.rs)
                list(APPEND ZLIB_ARCH_SRCS ${ARMV6_SRCS})
                add_feature_info(ARMV6 1 "Support ARMv6 SIMD instructions in slide_hash")
            else()
                set(WITH_ARMV6 OFF)
            endif()
        else()
            set(WITH_ARMV6 OFF)
        endif()
        if(WITH_ARMV8)
            check_armv8_compiler_flag()
            if(HAVE_ARMV8_INLINE_ASM OR HAVE_ARMV8_INTRIN)
                add_feature(arm_crc32)
                string(APPEND CMAKE_Rust_FLAGS " -C target-feature=+crc")
                set(ARMV8_SRCS ${ARCHDIR}/crc32_armv8.rs)
                list(APPEND ZLIB_ARCH_SRCS ${ARMV8_SRCS})
                add_feature_info(ARMV8_CRC 1 "Support ARMv8 optimized CRC hash generation")
                if(HAVE_ARMV8_INTRIN)
                    add_feature(arm_crc32_intrin)
                endif()

                # Check for PMULL support (requires NEON too)
                if(WITH_NEON AND NEON_AVAILABLE)
                    check_armv8_pmull_eor3_compiler_flag()
                    if(HAVE_ARMV8_PMULL_EOR3_INTRIN)
                        add_feature(arm_pmull_eor3)
                        set(PCMULLEOR3_SRCS ${ARCHDIR}/crc32_armv8_pmull_eor3.rs)
                        list(APPEND ZLIB_ARCH_SRCS ${PCMULLEOR3_SRCS})
                        add_feature_info(ARMV8_PMULL_EOR3 1 "Support ARMv8 PMULL + EOR3 instructions for CRC")
                    endif()
                endif()
            else()
                set(WITH_ARMV8 OFF)
            endif()
        else()
            set(WITH_ARMV8 OFF)
        endif()
    elseif(BASEARCH_MIPS_FOUND)
        if(WITH_MSA)
            check_msa_intrinsics()

            if(HAVE_MSA_INTRIN)
                add_feature(mips_features)

                list(APPEND ZLIB_ARCH_HDRS ${ARCHDIR}/mips_functions.rs)

                if(WITH_RUNTIME_CPU_DETECTION)
                    list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/mips_features.rs)
                endif()

                add_feature(mips_msa)
                set(MIPS_SRCS ${ARCHDIR}/adler32_msa.rs ${ARCHDIR}/slide_hash_msa.rs)
                list(APPEND ZLIB_ARCH_SRCS ${MIPS_SRCS})
                add_feature_info(MSA 1 "Support the MSA instruction set")
            endif()
        endif()
    elseif(BASEARCH_PPC_FOUND)
        # Common arch detection code
        if(WITH_ALTIVEC)
            check_ppc_intrinsics()
        endif()
        if(WITH_POWER8)
            check_power8_intrinsics()
        endif()
        if(WITH_POWER9)
            check_power9_intrinsics()
        endif()
        if(HAVE_POWER8_INTRIN OR HAVE_POWER9_INTRIN)
            add_feature(power_features)
        endif()
        if(HAVE_VMX OR HAVE_POWER8_INTRIN OR HAVE_POWER9_INTRIN)
            list(APPEND ZLIB_ARCH_HDRS ${ARCHDIR}/power_functions.rs)
            if(WITH_RUNTIME_CPU_DETECTION)
                list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/power_features.rs)
            endif()
        endif()
        # VMX specific options and files
        if(WITH_ALTIVEC)
            if(HAVE_VMX)
                add_feature(ppc_features)
                if(HAVE_ALTIVEC)
                    add_feature(ppc_vmx)
                    set(PPC_SRCS ${ARCHDIR}/adler32_vmx.rs ${ARCHDIR}/slide_hash_vmx.rs)
                    list(APPEND ZLIB_ARCH_SRCS ${PPC_SRCS})
                    add_feature_info(ALTIVEC 1 "Support the AltiVec instruction set")
                else()
                    set(WITH_ALTIVEC OFF)
                endif()
            endif()
        endif()
        # Power8 specific options and files
        if(WITH_POWER8)
            if(HAVE_POWER8_INTRIN)
                add_feature(power8_vsx)
                set(POWER8_SRCS ${ARCHDIR}/adler32_power8.rs ${ARCHDIR}/chunkset_power8.rs ${ARCHDIR}/slide_hash_power8.rs)
                if(ARCH_64BIT)
                    add_feature(power8_vsx_crc32)
                    list(APPEND POWER8_SRCS ${ARCHDIR}/crc32_power8.rs)
                endif()
                list(APPEND ZLIB_ARCH_SRCS ${POWER8_SRCS})
            else()
                set(WITH_POWER8 OFF)
            endif()
        endif()
        # Power9 specific options and files
        if(WITH_POWER9)
            if(HAVE_POWER9_INTRIN)
                add_feature(power9)
                set(POWER9_SRCS ${ARCHDIR}/compare256_power9.rs)
                list(APPEND ZLIB_ARCH_SRCS ${POWER9_SRCS})
            else()
                set(WITH_POWER9 OFF)
            endif()
        endif()
    elseif(BASEARCH_RISCV_FOUND)
        if(WITH_RVV OR WITH_RISCV_ZBC)
            add_feature(riscv_features)
            list(APPEND ZLIB_ARCH_HDRS ${ARCHDIR}/riscv_functions.rs)
            if(WITH_RUNTIME_CPU_DETECTION)
                list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/riscv_features.rs)
            endif()
        endif()
        if(WITH_RVV)
            check_rvv_intrinsics()
            if(HAVE_RVV_INTRIN)
                add_feature(riscv_rvv)
                set(RVV_SRCS ${ARCHDIR}/adler32_rvv.rs ${ARCHDIR}/chunkset_rvv.rs ${ARCHDIR}/compare256_rvv.rs ${ARCHDIR}/slide_hash_rvv.rs)
                list(APPEND ZLIB_ARCH_SRCS ${RVV_SRCS})
            else()
                set(WITH_RVV OFF)
            endif()
        endif()
        if(WITH_RISCV_ZBC)
            check_riscv_zbc_ext()
            if(HAVE_RISCV_ZBC)
                add_feature(riscv_crc32_zbc)
                set(ZBC_SRCS ${ARCHDIR}/crc32_zbc.rs)
                list(APPEND ZLIB_ARCH_SRCS ${ZBC_SRCS})
                add_feature_info(RISCV_ZBC 1 "Support RISC-V Zbc extension for CRC32")
            else()
                set(WITH_RISCV_ZBC OFF)
            endif()
        endif()
    elseif(BASEARCH_S360_FOUND)
        check_s390_intrinsics()
        if(HAVE_S390_INTRIN)
            add_feature(s390_features)
            list(APPEND ZLIB_ARCH_HDRS ${ARCHDIR}/s390_functions.rs)
            if(WITH_RUNTIME_CPU_DETECTION)
                list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/s390_features.rs)
            endif()
        endif()
        if(WITH_DFLTCC_DEFLATE)
            add_feature(s390_dfltcc_deflate)
            list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/dfltcc_deflate.rs)
        endif()
        if(WITH_DFLTCC_INFLATE)
            add_feature(s390_dfltcc_inflate)
            list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/dfltcc_inflate.rs)
        endif()
        if(WITH_DFLTCC_DEFLATE OR WITH_DFLTCC_INFLATE)
            list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/dfltcc_common.rs)
            if(WITH_DFLTCC_ENV)
                add_feature(dfltcc_env)
                # glibc requires _GNU_SOURCE; musl exposes it without but ignores the macro harmlessly
                set(CMAKE_REQUIRED_DEFINITIONS -D_GNU_SOURCE)
                check_symbol_exists(secure_getenv "stdlib.h" HAVE_SECURE_GETENV)
                set(CMAKE_REQUIRED_DEFINITIONS)
                if(HAVE_SECURE_GETENV)
                    add_feature(have_secure_getenv)
                endif()
            endif()
        endif()
        if(WITH_S390_VX)
            check_s390_vx_intrinsics()
            if(HAVE_S390_VX_INTRIN)
                add_feature(s390_vx)
                if(NOT HAVE_S390_INTRIN)
                    add_feature(s390_features)
                    list(APPEND ZLIB_ARCH_HDRS ${ARCHDIR}/s390_functions.rs)
                    if(WITH_RUNTIME_CPU_DETECTION)
                        list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/s390_features.rs)
                    endif()
                endif()
                set(S390_VX_SRCS ${ARCHDIR}/crc32_vx.rs ${ARCHDIR}/slide_hash_vx.rs)
                list(APPEND ZLIB_ARCH_SRCS ${S390_VX_SRCS})
                add_feature_info(S390_VX 1 "S390 Vector Extension optimizations")
            else()
                set(WITH_S390_VX OFF)
            endif()
        endif()
    elseif(BASEARCH_LOONGARCH_FOUND)
        add_feature(loongarch_features)
        list(APPEND ZLIB_ARCH_HDRS ${ARCHDIR}/loongarch_functions.rs)
        if(WITH_RUNTIME_CPU_DETECTION)
            list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/loongarch_features.rs)
        endif()

        if(WITH_CRC32_LA)
            check_la64_crc_intrinsics()
            if(HAVE_LA64_CRC_INTRIN)
                add_feature(loongarch_crc)
                set(CRC32_LA_SRCS ${ARCHDIR}/crc32_la.rs)
                list(APPEND ZLIB_ARCH_SRCS ${CRC32_LA_SRCS})
            else()
                set(WITH_CRC32_LA OFF)
            endif()
        endif()

        if(WITH_LSX)
            check_lsx_intrinsics()
            if(HAVE_LSX_INTRIN)
                add_feature(loongarch_lsx)
                set(LSX_SRCS ${ARCHDIR}/adler32_lsx.rs ${ARCHDIR}/chunkset_lsx.rs ${ARCHDIR}/compare256_lsx.rs ${ARCHDIR}/slide_hash_lsx.rs)
                list(APPEND ZLIB_ARCH_SRCS ${LSX_SRCS})
            else()
                set(HAVE_LSX_INTRIN OFF)
            endif()
        endif()

        if(WITH_LASX)
            check_lasx_intrinsics()
            if(HAVE_LASX_INTRIN AND HAVE_LSX_INTRIN)
                add_feature(loongarch_lasx)
                set(LASX_SRCS ${ARCHDIR}/adler32_lasx.rs ${ARCHDIR}/chunkset_lasx.rs ${ARCHDIR}/compare256_lasx.rs ${ARCHDIR}/slide_hash_lasx.rs)
                list(APPEND ZLIB_ARCH_SRCS ${LASX_SRCS})
            else()
                set(HAVE_LASX_INTRIN OFF)
            endif()
        endif()
    elseif(BASEARCH_X86_FOUND OR BASEARCH_E2K_FOUND)
        add_feature(x86_features)
        list(APPEND ZLIB_ARCH_HDRS ${ARCHDIR}/x86_functions.rs)
        if(WITH_RUNTIME_CPU_DETECTION)
            list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/x86_features.rs)
        endif()
        if(WITH_SSE2)
            check_sse2_intrinsics()
            if(HAVE_SSE2_INTRIN)
                add_feature(x86_sse2)
                set(SSE2_SRCS ${ARCHDIR}/chunkset_sse2.rs ${ARCHDIR}/compare256_sse2.rs ${ARCHDIR}/crc32_chorba_sse2.rs ${ARCHDIR}/slide_hash_sse2.rs)
                list(APPEND ZLIB_ARCH_SRCS ${SSE2_SRCS})
            else()
                set(WITH_SSE2 OFF)
            endif()
        endif()
        if(WITH_SSSE3)
            check_ssse3_intrinsics()
            if(HAVE_SSSE3_INTRIN AND WITH_SSE2)
                add_feature(x86_ssse3)
                set(SSSE3_SRCS ${ARCHDIR}/adler32_ssse3.rs ${ARCHDIR}/chunkset_ssse3.rs)
                add_feature_info(SSSE3_ADLER32 1 "Support SSSE3-accelerated adler32")
                list(APPEND ZLIB_ARCH_SRCS ${SSSE3_SRCS})
            else()
                set(WITH_SSSE3 OFF)
            endif()
        endif()
        if(WITH_SSE41)
            check_sse41_intrinsics()
            if(HAVE_SSE41_INTRIN AND WITH_SSSE3)
                add_feature(x86_sse41)
                set(SSE41_SRCS ${ARCHDIR}/crc32_chorba_sse41.rs)
                list(APPEND ZLIB_ARCH_SRCS ${SSE41_SRCS})
            else()
                set(WITH_SSE41 OFF)
            endif()
        endif()
        if(WITH_SSE42)
            check_sse42_intrinsics()
            if(HAVE_SSE42_INTRIN AND WITH_SSE41)
                add_feature(x86_sse42)
                set(SSE42_SRCS ${ARCHDIR}/adler32_sse42.rs)
                add_feature_info(SSE42_CRC 1 "Support SSE4.2 optimized adler32 hash generation")
                list(APPEND ZLIB_ARCH_SRCS ${SSE42_SRCS})
            else()
                set(WITH_SSE42 OFF)
            endif()
        endif()
        if(WITH_PCLMULQDQ)
            check_pclmulqdq_intrinsics()
            if(HAVE_PCLMULQDQ_INTRIN AND WITH_SSE42)
                add_feature(x86_pclmulqdq_crc)
                set(PCLMULQDQ_SRCS ${ARCHDIR}/crc32_pclmulqdq.rs)
                add_feature_info(PCLMUL_CRC 1 "Support CRC hash generation using PCLMULQDQ")
                list(APPEND ZLIB_ARCH_SRCS ${PCLMULQDQ_SRCS})
            else()
                set(WITH_PCLMULQDQ OFF)
            endif()
        endif()
        if(WITH_AVX2)
            check_avx2_intrinsics()
            if(HAVE_AVX2_INTRIN AND WITH_SSE42)
                add_feature(x86_avx2)
                set(AVX2_SRCS ${ARCHDIR}/slide_hash_avx2.rs)
                add_feature_info(AVX2_SLIDEHASH 1 "Support AVX2 optimized slide_hash")
                list(APPEND AVX2_SRCS ${ARCHDIR}/chunkset_avx2.rs)
                add_feature_info(AVX2_CHUNKSET 1 "Support AVX2 optimized chunkset")
                list(APPEND AVX2_SRCS ${ARCHDIR}/compare256_avx2.rs)
                add_feature_info(AVX2_COMPARE256 1 "Support AVX2 optimized compare256")
                list(APPEND AVX2_SRCS ${ARCHDIR}/adler32_avx2.rs)
                add_feature_info(AVX2_ADLER32 1 "Support AVX2-accelerated adler32")
                list(APPEND ZLIB_ARCH_SRCS ${AVX2_SRCS})
            else()
                set(WITH_AVX2 OFF)
            endif()
        endif()
        if(WITH_AVX2VNNI)
            check_avx2vnni_intrinsics()
            if(HAVE_AVX2VNNI_INTRIN AND WITH_AVX2)
                add_feature(x86_avx2vnni)
                add_feature_info(AVX2VNNI_ADLER32 1 "Support AVX2VNNI adler32")
                list(APPEND AVX2VNNI_SRCS ${ARCHDIR}/adler32_avx2_vnni.rs)
                list(APPEND ZLIB_ARCH_SRCS ${AVX2VNNI_SRCS})
            else()
                set(WITH_AVX2VNNI OFF)
            endif()
        endif()
        if(WITH_AVX512)
            check_avx512_intrinsics()
            if(HAVE_AVX512_INTRIN AND WITH_AVX2)
                add_feature(x86_avx512)
                list(APPEND AVX512_SRCS ${ARCHDIR}/adler32_avx512.rs)
                add_feature_info(AVX512_ADLER32 1 "Support AVX512-accelerated adler32")
                list(APPEND AVX512_SRCS ${ARCHDIR}/chunkset_avx512.rs)
                add_feature_info(AVX512_CHUNKSET 1 "Support AVX512 optimized chunkset")
                list(APPEND AVX512_SRCS ${ARCHDIR}/compare256_avx512.rs)
                add_feature_info(AVX512_COMPARE256 1 "Support AVX512 optimized compare256")
                list(APPEND ZLIB_ARCH_HDRS ${ARCHDIR}/adler32_avx512_p.rs)
                list(APPEND ZLIB_ARCH_SRCS ${AVX512_SRCS})
            else()
                set(WITH_AVX512 OFF)
            endif()
        endif()
        if(WITH_AVX512VNNI)
            check_avx512vnni_intrinsics()
            if(HAVE_AVX512VNNI_INTRIN AND WITH_AVX2)
                add_feature(x86_avx512vnni)
                add_feature_info(AVX512VNNI_ADLER32 1 "Support AVX512VNNI adler32")
                list(APPEND AVX512VNNI_SRCS ${ARCHDIR}/adler32_avx512_vnni.rs)
                list(APPEND ZLIB_ARCH_SRCS ${AVX512VNNI_SRCS})
            else()
                set(WITH_AVX512VNNI OFF)
            endif()
        endif()
        if(WITH_VPCLMULQDQ)
            check_vpclmulqdq_intrinsics()
            if(HAVE_VPCLMULQDQ_INTRIN AND WITH_PCLMULQDQ AND WITH_AVX2)
                add_feature(x86_vpclmulqdq_avx2)
                set(VPCLMULQDQ_AVX2_SRCS ${ARCHDIR}/crc32_vpclmulqdq_avx2.rs)
                list(APPEND ZLIB_ARCH_SRCS ${VPCLMULQDQ_AVX2_SRCS})
                add_feature_info(VPCLMULQDQ_AVX2 1 "Support CRC using VPCLMULQDQ (AVX2)")

                if(WITH_AVX512)
                    add_feature(x86_vpclmulqdq_avx512)
                    set(VPCLMULQDQ_AVX512_SRCS ${ARCHDIR}/crc32_vpclmulqdq_avx512.rs)
                    list(APPEND ZLIB_ARCH_SRCS ${VPCLMULQDQ_AVX512_SRCS})
                    add_feature_info(VPCLMULQDQ_AVX512 1 "Support CRC using VPCLMULQDQ (AVX-512)")
                endif()
            else()
                set(WITH_VPCLMULQDQ OFF)
            endif()
        endif()
    endif()
else()
    # If WITH_OPTIM is disabled, we need all the fallbacks.
    set(WITH_ALL_FALLBACKS ON)
endif()

message(STATUS "Architecture-specific source files: ${ZLIB_ARCH_SRCS}")

# The user is allowed (but discouraged) to set absolute CMAKE_INSTALL_*DIR paths.
# If they do, we copy these non-relocatable paths into the pkg-config file.
if(IS_ABSOLUTE "${CMAKE_INSTALL_INCLUDEDIR}")
    set(PC_INC_INSTALL_DIR "${CMAKE_INSTALL_INCLUDEDIR}")
else()
    set(PC_INC_INSTALL_DIR "\${prefix}/${CMAKE_INSTALL_INCLUDEDIR}")
endif()

if(IS_ABSOLUTE "${CMAKE_INSTALL_BINDIR}")
    set(PC_BIN_INSTALL_DIR "${CMAKE_INSTALL_BINDIR}")
else()
    set(PC_BIN_INSTALL_DIR "\${exec_prefix}/${CMAKE_INSTALL_BINDIR}")
endif()

if(IS_ABSOLUTE "${CMAKE_INSTALL_LIBDIR}")
    set(PC_LIB_INSTALL_DIR "${CMAKE_INSTALL_LIBDIR}")
else()
    set(PC_LIB_INSTALL_DIR "\${exec_prefix}/${CMAKE_INSTALL_LIBDIR}")
endif()

#============================================================================
# zlib
#============================================================================

set(ZLIB_PUBLIC_HDRS
    zconf.rs
    zlib_name_mangling.rs
    zlib.rs
)
set(ZLIB_PRIVATE_HDRS
    arch/shared/chunk_permute_table.rs
    arch/generic/generic_functions.rs
    adler32_p.rs
    arch_functions.rs
    chunkset_tpl.rs
    compare256_rle.rs
    crc32_braid_p.rs
    crc32_braid_comb_p.rs
    crc32_braid_tbl.rs
    crc32_chorba_p.rs
    deflate_medium_tpl.rs
    deflate_p.rs
    fallback_builtins.rs
    inffast_tpl.rs
    inffixed_tbl.rs
    inflate_buffers.rs
    inflate_p.rs
    insert_string_p.rs
    match_tpl.rs
    trees_emit.rs
    trees_tbl.rs
    zbuild.rs
    zmemory.rs
    zutil_p.rs
)
set(ZLIB_SRCS
    adler32.rs
    compress.rs
    crc32.rs
    crc32_braid_comb.rs
    deflate.rs
    deflate_fast.rs
    deflate_huff.rs
    deflate_medium.rs
    deflate_quick.rs
    deflate_rle.rs
    deflate_slow.rs
    deflate_stored.rs
    functable.rs
    infback.rs
    inflate.rs
    inftrees.rs
    insert_string.rs
    trees.rs
    uncompr.rs
    zutil.rs
)

set(ZLIB_GENERIC_SRCS
    arch/generic/adler32_c.rs
    arch/generic/chunkset_c.rs
    arch/generic/compare256_c.rs
    arch/generic/crc32_braid_c.rs
    arch/generic/crc32_chorba_c.rs
    arch/generic/slide_hash_c.rs
)

if(WITH_ALL_FALLBACKS)
    add_feature(with_all_fallbacks)
endif()

if(WITH_RUNTIME_CPU_DETECTION)
    list(APPEND ZLIB_SRCS cpu_features.rs)
endif()

set(ZLIB_GZFILE_PRIVATE_HDRS
    gzguts.rs
)
set(ZLIB_GZFILE_SRCS
    gzlib.rs
    gzread.rs
    gzwrite.rs
)

set(ZLIB_ALL_SRCS ${ZLIB_GENERIC_SRCS} ${ZLIB_SRCS} ${ZLIB_ARCH_HDRS} ${ZLIB_ARCH_SRCS} ${ZLIB_PUBLIC_HDRS} ${ZLIB_PRIVATE_HDRS})
if(WITH_GZFILEOP)
    list(APPEND ZLIB_ALL_SRCS ${ZLIB_GZFILE_PRIVATE_HDRS} ${ZLIB_GZFILE_SRCS})
endif()

get_property(TARGET_SUPPORTS_SHARED_LIBS GLOBAL PROPERTY TARGET_SUPPORTS_SHARED_LIBS)
if(NOT TARGET_SUPPORTS_SHARED_LIBS)
    if(NOT DEFINED BUILD_SHARED_LIBS)
        set(BUILD_SHARED_LIBS OFF)
    endif()
    if(BUILD_SHARED_LIBS)
        message(FATAL_ERROR "Target doesn't support shared libraries, but BUILD_SHARED_LIBS is enabled.")
    endif()
endif()

add_crate_root(${ZLIB_ALL_SRCS})

if(NOT DEFINED BUILD_SHARED_LIBS)
    add_library(zlib-ng SHARED ${ZLIB_ROOT} ${ZLIB_ALL_SRCS})
    add_library(zlib-ng-static STATIC ${ZLIB_ROOT} ${ZLIB_ALL_SRCS})
    add_library(zlib-ng::zlib ALIAS zlib-ng)
    add_library(zlib-ng::zlibstatic ALIAS zlib-ng-static)

    set(ZLIB_INSTALL_LIBRARIES zlib-ng zlib-ng-static)
else()
    add_library(zlib-ng ${ZLIB_ROOT} ${ZLIB_ALL_SRCS})
    add_library(zlib-ng::zlib ALIAS zlib-ng)

    if(NOT BUILD_SHARED_LIBS)
        add_library(zlib-ng-static ALIAS zlib-ng)
        add_library(zlib-ng::zlibstatic ALIAS zlib-ng)
    endif()

    set(ZLIB_INSTALL_LIBRARIES zlib-ng)
endif()

# The programs and tests use this.
add_crate(zlib-ng-static zlib-ng)
if(NOT WITH_GZFILEOP)
    target_compile_options(zlibcrate PRIVATE "--cfg=feature=\"with_gzfileop\"")
endif()

# INFO: Mimics official zlib CMake target
# Generates ZLIB.cmake in case ZLIB_COMPAT=ON and always exports the CMake target ZLIB::ZLIB
# In case ZLIB_COMPAT=OFF, the CMake target and file follows zlib-ng naming convention
if (ZLIB_COMPAT)
    set_target_properties(zlib-ng PROPERTIES EXPORT_NAME ZLIB)
    if (NOT DEFINED BUILD_SHARED_LIBS)
        set_target_properties(zlib-ng-static PROPERTIES EXPORT_NAME ZLIBSTATIC)
    endif()
else()
    set_target_properties(zlib-ng PROPERTIES EXPORT_NAME zlib)
    if (NOT DEFINED BUILD_SHARED_LIBS)
        set_target_properties(zlib-ng-static PROPERTIES EXPORT_NAME zlibstatic)
    endif()
endif()

if (ZLIB_ALIASES)
    add_library(zlib ALIAS zlib-ng)
    if (NOT DEFINED BUILD_SHARED_LIBS)
        add_library(zlibstatic ALIAS zlib-ng-static)
    elseif (NOT BUILD_SHARED_LIBS)
        add_library(zlibstatic ALIAS zlib-ng)
    endif()
endif()

if (WITH_PIC)
    # Only the real static archive needs the property. The shared library is always
    # position independent, and zlib-ng-static may be an alias, which cannot carry it.
    if (NOT DEFINED BUILD_SHARED_LIBS)
        set_target_properties(zlib-ng-static PROPERTIES POSITION_INDEPENDENT_CODE ON)
    elseif (NOT BUILD_SHARED_LIBS)
        set_target_properties(zlib-ng PROPERTIES POSITION_INDEPENDENT_CODE ON)
    endif()
endif()

if(WIN32)
    # Shared library
    if(NOT DEFINED BUILD_SHARED_LIBS OR BUILD_SHARED_LIBS)
        set_target_properties(zlib-ng PROPERTIES OUTPUT_NAME zlib${SUFFIX})
        set_target_properties(zlib-ng PROPERTIES ARCHIVE_OUTPUT_NAME z${SUFFIX})
    endif()
    # Static library
    if(NOT DEFINED BUILD_SHARED_LIBS)
        set_target_properties(zlib-ng-static PROPERTIES OUTPUT_NAME z${SUFFIX})
    elseif(NOT BUILD_SHARED_LIBS)
        set_target_properties(zlib-ng PROPERTIES OUTPUT_NAME z${SUFFIX})
    endif()
else()
    # On unix-like platforms the library is almost always called libz
    set_target_properties(${ZLIB_INSTALL_LIBRARIES} PROPERTIES OUTPUT_NAME z${SUFFIX})
endif()

if(NOT DEFINED BUILD_SHARED_LIBS OR BUILD_SHARED_LIBS)
    if(ZLIB_COMPAT)
        set_target_properties(zlib-ng PROPERTIES SOVERSION 1)
    else()
        set_target_properties(zlib-ng PROPERTIES SOVERSION 2)
    endif()

    if(UNIX AND NOT APPLE AND NOT CYGWIN AND NOT EMSCRIPTEN)
        set(MAP ${CMAKE_CURRENT_BINARY_DIR}/zlib${SUFFIX}.map)
        set(CC ${CMAKE_C_COMPILER})
        set(WIDE "#")
        configure_file(${CMAKE_CURRENT_SOURCE_DIR}/zlib${SUFFIX}.map.in ${MAP} @ONLY)
        configure_file(${CMAKE_CURRENT_SOURCE_DIR}/tools/ldshared.in ${CMAKE_CURRENT_BINARY_DIR}/ldshared-gcc @ONLY)
        target_link_options(zlib-ng PRIVATE "SHELL:-C linker=${CMAKE_CURRENT_BINARY_DIR}/ldshared-gcc")
    endif()

    if(NOT CYGWIN)
        # This property causes shared libraries on Linux to have the full version
        # encoded into their final filename.  We disable this on Cygwin because
        # it causes cygz-${ZLIB_FULL_VERSION}.dll to be created when cygz.dll
        # seems to be the default.
        #
        # This has no effect with MSVC, on that platform the version info for
        # the DLL comes from the resource file win32/zlib1.rc
        set_target_properties(zlib-ng PROPERTIES VERSION ${ZLIB_FULL_VERSION})
    endif()

    if(MSYS)
        # Suppress version number from shared library name
        set(CMAKE_SHARED_LIBRARY_NAME_WITH_VERSION 0)
    elseif(WIN32)
        # Creates zlib1.dll when building shared library version
        if(ZLIB_COMPAT)
            set_target_properties(zlib-ng PROPERTIES SUFFIX "1.dll")
        else()
            set_target_properties(zlib-ng PROPERTIES SUFFIX "2.dll")
        endif()
    endif()
endif()

set(ZLIB_PC ${CMAKE_CURRENT_BINARY_DIR}/zlib${SUFFIX}.pc)
if(WITH_GZFILEOP)
    set(PKG_CONFIG_CFLAGS "-DWITH_GZFILEOP")
endif()
configure_file(${CMAKE_CURRENT_SOURCE_DIR}/zlib.pc.cmakein
    ${ZLIB_PC} @ONLY)

if (NOT ZLIB_SYMBOL_PREFIX STREQUAL "")
    add_feature_info(ZLIB_SYMBOL_PREFIX ON "Publicly exported symbols have a custom prefix")
else()
    add_feature_info(ZLIB_SYMBOL_PREFIX OFF "Publicly exported symbols DO NOT have a custom prefix")
endif()
# add_definitions(-DZLIB_SYMBOL_PREFIX=${ZLIB_SYMBOL_PREFIX}) # not needed


if(NOT SKIP_INSTALL_LIBRARIES AND NOT SKIP_INSTALL_ALL)
    install(TARGETS ${ZLIB_INSTALL_LIBRARIES}
        EXPORT ${EXPORT_NAME}-targets
        RUNTIME DESTINATION "${CMAKE_INSTALL_BINDIR}"
        ARCHIVE DESTINATION "${CMAKE_INSTALL_LIBDIR}"
        LIBRARY DESTINATION "${CMAKE_INSTALL_LIBDIR}")
endif()
if (ZLIB_COMPAT)
    set(PACKAGE_CONFIGNAME zlib)
    set(PACKAGE_VERSION ${ZLIB_HEADER_VERSION})
else()
    set(PACKAGE_CONFIGNAME zlib-ng)
    set(PACKAGE_VERSION ${ZLIBNG_HEADER_VERSION})
endif()

# Export targets and a package config into the build tree for find_package-based superbuilds.
export(TARGETS ${ZLIB_INSTALL_LIBRARIES}
    NAMESPACE ${EXPORT_NAME}::
    FILE ${CMAKE_CURRENT_BINARY_DIR}/${EXPORT_NAME}-targets.cmake)
write_basic_package_version_file(
    ${CMAKE_CURRENT_BINARY_DIR}/${PACKAGE_CONFIGNAME}-config-version.cmake
    VERSION ${PACKAGE_VERSION}
    COMPATIBILITY AnyNewerVersion)
# Build-tree config, with paths pointing at this build directory.
set(LIB_INSTALL_DIR ${CMAKE_CURRENT_BINARY_DIR})
configure_package_config_file(${PACKAGE_CONFIGNAME}-config.cmake.in
    ${CMAKE_CURRENT_BINARY_DIR}/${PACKAGE_CONFIGNAME}-config.cmake
    INSTALL_DESTINATION ${CMAKE_CURRENT_BINARY_DIR}
    INSTALL_PREFIX ${CMAKE_CURRENT_BINARY_DIR}
    PATH_VARS LIB_INSTALL_DIR)

if(NOT SKIP_INSTALL_FILES AND NOT SKIP_INSTALL_ALL)
    install(FILES ${ZLIB_PC} DESTINATION "${PKGCONFIG_INSTALL_DIR}")
    install(EXPORT ${EXPORT_NAME}-targets
        DESTINATION "${CMAKE_INSTALL_LIBDIR}/cmake/${EXPORT_NAME}"
        NAMESPACE ${EXPORT_NAME}::)
    # Package config for the install tree, with GNU-style paths relative to the
    # install prefix. Staged under a distinct name to avoid clashing with the
    # build-tree config, then renamed on install.
    set(LIB_INSTALL_DIR ${CMAKE_INSTALL_LIBDIR})
    configure_package_config_file(${PACKAGE_CONFIGNAME}-config.cmake.in
        ${CMAKE_CURRENT_BINARY_DIR}/${PACKAGE_CONFIGNAME}-install-config.cmake
        INSTALL_DESTINATION ${CMAKE_INSTALL_LIBDIR}/cmake/${EXPORT_NAME}
        PATH_VARS LIB_INSTALL_DIR)
    install(FILES ${CMAKE_CURRENT_BINARY_DIR}/${PACKAGE_CONFIGNAME}-install-config.cmake
        DESTINATION ${CMAKE_INSTALL_LIBDIR}/cmake/${EXPORT_NAME}
        RENAME ${PACKAGE_CONFIGNAME}-config.cmake)
    install(FILES ${CMAKE_CURRENT_BINARY_DIR}/${PACKAGE_CONFIGNAME}-config-version.cmake
        DESTINATION ${CMAKE_INSTALL_LIBDIR}/cmake/${EXPORT_NAME})
endif()

#============================================================================
# Utils
#============================================================================
add_subdirectory(utils)

#============================================================================
# Tests
#============================================================================
if(BUILD_TESTING)
    enable_testing()

    if(BUILD_SHARED_LIBS)
        if(WITH_BENCHMARKS)
            message(STATUS "Disabling google benchmarks because only shared libraries are enabled")
            set(WITH_BENCHMARKS OFF)
        endif()
    endif()

    add_subdirectory(test)
endif()

#============================================================================
# Config summary
#============================================================================
message("")
message(STATUS "The following defines have been set (partial list):\n")
set(propvalraw ${ZLIB_FEATURES})
list(SORT propvalraw)
string(REPLACE ";" " " propval "${propvalraw}")
message("CURRENT_SOURCE_DIR: ${propval}\n")

add_feature_info(WITH_GZFILEOP WITH_GZFILEOP "Compile with support for gzFile related functions")
add_feature_info(ZLIB_COMPAT ZLIB_COMPAT "Compile with zlib compatible API")
add_feature_info(ZLIB_ALIASES ZLIB_ALIASES "Compile with zlib compatible CMake targets")
add_feature_info(BUILD_TESTING BUILD_TESTING "Build test binaries")
add_feature_info(WITH_PIC WITH_PIC "Compile static library with position independent code")
add_feature_info(WITH_SANITIZER WITH_SANITIZER "Enable sanitizer testing support")
add_feature_info(WITH_GTEST WITH_GTEST "Build tests using Gtest framework")
add_feature_info(WITH_FUZZERS WITH_FUZZERS "Build test/fuzz")
add_feature_info(WITH_BENCHMARKS WITH_BENCHMARKS "Build benchmarks using Google Benchmark framework")
add_feature_info(WITH_ALL_FALLBACKS WITH_ALL_FALLBACKS "Build all generic fallback functions")
add_feature_info(WITH_OPTIM WITH_OPTIM "Build with optimisation")
add_feature_info(WITH_NEW_STRATEGIES WITH_NEW_STRATEGIES "Use new strategies")
add_feature_info(WITH_CRC32_CHORBA WITH_CRC32_CHORBA "Use optimized CRC32 algorithm Chorba")
add_feature_info(WITH_NATIVE_INSTRUCTIONS WITH_NATIVE_INSTRUCTIONS
    "Instruct the compiler to use the full instruction set on this host (rustc -C target-cpu=native)")
add_feature_info(WITH_RUNTIME_CPU_DETECTION WITH_RUNTIME_CPU_DETECTION "Build with runtime CPU detection")
add_feature_info(WITH_CODE_COVERAGE WITH_CODE_COVERAGE "Enable code coverage reporting")
add_feature_info(WITH_INFLATE_STRICT WITH_INFLATE_STRICT "Build with strict inflate distance checking")
add_feature_info(WITH_INFLATE_ALLOW_INVALID_DIST WITH_INFLATE_ALLOW_INVALID_DIST "Build with zero fill for inflate invalid distances")

if(BASEARCH_ARM_FOUND)
    add_feature_info(WITH_ARMV6 WITH_ARMV6 "Build with ARMv6 SIMD")
    add_feature_info(WITH_ARMV8 WITH_ARMV8 "Build with ARMv8 intrinsics")
    add_feature_info(WITH_NEON WITH_NEON "Build with NEON intrinsics")
elseif(BASEARCH_PPC_FOUND)
    add_feature_info(WITH_ALTIVEC WITH_ALTIVEC "Build with AltiVec optimisations")
    add_feature_info(WITH_POWER8 WITH_POWER8 "Build with optimisations for POWER8")
    add_feature_info(WITH_POWER9 WITH_POWER9 "Build with optimisations for POWER9")
elseif(BASEARCH_RISCV_FOUND)
    add_feature_info(WITH_RVV WITH_RVV "Build with RVV intrinsics")
    add_feature_info(WITH_RISCV_ZBC WITH_RISCV_ZBC "Build with RISCV ZBC")
elseif(BASEARCH_S360_FOUND)
    add_feature_info(WITH_DFLTCC_DEFLATE WITH_DFLTCC_DEFLATE "Build with DFLTCC intrinsics for compression on IBM Z")
    add_feature_info(WITH_DFLTCC_INFLATE WITH_DFLTCC_INFLATE "Build with DFLTCC intrinsics for decompression on IBM Z")
    add_feature_info(WITH_DFLTCC_ENV WITH_DFLTCC_ENV "Enable runtime DFLTCC enable/disable via the DFLTCC environment variable")
    add_feature_info(WITH_S390_VX WITH_S390_VX "Build with S390 VX intrinsics on IBM Z")
elseif(BASEARCH_LOONGARCH_FOUND)
    add_feature_info(WITH_CRC32_LA WITH_CRC32_LA "Build with vectorized CRC32 on LoongArch")
    add_feature_info(WITH_LSX WITH_LSX "Build with vectorized LSX on LoongArch")
    add_feature_info(WITH_LASX WITH_LASX "Build with vectorized LASX on LoongArch")
elseif(BASEARCH_X86_FOUND OR BASEARCH_E2K_FOUND)
    add_feature_info(WITH_AVX2 WITH_AVX2 "Build with AVX2")
    add_feature_info(WITH_AVX2VNNI WITH_AVX2VNNI "Build with AVX2VNNI")
    add_feature_info(WITH_AVX512 WITH_AVX512 "Build with AVX512")
    add_feature_info(WITH_AVX512VNNI WITH_AVX512VNNI "Build with AVX512 VNNI")
    add_feature_info(WITH_SSE2 WITH_SSE2 "Build with SSE2")
    add_feature_info(WITH_SSSE3 WITH_SSSE3 "Build with SSSE3")
    add_feature_info(WITH_SSE41 WITH_SSE41 "Build with SSE41")
    add_feature_info(WITH_SSE42 WITH_SSE42 "Build with SSE42")
    add_feature_info(WITH_PCLMULQDQ WITH_PCLMULQDQ "Build with PCLMULQDQ")
    add_feature_info(WITH_AVX2 WITH_AVX2 "Build with AVX2")
    add_feature_info(WITH_AVX512 WITH_AVX512 "Build with AVX512")
    add_feature_info(WITH_AVX512VNNI WITH_AVX512VNNI "Build with AVX512 VNNI")
    add_feature_info(WITH_VPCLMULQDQ WITH_VPCLMULQDQ "Build with VPCLMULQDQ")
endif()

add_feature_info(INSTALL_UTILS INSTALL_UTILS "Copy minigzip, minideflate and zran during install")

feature_summary(WHAT ALL INCLUDE_QUIET_PACKAGES)

#============================================================================
# CPack
#============================================================================
set(CPACK_GENERATOR "TGZ")
set(CPACK_SOURCE_GENERATOR "TGZ")
set(CPACK_SOURCE_IGNORE_FILES .git/ _CPack_Packages/ "${PROJECT_BINARY_DIR}/")

set(CPACK_PACKAGE_NAME "zlib${SUFFIX}")
set(CPACK_PACKAGE_VERSION ${ZLIB_FULL_VERSION})
set(CPACK_PACKAGE_DIRECTORY "${PROJECT_BINARY_DIR}/package")

if("${PROJECT_BINARY_DIR}" STREQUAL "${PROJECT_SOURCE_DIR}")
    message(WARNING "Building to source folder is not recommended. Cpack will be unable to generate source package.")
endif()

include(CPack)
