cmake_minimum_required(VERSION 4.4)

set(CMAKE_MACOSX_RPATH 1)

# parse the full version number from zlib.rs and include in ZLIB_FULL_VERSION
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

project(zlib 
  VERSION ${ZLIB_HEADER_VERSION}
  LANGUAGES C Rust)

include(cmake/rust.cmake)

set(INSTALL_BIN_DIR "${CMAKE_INSTALL_PREFIX}/bin" CACHE PATH "Installation directory for executables")
set(INSTALL_LIB_DIR "${CMAKE_INSTALL_PREFIX}/lib" CACHE PATH "Installation directory for libraries")
set(INSTALL_INC_DIR "${CMAKE_INSTALL_PREFIX}/include" CACHE PATH "Installation directory for headers")
set(INSTALL_MAN_DIR "${CMAKE_INSTALL_PREFIX}/share/man" CACHE PATH "Installation directory for manual pages")
set(INSTALL_PKGCONFIG_DIR "${CMAKE_INSTALL_PREFIX}/share/pkgconfig" CACHE PATH "Installation directory for pkgconfig (.pc) files")

include(CheckTypeSize)
include(CheckFunctionExists)
include(CMakeDependentOption)
include(FeatureSummary)

# make sure we use an appropriate BUILD_TYPE by default, "Release" to be exact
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
if(CMAKE_OSX_ARCHITECTURES)
    # if multiple architectures are requested (universal build), pick only the first
    list(GET CMAKE_OSX_ARCHITECTURES 0 ARCH)
else()
    set(ARCH ${CMAKE_SYSTEM_PROCESSOR})
endif()
message(STATUS "Architecture: ${ARCH}")

if(CMAKE_TOOLCHAIN_FILE)
    message(STATUS "Using cmake toolchain: ${CMAKE_TOOLCHAIN_FILE}")
endif()

option (WITH_GZFILEOP "Compile with support for gzFile related functions" OFF)
option (ZLIB_COMPAT "Compile with zlib compatible API" OFF)
if (ZLIB_COMPAT)
    add_feature(zlib_compat)
    set (WITH_GZFILEOP ON)
    set (LIBNAME1 libz)
    set (LIBNAME2 zlib)
    set (SUFFIX "")
else()
    set (LIBNAME1 libz-ng)
    set (LIBNAME2 zlib-ng)
    set (SUFFIX "-ng")
endif (ZLIB_COMPAT)

if (WITH_GZFILEOP)
    add_feature(with_gzfileop)
endif (WITH_GZFILEOP)

option(WITH_SANITIZERS "Build with address sanitizer and all supported sanitizers other than memory sanitizer" OFF)
option(WITH_MSAN "Build with memory sanitizer" OFF)
option(WITH_FUZZERS "Build test/fuzz" OFF)
option(WITH_OPTIM "Build with optimisation" ON)
option(WITH_NEW_STRATEGIES "Use new strategies" ON)
option(WITH_NATIVE_INSTRUCTIONS
    "Instruct the compiler to use the full instruction set on this host (rustc -C target-cpu=native)" OFF)
if("${ARCH}" MATCHES "arm" OR "${ARCH}" MATCHES "aarch64")
    option(WITH_ACLE "Build with ACLE CRC" ON)
    option(WITH_NEON "Build with NEON intrinsics" ON)
endif()

if("${ARCH}" MATCHES "s390x")
    option(WITH_DFLTCC_DEFLATE "Use DEFLATE COMPRESSION CALL instruction for compression on IBM Z" OFF)
    option(WITH_DFLTCC_INFLATE "Use DEFLATE COMPRESSION CALL instruction for decompression on IBM Z" OFF)
endif()

if(WITH_NATIVE_INSTRUCTIONS)
    set(NATIVEFLAG "-C target-cpu=native")
    string(APPEND CMAKE_Rust_FLAGS " ${NATIVEFLAG}")
