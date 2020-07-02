cmake_minimum_required(VERSION 4.4)
message(STATUS "Using CMake version ${CMAKE_VERSION}")

set(CMAKE_MACOSX_RPATH 1)

# Parse the full version number from zlib.rs and include in ZLIB_FULL_VERSION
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

set(INSTALL_BIN_DIR "${CMAKE_INSTALL_PREFIX}/bin" CACHE PATH "Installation directory for executables")
set(INSTALL_LIB_DIR "${CMAKE_INSTALL_PREFIX}/lib" CACHE PATH "Installation directory for libraries")
set(INSTALL_INC_DIR "${CMAKE_INSTALL_PREFIX}/include" CACHE PATH "Installation directory for headers")
set(INSTALL_MAN_DIR "${CMAKE_INSTALL_PREFIX}/share/man" CACHE PATH "Installation directory for manual pages")
set(INSTALL_PKGCONFIG_DIR "${INSTALL_LIB_DIR}/pkgconfig" CACHE PATH "Installation directory for pkgconfig (.pc) files")

include(CheckTypeSize)
include(CheckFunctionExists)
include(CMakeDependentOption)
include(FeatureSummary)

include(cmake/detect-arch.cmake)
include(cmake/detect-sanitizer.cmake)

if(CMAKE_TOOLCHAIN_FILE)
    message(STATUS "Using CMake toolchain: ${CMAKE_TOOLCHAIN_FILE}")
endif()

# Make sure we use an appropriate BUILD_TYPE by default, "Release" to be exact
# this should select the maximum generic optimisation on the current platform (i.e. -O3 for gcc/clang)
if(NOT CMAKE_BUILD_TYPE)
    set(CMAKE_BUILD_TYPE "Release" CACHE STRING
        "Choose the type of build, standard options are: Debug Release RelWithDebInfo MinSizeRel."
        FORCE)
    add_feature_info(CMAKE_BUILD_TYPE 1 "Build type: ${CMAKE_BUILD_TYPE} (default)")
else()
    add_feature_info(CMAKE_BUILD_TYPE 1 "Build type: ${CMAKE_BUILD_TYPE} (selected)")
endif()

#
# Options parsing
#
option(WITH_GZFILEOP "Compile with support for gzFile related functions" OFF)
option(ZLIB_COMPAT "Compile with zlib compatible API" OFF)
option(ZLIB_ENABLE_TESTS "Build test binaries" ON)
option(WITH_SANITIZERS "Build with address sanitizer and all supported sanitizers other than memory sanitizer" OFF)
option(WITH_MSAN "Build with memory sanitizer" OFF)
option(WITH_FUZZERS "Build test/fuzz" OFF)
option(WITH_OPTIM "Build with optimisation" ON)
option(WITH_NEW_STRATEGIES "Use new strategies" ON)
option(WITH_NATIVE_INSTRUCTIONS
    "Instruct the compiler to use the full instruction set on this host (rustc -C target-cpu=native)" OFF)
option(WITH_CODE_COVERAGE "Enable code coverage reporting" OFF)
option(WITH_INFLATE_STRICT "Build with strict inflate distance checking" OFF)
option(WITH_INFLATE_ALLOW_INVALID_DIST "Build with zero fill for inflate invalid distances" OFF)

if(BASEARCH_ARM_FOUND)
    option(WITH_ACLE "Build with ACLE" ON)
    option(WITH_NEON "Build with NEON intrinsics" ON)
elseif(BASEARCH_PPC_FOUND)
    option(WITH_POWER8 "Build with optimisations for POWER8" ON)
elseif(BASEARCH_S360_FOUND AND "${ARCH}" MATCHES "s390x")
    option(WITH_DFLTCC_DEFLATE "Use DEFLATE CONVERSION CALL instruction for compression on IBM Z" OFF)
    option(WITH_DFLTCC_INFLATE "Use DEFLATE CONVERSION CALL instruction for decompression on IBM Z" OFF)
elseif(BASEARCH_X86_FOUND)
    option(WITH_AVX2 "Build with AVX2" ON)
    option(WITH_SSE2 "Build with SSE2" ON)
    option(WITH_SSSE3 "Build with SSSE3" ON)
    option(WITH_SSE4 "Build with SSE4" ON)
    option(WITH_PCLMULQDQ "Build with PCLMULQDQ" ON)
endif()
option(INSTALL_UTILS "Copy minigzip and minideflate during install" OFF)

mark_as_advanced(FORCE
    WITH_ACLE WITH_NEON
    WITH_DFLTCC_DEFLATE
    WITH_DFLTCC_INFLATE
    WITH_AVX2 WITH_SSE2
    WITH_SSSE3 WITH_SSE4
    WITH_PCLMULQDQ
    WITH_POWER8
    WITH_INFLATE_STRICT
    WITH_INFLATE_ALLOW_INVALID_DIST
    INSTALL_UTILS
    )

