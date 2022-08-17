cmake_minimum_required(VERSION 4.4)

set(FUZZERS
    fuzzer_checksum
    fuzzer_compress
    fuzzer_example_small
    fuzzer_example_large
    fuzzer_example_flush
    fuzzer_example_dict
    )

if(WITH_GZFILEOP)
    list(APPEND FUZZERS fuzzer_minigzip)
endif()

foreach(FUZZER ${FUZZERS})
    add_executable(${FUZZER} ${FUZZER}.rs)

    target_link_libraries(${FUZZER} zlibcrate)

    if(ZLIB_ENABLE_TESTS)
        file(GLOB FUZZER_TEST_FILES ${PROJECT_SOURCE_DIR}/*)
        set(FUZZER_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:${FUZZER}> ${FUZZER_TEST_FILES})
        add_test(NAME ${FUZZER} COMMAND ${FUZZER_COMMAND})
    endif()
endforeach()