endif()
if("${ARCH}" MATCHES "arm")
    execute_process(COMMAND "${CC}" "-dumpmachine"
                    OUTPUT_VARIABLE GCC_MACHINE)
endif()

add_feature_info(ZLIB_COMPAT ZLIB_COMPAT "Provide a zlib-compatible API")
add_feature_info(WITH_GZFILEOP WITH_GZFILEOP "Compile with support for gzFile-related functions")
add_feature_info(WITH_OPTIM WITH_OPTIM "Build with optimisation")
add_feature_info(WITH_SANITIZERS WITH_SANITIZERS "Build with address sanitizer and all supported sanitizers other than memory sanitizer")
add_feature_info(WITH_MSAN WITH_MSAN "Build with memory sanitizer")
add_feature_info(WITH_FUZZERS WITH_FUZZERS "Build test/fuzz")
add_feature_info(WITH_NEW_STRATEGIES WITH_NEW_STRATEGIES "Use new strategies")
if("${ARCH}" MATCHES "arm" OR "${ARCH}" MATCHES "aarch64")
    add_feature_info(WITH_ACLE WITH_ACLE "Build with ACLE CRC")
    add_feature_info(WITH_NEON WITH_NEON "Build with NEON intrinsics")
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
   if (HAVE__OFF64_T)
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

if(WITH_SANITIZERS AND WITH_MSAN)
    message(FATAL_ERROR "Memory sanitizer is incompatible with address sanitizer")
endif()

if(WITH_MSAN)
    add_sanitizer("Memory" "-Z sanitizer=memory" STATUS)
endif()

if(WITH_SANITIZERS)
    add_sanitizer("Address" "-Z sanitizer=address" STATUS)
endif()

if(NOT CMAKE_C_COMPILER_ID STREQUAL "MSVC")
    add_feature(have_builtin_ctzl)
endif()

add_debug_feature(zlib_debug)

check_target_feature(sse2 HAVE_SSE2_INTRIN)

check_target_feature(sse4.2 HAVE_SSE42_INTRIN)
check_target_feature(sse4.2 HAVE_SSE42CRC_INTRIN)

if(NOT (APPLE AND ${ARCH} MATCHES "i386"))
    # the pclmul code currently crashes on Mac in 32bit mode. Avoid for now.
    check_target_feature(pclmulqdq HAVE_PCLMULQDQ_INTRIN)
else()
    set(HAVE_PCLMULQDQ_INTRIN NO)
endif()

# FORCE_SSE2 option will only be shown if HAVE_SSE2_INTRIN is true
if("${ARCH}" MATCHES "i[3-6]86")
    cmake_dependent_option(FORCE_SSE2 "Always assume CPU is SSE2 capable" OFF "HAVE_SSE2_INTRIN" OFF)
endif()

#
# Enable deflate_medium at level 4-6
#
if(NOT WITH_NEW_STRATEGIES)
    add_feature(no_medium_strategy)
endif()

set(ZLIB_ARCH_SRCS)
set(ARCHDIR "arch/generic")
if("${ARCH}" MATCHES "x86_64" OR "${ARCH}" MATCHES "AMD64" OR "${ARCH}" MATCHES "i[3-6]86")
    set(ARCHDIR "arch/x86")
    add_feature(unaligned_ok)
    add_feature_info(SSE2 1 "Support the SSE2 instruction set")
elseif("${ARCH}" MATCHES "arm" OR "${ARCH}" MATCHES "aarch64")
    set(ARCHDIR "arch/arm")
    add_feature(unaligned_ok)
elseif("${ARCH}" MATCHES "s390x")
    set(ARCHDIR "arch/s390")
else()
    message(STATUS "No optimized architecture: using ${ARCHDIR}")
endif()
if("${ARCH}" MATCHES "arm" OR "${ARCH}" MATCHES "aarch64")
    set(ZLIB_ARCH_SRCS ${ZLIB_ARCH_SRCS} ${ARCHDIR}/armfeature.rs ${ARCHDIR}/fill_window_arm.rs)