add_feature_info(ZLIB_COMPAT ZLIB_COMPAT "Provide a zlib-compatible API")
add_feature_info(WITH_GZFILEOP WITH_GZFILEOP "Compile with support for gzFile-related functions")
add_feature_info(WITH_OPTIM WITH_OPTIM "Build with optimisation")
add_feature_info(WITH_SANITIZERS WITH_SANITIZERS "Build with address sanitizer and all supported sanitizers other than memory sanitizer")
add_feature_info(WITH_MSAN WITH_MSAN "Build with memory sanitizer")
add_feature_info(WITH_FUZZERS WITH_FUZZERS "Build test/fuzz")
add_feature_info(WITH_NEW_STRATEGIES WITH_NEW_STRATEGIES "Use new strategies")
if(BASEARCH_ARM_FOUND)
    add_feature_info(WITH_ACLE WITH_ACLE "Build with ACLE CRC")
    add_feature_info(WITH_NEON WITH_NEON "Build with NEON intrinsics")
elseif(BASEARCH_PPC_FOUND)
    add_feature_info(WITH_POWER8 WITH_POWER8 "Build with optimisations for POWER8")
endif()
add_feature_info(WITH_CODE_COVERAGE WITH_CODE_COVERAGE "Enable code coverage reporting")

if(ZLIB_COMPAT)
    add_feature(zlib_compat)
    set(WITH_GZFILEOP ON)
    set(SUFFIX "")
else()
    set(SUFFIX "-ng")
endif()

if(WITH_GZFILEOP)
    add_feature(with_gzfileop)
endif()

if(WITH_NATIVE_INSTRUCTIONS)
    set(NATIVEFLAG "-C target-cpu=native")
    string(APPEND CMAKE_Rust_FLAGS " ${NATIVEFLAG}")
endif()

# Set architecture alignment requirements
if(BASEARCH_ARM_FOUND OR (BASEARCH_PPC_FOUND AND "${ARCH}" MATCHES "powerpc64le") OR BASEARCH_X86_FOUND)
    if(NOT DEFINED UNALIGNED_OK)
        set(UNALIGNED_OK TRUE)
    endif()
endif()
if(UNALIGNED_OK)
    add_feature(unaligned_ok)
    message(STATUS "Architecture supports unaligned reads")
endif()
if(BASEARCH_ARM_FOUND)
    if(NOT DEFINED UNALIGNED64_OK)
        if("${ARCH}" MATCHES "(arm(v[8-9])?|aarch64)")
            set(UNALIGNED64_OK TRUE)
        endif()
    endif()
endif()
if(BASEARCH_PPC_FOUND)
    if(NOT DEFINED UNALIGNED64_OK)
        if("${ARCH}" MATCHES "powerpc64le")
            set(UNALIGNED64_OK TRUE)
        endif()
    endif()
endif()
if(BASEARCH_X86_FOUND)
    if(NOT DEFINED UNALIGNED64_OK)
        set(UNALIGNED64_OK TRUE)
    endif()
endif()
if(UNALIGNED64_OK)
    add_feature(unaligned64_ok)
    message(STATUS "Architecture supports unaligned reads of > 4 bytes")
endif()

# Set code coverage compiler flags
if(WITH_CODE_COVERAGE)
    string(APPEND CMAKE_Rust_FLAGS " -C instrument-coverage")
endif()

# Set native instruction set compiler flag
if(WITH_NATIVE_INSTRUCTIONS AND DEFINED NATIVEFLAG)
    # Apply flag to all source files and compilation checks
    string(APPEND CMAKE_Rust_FLAGS " ${NATIVEFLAG}")
endif()

#
# Check to see if we have large file support
#
set(CMAKE_REQUIRED_DEFINITIONS -D_LARGEFILE64_SOURCE=1 -D__USE_LARGEFILE64)
check_type_size(off64_t OFF64_T)
if(HAVE_OFF64_T)
    add_feature(_largefile64_source)
else()
    check_type_size(_off64_t _OFF64_T)
    if(HAVE__OFF64_T)
        add_feature(_largefile64_source)
    else()
        check_type_size(__off64_t __OFF64_T)
    endif()
endif()
set(CMAKE_REQUIRED_DEFINITIONS) # clear variable

#
# Check for fseeko and other optional functions
#
check_function_exists(fseeko HAVE_FSEEKO)
if(NOT HAVE_FSEEKO)
    add_feature(no_fseeko)
endif()
check_function_exists(strerror HAVE_STRERROR)
if(NOT HAVE_STRERROR)
    add_feature(no_strerror)
endif()

if(WITH_MSAN AND WITH_SANITIZERS)
    message(FATAL_ERROR "Memory sanitizer is incompatible with address sanitizer")
elseif(WITH_MSAN)
    add_memory_sanitizer_check()
elseif(WITH_SANITIZERS)
    add_sanitizer_checks()
endif()

if(NOT CMAKE_C_COMPILER_ID STREQUAL "MSVC")
    add_feature(have_builtin_ctz)
    add_feature(have_builtin_ctzll)
endif()

