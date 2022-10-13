cmake_minimum_required(VERSION 4.4)

macro(configure_test_executable target)
    set_target_properties(${target} PROPERTIES RUNTIME_OUTPUT_DIRECTORY ${PROJECT_BINARY_DIR})
    if(NOT WITH_GZFILEOP)
        target_link_options(${target} PRIVATE "--cfg=feature=\"with_gzfileop\"")
    endif()
endmacro()

if(ZLIBNG_ENABLE_TESTS)
    add_feature(zlibng_enable_tests)
endif()

add_executable(example example.rs)
configure_test_executable(example)
target_link_libraries(example zlibcrate)
add_test(NAME example COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:example>)

add_executable(minigzip minigzip.rs)
configure_test_executable(minigzip)
target_link_libraries(minigzip zlibcrate)
set(MINIGZIP_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:minigzip>)

add_executable(minideflate minideflate.rs)
configure_test_executable(minideflate)
target_link_libraries(minideflate zlibcrate)
set(MINIDEFLATE_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:minideflate>)

if(INSTALL_UTILS)
    install(TARGETS minigzip minideflate
        RUNTIME DESTINATION "${BIN_INSTALL_DIR}"
        ARCHIVE DESTINATION "${LIB_INSTALL_DIR}"
        LIBRARY DESTINATION "${LIB_INSTALL_DIR}")
endif()

add_executable(switchlevels switchlevels.rs)
configure_test_executable(switchlevels)
target_link_libraries(switchlevels zlibcrate)
set(SWITCHLEVELS_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:switchlevels>)

add_executable(infcover infcover.rs)
configure_test_executable(infcover)
target_link_libraries(infcover zlibcrate)
# infcover references zng_inflate_table() and struct inflate_state, which are internal to zlib-ng.
if(ZLIBNG_ENABLE_TESTS)
    add_test(NAME infcover COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:infcover>)
endif()

add_executable(makefixed ${PROJECT_SOURCE_DIR}/tools/makefixed.rs)
target_link_libraries(makefixed zlibcrate)
configure_test_executable(makefixed)
set(MAKEFIXED_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:makefixed>)

add_executable(maketrees ${PROJECT_SOURCE_DIR}/tools/maketrees.rs)
target_link_libraries(maketrees zlibcrate)
configure_test_executable(maketrees)
set(MAKETREES_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:maketrees>)

add_executable(makecrct ${PROJECT_SOURCE_DIR}/tools/makecrct.rs)
target_link_libraries(makecrct zlibcrate)
configure_test_executable(makecrct)
set(MAKECRCT_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:makecrct>)

# Emscripten does not support large amounts of data via stdin/out
# https://github.com/emscripten-core/emscripten/issues/16755#issuecomment-1102732849
if(NOT BASEARCH_WASM32_FOUND)
    # Runs tests targeting CVEs
    include(cmake/test-cves.cmake)

    # Run tests with data files
    include(cmake/test-data.cmake)

    # Run tests targeting GitHub issues
    include(cmake/test-issues.cmake)

    # Run tests targeting tools
    include(cmake/test-tools.cmake)
endif()

if(WITH_FUZZERS)
    add_subdirectory(fuzz)
endif()

if(WITH_BENCHMARKS)
    add_subdirectory(benchmarks)
endif()

if(WITH_GTEST)
    set(TEST_SRCS
        test_compress.rs
        test_compress_bound.rs
        test_cve-2003-0107.rs
        test_deflate_bound.rs
        test_deflate_copy.rs
        test_deflate_dict.rs
        test_deflate_hash_head_0.rs
        test_deflate_header.rs
        test_deflate_params.rs
        test_deflate_pending.rs
        test_deflate_prime.rs
        test_deflate_quick_bi_valid.rs
        test_deflate_quick_block_open.rs
        test_deflate_tune.rs
        test_dict.rs
        test_inflate_adler32.rs
        test_large_buffers.rs
        test_raw.rs
        test_small_buffers.rs
        test_small_window.rs
        )

    if(WITH_GZFILEOP)
        list(APPEND TEST_SRCS test_gzio.rs)
    endif()

    if(ZLIBNG_ENABLE_TESTS)
        list(APPEND TEST_SRCS
             test_adler32.rs             # adler32_neon(), etc
             test_aligned_alloc.rs       # zng_alloc_aligned()
             test_compare256.rs          # compare256_neon(), etc
             test_crc32.rs               # crc32_acle(), etc
             test_inflate_sync.rs        # expects a certain compressed block layout
             test_main.rs                # cpu_check_features()
             test_version.rs             # expects a fixed version string
             )
    endif()

    add_test_executable(gtest_zlib test_main.rs)
    list(TRANSFORM TEST_SRCS PREPEND ${CMAKE_CURRENT_SOURCE_DIR}/)
    set_target_properties(gtest_zlib PROPERTIES LINK_DEPENDS "${TEST_SRCS}")
    configure_test_executable(gtest_zlib)

    if(NOT ZLIB_COMPAT AND DEFINED ZLIB_LIBRARIES AND DEFINED ZLIB_INCLUDE_DIR)
        if(NOT IS_ABSOLUTE ${ZLIB_LIBRARIES})
            get_filename_component(ZLIB_ABSOLUTE_PATH
                "${CMAKE_CURRENT_SOURCE_DIR}/${ZLIB_LIBRARIES}"
                ABSOLUTE)
        else()
            set(ZLIB_ABSOLUTE_PATH ${ZLIB_LIBRARIES})
        endif()

        message(STATUS "Added dual linking tests against zlib")
        message(STATUS "  Zlib include dir: ${ZLIB_INCLUDE_DIR}")
        message(STATUS "  Zlib libraries: ${ZLIB_ABSOLUTE_PATH}")
    endif()

    # Link statically in order to test internal zlib-ng functions.
    target_link_libraries(gtest_zlib zlibcrate)

    add_test(NAME gtest_zlib
        COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:gtest_zlib>)
endif()