endif()
if(WITH_OPTIM)
    if("${ARCH}" MATCHES "arm")
        if(WITH_ACLE)
            set(ZLIB_ARCH_SRCS ${ZLIB_ARCH_SRCS} ${ARCHDIR}/crc32_acle.rs ${ARCHDIR}/insert_string_acle.rs)
            add_feature(arm_acle_crc_hash)
            string(APPEND CMAKE_Rust_FLAGS " -C target-feature=+crc")
            add_feature_info(ACLE_CRC 1 "Support CRC hash generation using the ACLE instruction set")
        endif()
        if(WITH_NEON)
            add_feature(arm_neon_adler32)
            string(APPEND CMAKE_Rust_FLAGS " -C target-feature=+neon")
            set(ZLIB_ARCH_SRCS ${ZLIB_ARCH_SRCS} ${ARCHDIR}/adler32_neon.rs)
            add_feature_info(NEON_FILLWINDOW 1 "Support NEON instructions in fill_window_arm")
        endif()
    elseif("${ARCH}" MATCHES "aarch64")
        if(WITH_ACLE)
            set(ZLIB_ARCH_SRCS ${ZLIB_ARCH_SRCS} ${ARCHDIR}/crc32_acle.rs ${ARCHDIR}/insert_string_acle.rs)
            add_feature(arm_acle_crc_hash)
            string(APPEND CMAKE_Rust_FLAGS " -C target-feature=+crc")
            add_feature_info(ACLE_CRC 1 "Support CRC hash generation using the ACLE instruction set")
        endif()
        # We need to check WITH_NEON first
        if(WITH_NEON)
            add_feature(arm_neon_adler32)
            string(APPEND CMAKE_Rust_FLAGS " -C target-feature=+neon")
            set(ZLIB_ARCH_SRCS ${ZLIB_ARCH_SRCS} ${ARCHDIR}/adler32_neon.rs)
            add_feature_info(NEON_FILLWINDOW 1 "Support NEON instructions in fill_window_arm")
        endif()
    elseif("${ARCHDIR}" MATCHES "arch/x86")
        add_feature(x86_cpuid)
        set(ZLIB_ARCH_SRCS ${ZLIB_ARCH_SRCS} ${ARCHDIR}/x86.rs)
        if(HAVE_SSE42_INTRIN)
            add_feature(x86_sse4_2_crc_hash)
            set(ZLIB_ARCH_SRCS ${ZLIB_ARCH_SRCS} ${ARCHDIR}/insert_string_sse.rs)
            add_feature_info(SSE4_CRC 1 "Support CRC hash generation using the SSE4.2 instruction set")
            if(HAVE_SSE42CRC_INTRIN)
                add_feature(x86_sse4_2_crc_intrin)
            endif()
            if(WITH_NEW_STRATEGIES)
                add_feature(x86_quick_strategy)
                set(ZLIB_ARCH_SRCS ${ZLIB_ARCH_SRCS} ${ARCHDIR}/deflate_quick.rs)
                add_feature_info(SSE4DEFLATE 1 "Support SSE4.2-accelerated quick compression")
            endif()
        endif()
        if(HAVE_SSE2_INTRIN)
            add_feature(x86_sse2)
            set(ZLIB_ARCH_SRCS ${ZLIB_ARCH_SRCS} ${ARCHDIR}/fill_window_sse.rs)
            if(NOT ${ARCH} MATCHES "x86_64")
                add_feature_info(FORCE_SSE2 FORCE_SSE2 "Assume CPU is SSE2 capable")
                if(FORCE_SSE2)
                    add_feature(x86_nocheck_sse2)
                endif()
            endif()
        endif()
        if(HAVE_PCLMULQDQ_INTRIN)
            add_feature(x86_pclmulqdq_crc)
            set(ZLIB_ARCH_SRCS ${ZLIB_ARCH_SRCS} ${ARCHDIR}/crc_folding.rs)
            add_feature_info(PCLMUL_CRC 1 "Support CRC hash generation using PCLMULQDQ")
        endif()
    elseif("${ARCH}" MATCHES "s390x")
        if(WITH_DFLTCC_DEFLATE OR WITH_DFLTCC_INFLATE)
            set(ZLIB_ARCH_SRCS ${ZLIB_ARCH_SRCS} ${ARCHDIR}/dfltcc_common.rs)
        endif()
        if(WITH_DFLTCC_DEFLATE)
            add_feature(s390_dfltcc_deflate)
            set(ZLIB_ARCH_SRCS ${ZLIB_ARCH_SRCS} ${ARCHDIR}/dfltcc_deflate.rs)
        endif()
        if(WITH_DFLTCC_INFLATE)
            add_feature(s390_dfltcc_inflate)
            set(ZLIB_ARCH_SRCS ${ZLIB_ARCH_SRCS} ${ARCHDIR}/dfltcc_inflate.rs)
        endif()
    endif()