add_debug_feature(zlib_debug)

if(BASEARCH_PPC_FOUND)
    # Check if we have what we need for POWER8 optimizations
    check_target_feature(power8-vector HAVE_POWER8)
elseif(BASEARCH_X86_FOUND)
    # Check whether compiler supports SSE2 instrinics
    check_target_feature(sse2 HAVE_SSE2_INTRIN)
    # Check whether compiler supports SSSE3 intrinsics
    check_target_feature(ssse3 HAVE_SSSE3_INTRIN)
    # Check whether compiler supports SSE4 CRC inline asm
    check_target_feature(sse4.2 HAVE_SSE42CRC_INLINE_ASM)
    # Check whether compiler supports SSE4 CRC intrinsics
    check_target_feature(sse4.2 HAVE_SSE42CRC_INTRIN)
    # Check whether compiler supports SSE4.2 compare string instrinics
    check_target_feature(sse4.2 HAVE_SSE42CMPSTR_INTRIN)
    # Check whether compiler supports PCLMULQDQ intrinsics
    if(NOT (APPLE AND ${ARCH} MATCHES "i386"))
        # The pclmul code currently crashes on Mac in 32bit mode. Avoid for now.
        check_target_feature(pclmulqdq HAVE_PCLMULQDQ_INTRIN)
    else()
        set(HAVE_PCLMULQDQ_INTRIN NO)
    endif()
    # Check whether compiler supports AVX2 intrinics
    check_target_feature(avx2,bmi2 HAVE_AVX2_INTRIN)

    # FORCE_SSE2 option will only be shown if HAVE_SSE2_INTRIN is true
    if("${ARCH}" MATCHES "i[3-6]86")
        cmake_dependent_option(FORCE_SSE2 "Always assume CPU is SSE2 capable" OFF "HAVE_SSE2_INTRIN" OFF)
    endif()
endif()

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


set(ZLIB_ARCH_SRCS)
set(ZLIB_ARCH_HDRS)
set(ARCHDIR "arch/generic")
if(BASEARCH_ARM_FOUND)
    set(ARCHDIR "arch/arm")
elseif(BASEARCH_PPC_FOUND)
    set(ARCHDIR "arch/power")
elseif(BASEARCH_S360_FOUND AND "${ARCH}" MATCHES "s390x")
    set(ARCHDIR "arch/s390")
elseif(BASEARCH_X86_FOUND)
    set(ARCHDIR "arch/x86")
    if(NOT ${ARCH} MATCHES "x86_64")
        add_feature_info(SSE2 1 "Support the SSE2 instruction set")
    endif()
else()
    message(STATUS "No optimized architecture: using ${ARCHDIR}")
endif()

