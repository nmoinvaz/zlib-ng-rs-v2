cmake_minimum_required(VERSION 4.4)

# Public API benchmarks
set(BENCH_PUBLIC_SRCS
    benchmark_compress.rs
    benchmark_corpora.rs
    benchmark_data_types.rs
    benchmark_inflate.rs
    benchmark_inflate_chunked.rs
    benchmark_uncompress.rs
    benchmark_main.rs
    )

add_executable(benchmark_zlib benchmark_main.rs)
list(TRANSFORM BENCH_PUBLIC_SRCS PREPEND ${CMAKE_CURRENT_SOURCE_DIR}/)
set_target_properties(benchmark_zlib PROPERTIES LINK_DEPENDS "${BENCH_PUBLIC_SRCS}")

target_link_libraries(benchmark_zlib zlibcrate)

add_test(NAME benchmark_zlib
    COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:benchmark_zlib> "--benchmark_min_time=0")