endif()
message(STATUS "Architecture-specific source files: ${ZLIB_ARCH_SRCS}")

set(ZLIB_PC ${CMAKE_CURRENT_BINARY_DIR}/${LIBNAME2}.pc)
configure_file( ${CMAKE_CURRENT_SOURCE_DIR}/zlib.pc.cmakein
		${ZLIB_PC} @ONLY)


#============================================================================
# zlib
#============================================================================

set(ZLIB_PUBLIC_HDRS
    zconf.rs
    zlib.rs
)
set(ZLIB_PRIVATE_HDRS
    gzguts.rs
    inffixed.rs
)
set(ZLIB_SRCS
    adler32.rs
    compress.rs
    crc32.rs
    deflate.rs
    deflate_fast.rs
    deflate_medium.rs
    deflate_slow.rs
    functable.rs
    inflate.rs
    infback.rs
    inftrees.rs
    inffast.rs
    trees.rs
    uncompr.rs
    zutil.rs
)
if (WITH_GZFILEOP)
    set(ZLIB_GZFILE_SRCS
        gzclose.rs
        gzlib.rs
        gzread.rs
        gzwrite.rs
    )
else()
    set(ZLIB_GZFILE_SRCS
    )
endif (WITH_GZFILEOP)

if (ZLIB_COMPAT)
    set(ZLIB_FULL_VERSION ${ZLIB_HEADER_VERSION})
else()
    set(ZLIB_FULL_VERSION ${ZLIBNG_HEADER_VERSION})
endif()

add_crate_root(${ZLIB_SRCS} ${ZLIB_GZFILE_SRCS} ${ZLIB_ARCH_SRCS} ${ZLIB_PUBLIC_HDRS} ${ZLIB_PRIVATE_HDRS})

add_library(zlib SHARED ${ZLIB_ROOT} ${ZLIB_SRCS} ${ZLIB_GZFILE_SRCS} ${ZLIB_ARCH_SRCS} ${ZLIB_PUBLIC_HDRS} ${ZLIB_PRIVATE_HDRS})
add_library(zlibstatic STATIC ${ZLIB_ROOT} ${ZLIB_SRCS} ${ZLIB_GZFILE_SRCS} ${ZLIB_ARCH_SRCS} ${ZLIB_PUBLIC_HDRS} ${ZLIB_PRIVATE_HDRS})

# The programs and tests use this.
add_crate(zlibstatic zlib)

set_target_properties(zlib PROPERTIES SOVERSION 1)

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
    # On unix-like platforms the library is almost always called libz
    set_target_properties(zlib zlibstatic PROPERTIES OUTPUT_NAME z${SUFFIX})
elseif(MSYS)
   # Suppress version number from shared library name
   set(CMAKE_SHARED_LIBRARY_NAME_WITH_VERSION 0)
elseif(BUILD_SHARED_LIBS AND WIN32)
    # Creates zlib1.dll when building shared library version
    set_target_properties(zlib PROPERTIES SUFFIX "1.dll")
