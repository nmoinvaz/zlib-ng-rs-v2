# rust.cmake -- What CMake's Rust support needs to build this library

set(CMAKE_Rust_EDITION 2024)
# A library gets only these flags, not the options of its target.
string(APPEND CMAKE_Rust_FLAGS " -A warnings -C panic=abort")
if(CMAKE_Rust_COMPILER_TARGET)
    string(APPEND CMAKE_Rust_FLAGS " --target=${CMAKE_Rust_COMPILER_TARGET}")
    if(MSVC)
        string(APPEND CMAKE_Rust_FLAGS " -C linker=\"${CMAKE_LINKER}\"")
    else()
        string(APPEND CMAKE_Rust_FLAGS " -C linker=${CMAKE_C_COMPILER}")
    endif()
endif()

set(CMAKE_Rust_USING_LINKER_LLD "-C link-arg=-fuse-ld=lld")

# CMake 4.5 knows no soname for Rust, so it would leave out the version of the library.
if(APPLE)
    set(CMAKE_SHARED_LIBRARY_SONAME_Rust_FLAG "-C link-arg=-Wl,-install_name,@rpath/")
elseif(UNIX)
    set(CMAKE_SHARED_LIBRARY_SONAME_Rust_FLAG "-C link-arg=-Wl,-soname,")
endif()

# Turns on a feature of the sources. Cargo.toml has the same ones.
macro(add_feature name)
    string(APPEND CMAKE_Rust_FLAGS " --cfg feature=\\\"${name}\\\"")
    list(APPEND ZLIB_FEATURES ${name})
endmacro()

macro(add_debug_feature name)
    string(APPEND CMAKE_Rust_FLAGS_DEBUG " --cfg feature=\\\"${name}\\\"")
endmacro()

# Turns on a sanitizer if the compiler has it. Only the nightly compiler has most of them.
macro(add_sanitizer title flags level)
    file(WRITE ${CMAKE_CURRENT_BINARY_DIR}/sanitizer.rs "fn main() {}")
    separate_arguments(sanitizer_flags UNIX_COMMAND "${flags}")
    execute_process(COMMAND ${CMAKE_Rust_COMPILER} ${sanitizer_flags} --emit=metadata --out-dir ${CMAKE_CURRENT_BINARY_DIR} ${CMAKE_CURRENT_BINARY_DIR}/sanitizer.rs
        RESULT_VARIABLE sanitizer_result OUTPUT_QUIET ERROR_QUIET)
    if(sanitizer_result EQUAL 0)
        message(STATUS "${title} sanitizer is enabled: ${flags}")
        string(APPEND CMAKE_Rust_FLAGS " ${flags}")
    else()
        message(${level} "${title} sanitizer is not supported")
    endif()
endmacro()

# check_target_feature(<features> <variable> [NEEDS <feature>])
# Checks whether the compiler knows all of these target features. A feature after NEEDS has to be on already,
# and with native instructions the processor has to have all of them.
function(check_target_feature features variable)
    if(NOT DEFINED ${variable})
        if(CMAKE_Rust_COMPILER_TARGET)
            set(target --target=${CMAKE_Rust_COMPILER_TARGET})
        endif()
        execute_process(COMMAND ${CMAKE_Rust_COMPILER} ${target} --print target-features OUTPUT_VARIABLE known ERROR_QUIET)
        set(found TRUE)
        string(REPLACE "," ";" features "${features}")
        foreach(feature IN LISTS features)
            if(NOT known MATCHES "\n *${feature} ")
                set(found FALSE)
            endif()
        endforeach()
        set(needed "")
        if(ARGC GREATER 3)
            list(APPEND needed ${ARGV3})
        endif()
        if(NATIVEFLAG)
            list(APPEND needed ${features})
        endif()
        if(needed)
            separate_arguments(flags UNIX_COMMAND "${CMAKE_Rust_FLAGS} ${NATIVEFLAG}")
            # The variable lets the stable compiler list its unstable features too.
            execute_process(COMMAND ${CMAKE_COMMAND} -E env RUSTC_BOOTSTRAP=1 ${CMAKE_Rust_COMPILER} ${target} ${flags} --print cfg
                OUTPUT_VARIABLE enabled ERROR_QUIET)
            foreach(feature IN LISTS needed)
                if(NOT enabled MATCHES "target_feature=\"${feature}\"")
                    set(found FALSE)
                endif()
            endforeach()
        endif()
        message(STATUS "Performing Test ${variable} - ${found}")
        set(${variable} ${found} CACHE INTERNAL "Target features ${features}")
    endif()
endfunction()

# The compiler finds all files through lib.rs, but CMake looks for changes only in the file that it passes on.
# So this file is a copy in the build directory, which is made again after a change in any of them.
macro(add_crate_root)
    set_source_files_properties(${ARGN} PROPERTIES HEADER_FILE_ONLY ON)
    set(ZLIB_ROOT ${CMAKE_CURRENT_BINARY_DIR}/z.rs)
    file(GLOB ZLIB_FILES ${CMAKE_CURRENT_SOURCE_DIR}/*.rs ${CMAKE_CURRENT_SOURCE_DIR}/arch/*/*.rs)
    add_custom_command(OUTPUT ${ZLIB_ROOT}
        COMMAND ${CMAKE_COMMAND} -DDIR=${CMAKE_CURRENT_SOURCE_DIR} -DOUTPUT=${ZLIB_ROOT} -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/crate-root.cmake
        DEPENDS ${ZLIB_FILES} VERBATIM)
    if(NOT "${ZLIB_SYMBOL_PREFIX}" STREQUAL "")
        add_feature(zlib_symbol_prefix)
    endif()
    # The sources use these variables, which cargo sets.
    foreach(step COMPILE LINK)
        set_property(DIRECTORY PROPERTY RULE_LAUNCH_${step}
            "${CMAKE_COMMAND} -E env CARGO_MANIFEST_DIR=${CMAKE_CURRENT_SOURCE_DIR} ZLIB_SYMBOL_PREFIX=${ZLIB_SYMBOL_PREFIX}")
    endforeach()
endmacro()

# The programs and tests use the crate instead of one of the libraries. Tests need panics that unwind.
macro(add_crate)
    add_library(zlibcrate OBJECT ${ZLIB_ROOT})
    target_compile_options(zlibcrate PRIVATE "SHELL:-C panic=unwind")
    # The compiler names its temporary files after the library, so libraries with the same name take turns.
    foreach(library ${ARGN})
        if(TARGET ${library})
            if(previous)
                add_dependencies(${library} ${previous})
            endif()
            set(previous ${library})
        endif()
    endforeach()
    unset(previous)
endmacro()

# Makes a program whose tests run in the test harness of Rust.
macro(add_test_executable name)
    add_executable(${name} ${ARGN})
    target_link_options(${name} PRIVATE --test "SHELL:-C panic=unwind")
endmacro()