if(WITH_OPTIM)
    if(BASEARCH_ARM_FOUND)
        add_feature(arm_cpuid)
        list(APPEND ZLIB_ARCH_HDRS ${ARCHDIR}/arm.rs)
        list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/armfeature.rs)
        if(WITH_ACLE)
            add_feature(arm_acle_crc_hash)
            string(APPEND CMAKE_Rust_FLAGS " -C target-feature=+crc")
            set(ACLE_SRCS ${ARCHDIR}/crc32_acle.rs ${ARCHDIR}/insert_string_acle.rs)
            list(APPEND ZLIB_ARCH_SRCS ${ACLE_SRCS})
            add_feature_info(ACLE_CRC 1 "Support ACLE optimized CRC hash generation")
        endif()
        if(WITH_NEON)
            add_feature(arm_neon_adler32)
            add_feature(arm_neon_chunkset)
            add_feature(arm_neon_slidehash)
            string(APPEND CMAKE_Rust_FLAGS " -C target-feature=+neon")
            set(NEON_SRCS ${ARCHDIR}/adler32_neon.rs ${ARCHDIR}/chunkset_neon.rs ${ARCHDIR}/slide_neon.rs)
            list(APPEND ZLIB_ARCH_SRCS ${NEON_SRCS})
            add_feature_info(NEON_ALDER32 1 "Support NEON instructions in adler32")
            add_feature_info(NEON_SLIDEHASH 1 "Support NEON instructions in slide_hash")
        endif()
    elseif(BASEARCH_PPC_FOUND)
        if(WITH_POWER8 AND HAVE_POWER8)
            add_feature(power8)
            add_feature(power_features)
            add_feature(power8_vsx_adler32)
            add_feature(power8_vsx_slidehash)
            list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/power.rs)
            set(POWER8_SRCS ${ARCHDIR}/adler32_power8.rs ${ARCHDIR}/slide_hash_power8.rs)
            list(APPEND ZLIB_ARCH_SRCS ${POWER8_SRCS})
        endif()
    elseif(BASEARCH_S360_FOUND AND "${ARCH}" MATCHES "s390x")
        if(WITH_DFLTCC_DEFLATE OR WITH_DFLTCC_INFLATE)
            list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/dfltcc_common.rs)
        endif()
        if(WITH_DFLTCC_DEFLATE)
            add_feature(s390_dfltcc_deflate)
            list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/dfltcc_deflate.rs)
        endif()
        if(WITH_DFLTCC_INFLATE)
            add_feature(s390_dfltcc_inflate)
            list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/dfltcc_inflate.rs)
        endif()
    elseif(BASEARCH_X86_FOUND)
        add_feature(x86_cpuid)
        list(APPEND ZLIB_ARCH_SRCS ${ARCHDIR}/x86.rs)
        if(WITH_AVX2 AND HAVE_AVX2_INTRIN)
            add_feature(x86_avx2)
            add_feature(x86_avx2_adler32)
            set(AVX2_SRCS ${ARCHDIR}/slide_avx.rs)
            add_feature_info(AVX2_SLIDEHASH 1 "Support AVX2 optimized slide_hash")
            list(APPEND AVX2_SRCS ${ARCHDIR}/compare258_avx.rs)
            add_feature_info(AVX2_COMPARE258 1 "Support AVX2 optimized compare258")
            list(APPEND AVX2_SRCS ${ARCHDIR}/adler32_avx.rs)
            add_feature_info(AVX2_ADLER32 1 "Support AVX2-accelerated adler32")
            list(APPEND ZLIB_ARCH_SRCS ${AVX2_SRCS})
        endif()
        if(WITH_SSE4 AND (HAVE_SSE42CRC_INLINE_ASM OR HAVE_SSE42CRC_INTRIN))
            add_feature(x86_sse42_crc_hash)
            set(SSE42_SRCS ${ARCHDIR}/insert_string_sse.rs)
            add_feature_info(SSE42_CRC 1 "Support SSE4.2 optimized CRC hash generation")
            list(APPEND ZLIB_ARCH_SRCS ${SSE42_SRCS})
            if(HAVE_SSE42CRC_INTRIN)
                add_feature(x86_sse42_crc_intrin)
            endif()
        endif()
        if(HAVE_SSE42CMPSTR_INTRIN)
            add_feature(x86_sse42_cmp_str)
            set(SSE42_SRCS ${ARCHDIR}/compare258_sse.rs)
            add_feature_info(SSE42_COMPARE258 1 "Support SSE4.2 optimized compare258")
            list(APPEND ZLIB_ARCH_SRCS ${SSE42_SRCS})
        endif()
        if(WITH_SSE2 AND HAVE_SSE2_INTRIN)
            add_feature(x86_sse2)
            add_feature(x86_sse2_chunkset)
            set(SSE2_SRCS ${ARCHDIR}/chunkset_sse.rs ${ARCHDIR}/slide_sse.rs)
            list(APPEND ZLIB_ARCH_SRCS ${SSE2_SRCS})
            if(NOT ${ARCH} MATCHES "x86_64")
                add_feature_info(FORCE_SSE2 FORCE_SSE2 "Assume CPU is SSE2 capable")
                if(FORCE_SSE2)
                    add_feature(x86_nocheck_sse2)
                endif()
            endif()
        endif()
        if(WITH_SSSE3 AND HAVE_SSSE3_INTRIN)
            add_feature(x86_ssse3)
            add_feature(x86_ssse3_adler32)
            set(SSSE3_SRCS ${ARCHDIR}/adler32_ssse3.rs)
            add_feature_info(SSSE3_ADLER32 1 "Support SSSE3-accelerated adler32")
            list(APPEND ZLIB_ARCH_SRCS ${SSSE3_SRCS})
        endif()
        if(WITH_PCLMULQDQ AND HAVE_PCLMULQDQ_INTRIN AND WITH_SSSE3 AND WITH_SSE4)
            add_feature(x86_pclmulqdq_crc)
            set(PCLMULQDQ_SRCS ${ARCHDIR}/crc_folding.rs)
            add_feature_info(PCLMUL_CRC 1 "Support CRC hash generation using PCLMULQDQ")
            list(APPEND ZLIB_ARCH_SRCS ${PCLMULQDQ_SRCS})
        endif()
    endif()
endif()
message(STATUS "Architecture-specific source files: ${ZLIB_ARCH_SRCS}")

# Refer to prefix symbolically to ease relocation by end user,
# as Makefile-generated .pc file does.
if(INSTALL_INC_DIR STREQUAL "${CMAKE_INSTALL_PREFIX}/include")
  set(PC_INSTALL_INC_DIR "\${prefix}/include")
else()
  set(PC_INSTALL_INC_DIR "${INSTALL_INC_DIR}")
endif()
if(INSTALL_LIB_DIR STREQUAL "${CMAKE_INSTALL_PREFIX}/lib")
  set(PC_INSTALL_LIB_DIR "\${exec_prefix}/lib")
else()
  set(PC_INSTALL_LIB_DIR "${INSTALL_LIB_DIR}")
endif()

#============================================================================
# zlib
#============================================================================