endif()

if(NOT SKIP_INSTALL_LIBRARIES AND NOT SKIP_INSTALL_ALL )
    install(TARGETS zlib zlibstatic
        RUNTIME DESTINATION "${INSTALL_BIN_DIR}"
        ARCHIVE DESTINATION "${INSTALL_LIB_DIR}"
        LIBRARY DESTINATION "${INSTALL_LIB_DIR}" )
endif()
if(NOT SKIP_INSTALL_FILES AND NOT SKIP_INSTALL_ALL )
    install(FILES zlib.3 DESTINATION "${INSTALL_MAN_DIR}/man3" RENAME zlib${SUFFIX}.3)
endif()
if(NOT SKIP_INSTALL_FILES AND NOT SKIP_INSTALL_ALL )
    install(FILES ${ZLIB_PC} DESTINATION "${INSTALL_PKGCONFIG_DIR}")
endif()

#============================================================================
# Example binaries
#============================================================================

option(ZLIB_ENABLE_TESTS "Build test binaries" ON)
if (ZLIB_ENABLE_TESTS)
    enable_testing()
    add_executable(example test/example.rs)
    target_link_libraries(example zlibcrate)
    add_test(NAME example COMMAND example${CMAKE_EXECUTABLE_SUFFIX})

    add_executable(minigzip test/minigzip.rs)
    target_link_libraries(minigzip zlibcrate)

    if(WITH_FUZZERS)
        add_executable(checksum_fuzzer test/fuzz/checksum_fuzzer.rs)
        add_executable(compress_fuzzer test/fuzz/compress_fuzzer.rs)
        add_executable(example_small_fuzzer test/fuzz/example_small_fuzzer.rs)
        add_executable(example_large_fuzzer test/fuzz/example_large_fuzzer.rs)
        add_executable(example_flush_fuzzer test/fuzz/example_flush_fuzzer.rs)
        add_executable(example_dict_fuzzer test/fuzz/example_dict_fuzzer.rs)
        add_executable(minigzip_fuzzer test/fuzz/minigzip_fuzzer.rs)

        target_link_libraries(checksum_fuzzer zlibcrate)
        target_link_libraries(compress_fuzzer zlibcrate)
        target_link_libraries(example_small_fuzzer zlibcrate)
        target_link_libraries(example_large_fuzzer zlibcrate)
        target_link_libraries(example_flush_fuzzer zlibcrate)
        target_link_libraries(example_dict_fuzzer zlibcrate)
        target_link_libraries(minigzip_fuzzer zlibcrate)

        file(GLOB ALL_SRC_FILES "${CMAKE_CURRENT_SOURCE_DIR}/*")
        add_test(checksum_fuzzer checksum_fuzzer${CMAKE_EXECUTABLE_SUFFIX} ${ALL_SRC_FILES})
        add_test(compress_fuzzer compress_fuzzer${CMAKE_EXECUTABLE_SUFFIX} ${ALL_SRC_FILES})
        add_test(example_small_fuzzer example_small_fuzzer${CMAKE_EXECUTABLE_SUFFIX} ${ALL_SRC_FILES})
        add_test(example_large_fuzzer example_large_fuzzer${CMAKE_EXECUTABLE_SUFFIX} ${ALL_SRC_FILES})
        add_test(example_flush_fuzzer example_flush_fuzzer${CMAKE_EXECUTABLE_SUFFIX} ${ALL_SRC_FILES})
        add_test(example_dict_fuzzer example_dict_fuzzer${CMAKE_EXECUTABLE_SUFFIX} ${ALL_SRC_FILES})
        add_test(minigzip_fuzzer minigzip_fuzzer${CMAKE_EXECUTABLE_SUFFIX} ${ALL_SRC_FILES})
    endif()
endif()

FEATURE_SUMMARY(WHAT ALL INCLUDE_QUIET_PACKAGES)
