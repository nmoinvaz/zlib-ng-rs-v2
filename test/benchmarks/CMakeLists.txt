cmake_minimum_required(VERSION 4.4)

set(PROGRAM_SRCS
    benchmark_adler32.rs
    benchmark_adler32_copy.rs
    benchmark_compare256.rs
    benchmark_compare256_rle.rs
    benchmark_compress.rs
    benchmark_crc32.rs
    benchmark_crc32_copy.rs
    benchmark_insert_string.rs
    benchmark_inflate.rs
    benchmark_slidehash.rs
    benchmark_uncompress.rs
)
add_executable(benchmark_zlib benchmark_main.rs)
list(TRANSFORM PROGRAM_SRCS PREPEND ${CMAKE_CURRENT_SOURCE_DIR}/)
set_target_properties(benchmark_zlib PROPERTIES LINK_DEPENDS "${PROGRAM_SRCS}")

target_link_libraries(benchmark_zlib zlibcrate)

add_test(NAME benchmark_zlib
    COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:benchmark_zlib> "--benchmark_min_time=0")