set(ZLIB_PUBLIC_HDRS
    zconf.rs
    zlib.rs
)
set(ZLIB_PRIVATE_HDRS
    adler32_p.rs
    chunkset_tpl.rs
    crc32_p.rs
    deflate_p.rs
    gzguts.rs
    inffixed.rs
    inflate_p.rs
    insert_string_tpl.rs
    match_tpl.rs
    trees_emit.rs
    trees_p.rs
    zbuild.rs
)
set(ZLIB_SRCS
    adler32.rs
    chunkset.rs
    compare258.rs
    compress.rs
    crc32.rs
    deflate.rs
    deflate_fast.rs
    deflate_medium.rs
    deflate_quick.rs
    deflate_slow.rs
    functable.rs
    infback.rs
    inffast.rs
    inflate.rs
    inftrees.rs
    insert_string.rs
    trees.rs
    uncompr.rs
    zutil.rs
)

set(ZLIB_GZFILE_SRCS
    gzclose.rs
    gzlib.rs
    gzread.rs
    gzwrite.rs
)

set(ZLIB_ALL_SRCS ${ZLIB_SRCS} ${ZLIB_ARCH_HDRS} ${ZLIB_ARCH_SRCS}
    ${ZLIB_PUBLIC_HDRS} ${ZLIB_PRIVATE_HDRS})
if(WITH_GZFILEOP)
    list(APPEND ZLIB_ALL_SRCS ${ZLIB_GZFILE_SRCS})
endif()

add_crate_root(${ZLIB_ALL_SRCS})

if(NOT DEFINED BUILD_SHARED_LIBS)
    add_library(zlib SHARED ${ZLIB_ROOT} ${ZLIB_ALL_SRCS})
    add_library(zlibstatic STATIC ${ZLIB_ROOT} ${ZLIB_ALL_SRCS})

    set(ZLIB_INSTALL_LIBRARIES zlib zlibstatic)
else()
    add_library(zlib ${ZLIB_ROOT} ${ZLIB_ALL_SRCS})

    set(ZLIB_INSTALL_LIBRARIES zlib)
endif()

# The programs and tests use this.
add_crate(zlibstatic zlib)
if(NOT WITH_GZFILEOP)
    target_compile_options(zlibcrate PRIVATE "--cfg=feature=\"with_gzfileop\"")
endif()

if(WIN32)
    set_target_properties(${ZLIB_INSTALL_LIBRARIES} PROPERTIES OUTPUT_NAME zlib${SUFFIX})
else()
    # On unix-like platforms the library is almost always called libz
    set_target_properties(${ZLIB_INSTALL_LIBRARIES} PROPERTIES OUTPUT_NAME z${SUFFIX})
endif()

if(NOT DEFINED BUILD_SHARED_LIBS OR BUILD_SHARED_LIBS)
    set_target_properties(zlib PROPERTIES SOVERSION 1)

    if(ZLIB_COMPAT)
        set(ZLIB_FULL_VERSION ${ZLIB_HEADER_VERSION}.zlib-ng)
    else()
        set(ZLIB_FULL_VERSION ${ZLIBNG_HEADER_VERSION})
    endif()

    if(UNIX AND NOT APPLE AND NOT CYGWIN)
        set(MAP ${CMAKE_CURRENT_SOURCE_DIR}/zlib${SUFFIX}.map)
        set(CC ${CMAKE_C_COMPILER})
        configure_file(${CMAKE_CURRENT_SOURCE_DIR}/tools/ldshared.in ${CMAKE_CURRENT_BINARY_DIR}/ldshared-gcc @ONLY)
        target_link_options(zlib PRIVATE "SHELL:-C linker=${CMAKE_CURRENT_BINARY_DIR}/ldshared-gcc")
    endif()

    if(NOT CYGWIN)
        # This property causes shared libraries on Linux to have the full version
        # encoded into their final filename.  We disable this on Cygwin because
        # it causes cygz-${ZLIB_FULL_VERSION}.dll to be created when cygz.dll
        # seems to be the default.
        #
        # This has no effect with MSVC, on that platform the version info for
        # the DLL comes from the resource file win32/zlib1.rc
        set_target_properties(zlib PROPERTIES VERSION ${ZLIB_FULL_VERSION})
    endif()

    if(UNIX)
    elseif(MSYS)
        # Suppress version number from shared library name
        set(CMAKE_SHARED_LIBRARY_NAME_WITH_VERSION 0)
    elseif(WIN32)
        # Creates zlib1.dll when building shared library version
        set_target_properties(zlib PROPERTIES SUFFIX "1.dll")
    endif()
endif()

set(ZLIB_PC ${CMAKE_CURRENT_BINARY_DIR}/zlib${SUFFIX}.pc)
configure_file(${CMAKE_CURRENT_SOURCE_DIR}/zlib.pc.cmakein
    ${ZLIB_PC} @ONLY)

if(NOT SKIP_INSTALL_LIBRARIES AND NOT SKIP_INSTALL_ALL)
    install(TARGETS ${ZLIB_INSTALL_LIBRARIES}
        RUNTIME DESTINATION "${INSTALL_BIN_DIR}"
        ARCHIVE DESTINATION "${INSTALL_LIB_DIR}"
        LIBRARY DESTINATION "${INSTALL_LIB_DIR}")
