macro(configure_util_executable target)
    set_target_properties(${target} PROPERTIES RUNTIME_OUTPUT_DIRECTORY ${PROJECT_BINARY_DIR})
    if(NOT WITH_GZFILEOP)
        target_link_options(${target} PRIVATE "--cfg=feature=\"with_gzfileop\"")
    endif()
endmacro()

add_executable(minigzip minigzip.rs)
configure_util_executable(minigzip)
target_link_libraries(minigzip zlibcrate)
set(MINIGZIP_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:minigzip> PARENT_SCOPE)

add_executable(minideflate minideflate.rs)
configure_util_executable(minideflate)
target_link_libraries(minideflate zlibcrate)
set(MINIDEFLATE_COMMAND ${CMAKE_CROSSCOMPILING_EMULATOR} $<TARGET_FILE:minideflate> PARENT_SCOPE)

if(INSTALL_UTILS)
    install(TARGETS minigzip minideflate
        RUNTIME DESTINATION "${CMAKE_INSTALL_BINDIR}"
        ARCHIVE DESTINATION "${CMAKE_INSTALL_LIBDIR}"
        LIBRARY DESTINATION "${CMAKE_INSTALL_LIBDIR}")
endif()
