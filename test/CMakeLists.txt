cmake_minimum_required(VERSION 4.4)

file(GLOB TEST_SRCS
    LIST_DIRECTORIES false
    RELATIVE ${CMAKE_CURRENT_SOURCE_DIR}
    ${CMAKE_CURRENT_SOURCE_DIR}/test_*.cc)

add_test_executable(gtest_zlib test_main.rs)
list(TRANSFORM TEST_SRCS PREPEND ${CMAKE_CURRENT_SOURCE_DIR}/)
set_target_properties(gtest_zlib PROPERTIES LINK_DEPENDS "${TEST_SRCS}")

target_link_libraries(gtest_zlib zlibcrate)

if(ZLIB_ENABLE_TESTS)
    add_test(NAME gtest_zlib
        COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:gtest_zlib>)
endif()