endif()
if(NOT SKIP_INSTALL_FILES AND NOT SKIP_INSTALL_ALL)
    install(FILES zlib.3 DESTINATION "${INSTALL_MAN_DIR}/man3" RENAME zlib${SUFFIX}.3)
endif()
if(NOT SKIP_INSTALL_FILES AND NOT SKIP_INSTALL_ALL)
    install(FILES ${ZLIB_PC} DESTINATION "${INSTALL_PKGCONFIG_DIR}")
endif()

#============================================================================
# Example binaries
#============================================================================

option(ZLIB_ENABLE_TESTS "Build test binaries" ON)
if(ZLIB_ENABLE_TESTS)
    enable_testing()
    macro(configure_test_executable target)
        if(NOT WITH_GZFILEOP)
            target_link_options(${target} PRIVATE "--cfg=feature=\"with_gzfileop\"")
        endif()
    endmacro()

    add_executable(adler32_test test/adler32_test.rs)
    configure_test_executable(adler32_test)
    target_link_libraries(adler32_test zlibcrate)

    set(ADLER32TEST_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:adler32_test>)
    add_test(NAME adler32_test COMMAND ${ADLER32TEST_COMMAND})

    add_executable(example test/example.rs)
    configure_test_executable(example)
    target_link_libraries(example zlibcrate)

    set(EXAMPLE_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:example>)
    add_test(NAME example COMMAND ${EXAMPLE_COMMAND})

    add_executable(minigzip test/minigzip.rs)
    configure_test_executable(minigzip)
    target_link_libraries(minigzip zlibcrate)

    add_executable(minideflate test/minideflate.rs)
    configure_test_executable(minideflate)
    target_link_libraries(minideflate zlibcrate)

    if(INSTALL_UTILS)
        install(TARGETS minigzip minideflate
            RUNTIME DESTINATION "${INSTALL_BIN_DIR}"
            ARCHIVE DESTINATION "${INSTALL_LIB_DIR}"
            LIBRARY DESTINATION "${INSTALL_LIB_DIR}")
    endif()

    add_executable(switchlevels test/switchlevels.rs)
    configure_test_executable(switchlevels)
    target_link_libraries(switchlevels zlibcrate)

    add_executable(infcover test/infcover.rs)
    configure_test_executable(infcover)
    target_link_libraries(infcover zlibcrate)

    add_executable(makefixed tools/makefixed.rs)
    target_link_libraries(makefixed zlibcrate)

    add_executable(maketrees tools/maketrees.rs)
    target_link_libraries(maketrees zlibcrate)

    add_executable(makecrct tools/makecrct.rs)
    target_link_libraries(makecrct zlibcrate)

    if(WITH_FUZZERS)
        set(FUZZERS checksum compress example_small example_large example_flush example_dict minigzip)
        file(GLOB ALL_SRC_FILES "${CMAKE_CURRENT_SOURCE_DIR}/*")
        foreach(FUZZER ${FUZZERS})
            add_executable(${FUZZER}_fuzzer test/fuzz/${FUZZER}_fuzzer.rs)
            configure_test_executable(${FUZZER}_fuzzer)
            target_link_libraries(${FUZZER}_fuzzer zlibcrate)
            set(FUZZER_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:${FUZZER}_fuzzer> ${ALL_SRC_FILES})
            add_test(NAME ${FUZZER}_fuzzer COMMAND ${FUZZER_COMMAND})
        endforeach()
    endif()

    set(CVES CVE-2002-0059 CVE-2004-0797 CVE-2005-1849 CVE-2005-2096)
    foreach(CVE ${CVES})
        set(CVE_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:minigzip> -d)
        add_test(NAME ${CVE}
            COMMAND ${CMAKE_COMMAND}
            "-DCOMMAND=${CVE_COMMAND}"
            -DINPUT=${CMAKE_CURRENT_SOURCE_DIR}/test/${CVE}/test.gz
            "-DSUCCESS_EXIT=0;1"
            -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)
    endforeach()

    macro(minigzip_stdio_cmp target name path)
        set(GZ_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:${target}> -c)
        foreach(EXTRA_ARG IN ITEMS "${ARGN}")
            list(APPEND GZ_COMMAND ${EXTRA_ARG})
        endforeach()

        string(REPLACE ";" "" arg_list "${ARGN}")
        string(REPLACE "-" "" arg_list "${arg_list}")
        set(test_basename ${target}-${name}-${arg_list})

        # Test minigzip can decompress minigzip compressed output
        add_test(NAME ${test_basename}-compr
            COMMAND ${CMAKE_COMMAND}
            "-DCOMMAND=${GZ_COMMAND}"
            -DINPUT=${CMAKE_CURRENT_SOURCE_DIR}/${path}
            -DOUTPUT=${CMAKE_CURRENT_SOURCE_DIR}/${path}.gz
            "-DSUCCESS_EXIT=0;1"
            -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)
        set(GZ_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:${target}> -d)
        add_test(NAME ${test_basename}-uncompr
            COMMAND ${CMAKE_COMMAND}
            "-DCOMMAND=${GZ_COMMAND}"
            -DINPUT=${CMAKE_CURRENT_SOURCE_DIR}/${path}.gz
            -DOUTPUT=${CMAKE_CURRENT_SOURCE_DIR}/${path}.out
            "-DSUCCESS_EXIT=0;1"
            -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)
        add_test(NAME ${test_basename}-cmp
        COMMAND ${CMAKE_COMMAND} -E compare_files
            ${CMAKE_CURRENT_SOURCE_DIR}/${path}
            ${CMAKE_CURRENT_SOURCE_DIR}/${path}.out)

        if(NOT "${ARGN}" MATCHES "-T")
            # Transparent writing does not use gzip format
            find_program(GZIP gzip)
            if(GZIP)
                # Test gzip can decompress minigzip compressed output
                set(GZ_COMMAND ${GZIP} --decompress)
                add_test(NAME ${test_basename}-gzip-uncompr
                    COMMAND ${CMAKE_COMMAND}
                    "-DCOMMAND=${GZ_COMMAND}"
                    -DINPUT=${CMAKE_CURRENT_SOURCE_DIR}/${path}.gz
                    -DOUTPUT=${CMAKE_CURRENT_SOURCE_DIR}/${path}.gzip.out
                    "-DSUCCESS_EXIT=0;1"
                    -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)
                add_test(NAME ${test_basename}-gzip-uncompr-cmp
                    COMMAND ${CMAKE_COMMAND} -E compare_files
                        ${CMAKE_CURRENT_SOURCE_DIR}/${path}
                        ${CMAKE_CURRENT_SOURCE_DIR}/${path}.gzip.out)

                # Test minigzip can decompress gzip compressed output
                set(GZ_COMMAND ${GZIP} --stdout)
                add_test(NAME ${test_basename}-gzip-compr
                    COMMAND ${CMAKE_COMMAND}
                    "-DCOMMAND=${GZ_COMMAND}"
                    -DINPUT=${CMAKE_CURRENT_SOURCE_DIR}/${path}
                    -DOUTPUT=${CMAKE_CURRENT_SOURCE_DIR}/${path}.gzip.gz
                    "-DSUCCESS_EXIT=0;1"
                    -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)
                set(GZ_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:${target}> -d)
                add_test(NAME ${test_basename}-minigzip-uncompr
                    COMMAND ${CMAKE_COMMAND}
                    "-DCOMMAND=${GZ_COMMAND}"
                    -DINPUT=${CMAKE_CURRENT_SOURCE_DIR}/${path}.gzip.gz
                    -DOUTPUT=${CMAKE_CURRENT_SOURCE_DIR}/${path}.gzip.out
                    "-DSUCCESS_EXIT=0;1"
                    -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)
                add_test(NAME ${test_basename}-minigzip-cmp
                    COMMAND ${CMAKE_COMMAND} -E compare_files
                        ${CMAKE_CURRENT_SOURCE_DIR}/${path}
                        ${CMAKE_CURRENT_SOURCE_DIR}/${path}.gzip.out)
            endif()
        endif()
    endmacro()

    set(TEST_FILES "test/data/lcet10.txt" "test/data/fireworks.jpg" "test/data/paper-100k.pdf")
    set(OPEN_MODES -f -h -R -F -T)
    set(COMPRESSION_LEVELS -0 -1 -3 -6 -9)

    foreach(TEST_FILE ${TEST_FILES})
        foreach(COMPRESSION_LEVEL ${COMPRESSION_LEVELS})
            get_filename_component(TEST_NAME ${TEST_FILE} NAME_WE)
            minigzip_stdio_cmp(minigzip ${TEST_NAME} ${TEST_FILE} ${COMPRESSION_LEVEL})
            foreach(OPEN_MODE ${OPEN_MODES})
                minigzip_stdio_cmp(minigzip ${TEST_NAME} ${TEST_FILE} ${COMPRESSION_LEVEL} ${OPEN_MODE})
            endforeach()
        endforeach()
    endforeach()

    minigzip_stdio_cmp(minigzip "detect-text" "test/data/lcet10.txt" -A)
    minigzip_stdio_cmp(minigzip "detect-binary" "test/data/paper-100k.pdf" -A)

    if(NOT WIN32 AND ZLIB_COMPAT)
        add_executable(CVE-2003-0107 test/CVE-2003-0107.rs)
        target_link_libraries(CVE-2003-0107 zlibcrate)
        set(CVE20030107_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:CVE-2003-0107>)
        add_test(NAME CVE-2003-0107 COMMAND ${CVE20030107_COMMAND})
    endif()

    set(MAKEFIXED_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:makefixed>)
    add_test(NAME makefixed
        COMMAND ${CMAKE_COMMAND}
        "-DCOMMAND=${MAKEFIXED_COMMAND}"
        -DOUTPUT=${CMAKE_CURRENT_SOURCE_DIR}/inffixed._h
        -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)

    add_test(NAME makefixed-cmp
        COMMAND ${CMAKE_COMMAND} -E compare_files --ignore-eol
            ${CMAKE_CURRENT_SOURCE_DIR}/inffixed.rs
            ${CMAKE_CURRENT_SOURCE_DIR}/inffixed._h)

    set(MAKETREES_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:maketrees>)
    add_test(NAME maketrees
        COMMAND ${CMAKE_COMMAND}
        "-DCOMMAND=${MAKETREES_COMMAND}"
        -DOUTPUT=${CMAKE_CURRENT_SOURCE_DIR}/trees._h
        -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)

    set(MAKECRCT_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:makecrct>)
    add_test(NAME makecrct
        COMMAND ${CMAKE_COMMAND}
        "-DCOMMAND=${MAKECRCT_COMMAND}"
        -DOUTPUT=${CMAKE_CURRENT_SOURCE_DIR}/crc32._h
        -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)

    set(INFCOVER_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:infcover>)
    add_test(NAME infcover COMMAND ${INFCOVER_COMMAND})

    set(GH_361_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:minigzip> -4)
    add_test(NAME GH-361
        COMMAND ${CMAKE_COMMAND}
        "-DCOMMAND=${GH_361_COMMAND}"
        -DINPUT=${CMAKE_CURRENT_SOURCE_DIR}/test/GH-361/test.txt
        -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)

    set(GH_364_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:switchlevels> 1 5 9 3)
    add_test(NAME GH-364
            COMMAND ${CMAKE_COMMAND}
            "-DCOMMAND=${GH_364_COMMAND}"
            -DINPUT=${CMAKE_CURRENT_SOURCE_DIR}/test/GH-364/test.bin
            -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)

    set(GH_382_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:minideflate> -c -m 1 -w -15 -1 -s 4)
    add_test(NAME GH-382-deflate COMMAND
            COMMAND ${CMAKE_COMMAND}
            "-DCOMMAND=${GH_382_COMMAND}"
            -DINPUT=${CMAKE_CURRENT_SOURCE_DIR}/test/GH-382/defneg3.dat
            -DOUTPUT=${CMAKE_CURRENT_SOURCE_DIR}/test/GH-382/defneg3.dat.zz
            -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)

    set(GH_382_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:minideflate> -c -d -m 1 -w -15)
    add_test(NAME GH-382-inflate COMMAND
            COMMAND ${CMAKE_COMMAND}
            "-DCOMMAND=${GH_382_COMMAND}"
            -DINPUT=${CMAKE_CURRENT_SOURCE_DIR}/test/GH-382/defneg3.dat.zz
            -DOUTPUT=${CMAKE_CURRENT_SOURCE_DIR}/test/GH-382/defneg3.dat.out
            -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)

    add_test(NAME GH-382-cmp
            COMMAND ${CMAKE_COMMAND} -E compare_files
            ${CMAKE_CURRENT_SOURCE_DIR}/test/GH-382/defneg3.dat
            ${CMAKE_CURRENT_SOURCE_DIR}/test/GH-382/defneg3.dat.out)

    set(GH_536_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:switchlevels> 6 9744 1 91207)
    add_test(NAME GH-536-segfault
            COMMAND ${CMAKE_COMMAND}
            "-DCOMMAND=${GH_536_COMMAND}"
            -DINPUT=${CMAKE_CURRENT_SOURCE_DIR}/test/data/lcet10.txt
            -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)

    set(GH_536_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:switchlevels> 6 88933 1 195840 2 45761)
    add_test(NAME GH-536-incomplete-read
            COMMAND ${CMAKE_COMMAND}
            "-DCOMMAND=${GH_536_COMMAND}"
            -DINPUT=${CMAKE_CURRENT_SOURCE_DIR}/test/data/lcet10.txt
            -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)

    set(GH_536_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:switchlevels> 6 15248 1 1050 2 25217)
    add_test(NAME GH-536-deflate-zero-stored-block
            COMMAND ${CMAKE_COMMAND}
            "-DCOMMAND=${GH_536_COMMAND}"
            -DINPUT=${CMAKE_CURRENT_SOURCE_DIR}/test/data/lcet10.txt
            -DOUTPUT=${CMAKE_CURRENT_SOURCE_DIR}/test/data/lcet10-zl.txt.gz
            -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)

    set(GH_536_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:minigzip> -d)
    add_test(NAME GH-536-inflate-zero-stored-block
        COMMAND ${CMAKE_COMMAND}
        "-DCOMMAND=${GH_536_COMMAND}"
        -DINPUT=${CMAKE_CURRENT_SOURCE_DIR}/test/data/lcet10-zl.txt.gz
        -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/run-and-redirect.cmake)
endif()

FEATURE_SUMMARY(WHAT ALL INCLUDE_QUIET_PACKAGES)
