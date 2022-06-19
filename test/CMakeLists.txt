cmake_minimum_required(VERSION 4.4)

set(TEST_SRCS
    test_adler32.rs
    test_aligned_alloc.rs
    test_compare256.rs
    test_compress.rs
    test_compress_bound.rs
    test_crc32.rs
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
    test_inflate_sync.rs
    test_large_buffers.rs
    test_small_buffers.rs
    test_version.rs
    )

if(WITH_GZFILEOP)
    list(APPEND TEST_SRCS test_gzio.rs)
endif()

add_test_executable(gtest_zlib test_main.rs)
list(TRANSFORM TEST_SRCS PREPEND ${CMAKE_CURRENT_SOURCE_DIR}/)
set_target_properties(gtest_zlib PROPERTIES LINK_DEPENDS "${TEST_SRCS}")

if(ZLIB_DUAL_LINK AND NOT ZLIB_COMPAT)
    if(ZLIB_FOUND)
        message(STATUS "Added dual linking tests against zlib")
        message(STATUS "  Zlib include dir: ${ZLIB_INCLUDE_DIR}")
        message(STATUS "  Zlib libraries: ${ZLIB_LIBRARIES}")
    else()
        message(WARNING "Zlib not found, skipping dual linking tests")
    endif()
endif()

target_link_libraries(gtest_zlib zlibcrate)

if(ZLIB_ENABLE_TESTS)
    add_test(NAME gtest_zlib
        COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:gtest_zlib>)
endif()
