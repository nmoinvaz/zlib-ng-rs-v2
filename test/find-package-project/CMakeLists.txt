cmake_minimum_required(VERSION 4.4)

# CMake accepts only the value that its own version expects. This one is for 4.4 and 4.5.
if(NOT DEFINED CMAKE_EXPERIMENTAL_RUST)
    set(CMAKE_EXPERIMENTAL_RUST "b6fdddce-bf66-41a5-bc5f-077f6fa4d2a1")
endif()

project(zlib-ng-find-package-test C Rust)
set(CMAKE_Rust_EDITION 2024)

option(CONSUMER_ZLIB_COMPAT "Consume the package under its zlib-compat name" OFF)

# Config mode is mandatory. In compat mode the builtin FindZLIB module would
# otherwise resolve the system zlib instead of the package under test.
if(CONSUMER_ZLIB_COMPAT)
    find_package(ZLIB REQUIRED CONFIG)
    set(ZLIB_TARGET ZLIB::ZLIB)
else()
    find_package(zlib-ng REQUIRED CONFIG)
    set(ZLIB_TARGET zlib-ng::zlib)
endif()

add_executable(app main.rs)
if(CONSUMER_ZLIB_COMPAT)
    target_link_options(app PRIVATE "--cfg=feature=\"consumer_zlib_compat\"")
endif()
# Without cargo, the program gets the installed library instead of the crate.
target_link_options(app PRIVATE --cfg=installed)
target_link_libraries(app ${ZLIB_TARGET})
