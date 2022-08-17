cmake_minimum_required(VERSION 4.4)

# CMake accepts only the value that its own version expects. This one is for 4.4 and 4.5.
if(NOT DEFINED CMAKE_EXPERIMENTAL_RUST)
    set(CMAKE_EXPERIMENTAL_RUST "b6fdddce-bf66-41a5-bc5f-077f6fa4d2a1")
endif()

project(zlib-ng-add-subdirecory-test C Rust)
set(CMAKE_Rust_EDITION 2024)

include(CTest)

set(BUILD_SHARED_LIBS OFF)
set(ZLIB_ENABLE_TESTS ON CACHE BOOL "Build test binaries" FORCE)

add_subdirectory(../.. zlib-ng)

add_executable(app main.rs)
target_link_libraries(app zlibcrate)
