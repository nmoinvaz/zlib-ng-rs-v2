# detect-coverage.cmake -- Detect supported compiler coverage flags
# Licensed under the Zlib license, see LICENSE.md for details

# Attempt to enable gcov-style code coverage
macro(add_code_coverage)
    string(APPEND CMAKE_Rust_FLAGS " -C instrument-coverage")
    message(STATUS "Code coverage enabled using: -C instrument-coverage")
endmacro()
