cmake_minimum_required(VERSION 4.4)
cmake_policy(SET CMP0077 OLD) # option() replaces an earlier set()
set(CMAKE_ALLOW_LOOSE_LOOP_CONSTRUCTS ON)
set(CMAKE_LEGACY_CYGWIN_WIN32 0) # Remove when CMake >= 2.8.4 is required

# CMake accepts only the value that its own version expects. This one is for 4.4 and 4.5.
if(NOT DEFINED CMAKE_EXPERIMENTAL_RUST)
    set(CMAKE_EXPERIMENTAL_RUST "b6fdddce-bf66-41a5-bc5f-077f6fa4d2a1")
endif()

project(zlib C Rust)

include(cmake/rust.cmake)

set(VERSION "1.2.11")

set(INSTALL_BIN_DIR "${CMAKE_INSTALL_PREFIX}/bin" CACHE PATH "Installation directory for executables")
set(INSTALL_LIB_DIR "${CMAKE_INSTALL_PREFIX}/lib" CACHE PATH "Installation directory for libraries")
set(INSTALL_INC_DIR "${CMAKE_INSTALL_PREFIX}/include" CACHE PATH "Installation directory for headers")
set(INSTALL_MAN_DIR "${CMAKE_INSTALL_PREFIX}/share/man" CACHE PATH "Installation directory for manual pages")
set(INSTALL_PKGCONFIG_DIR "${CMAKE_INSTALL_PREFIX}/share/pkgconfig" CACHE PATH "Installation directory for pkgconfig (.pc) files")

include(CheckTypeSize)
include(CheckFunctionExists)
enable_testing()

#
# Options parsing
#

option (ZLIB_COMPAT "Compile with zlib compatible API" OFF)
if (ZLIB_COMPAT)
    message(STATUS "ZLIB_COMPAT")
    add_feature(zlib_compat)
    set (WITH_GZFILEOP ON)
endif (ZLIB_COMPAT)

option (WITH_GZFILEOP "Compile with support for gzFile related functions" OFF)
if (WITH_GZFILEOP)
    message(STATUS "WITH_GZFILEOP")
    add_feature(with_gzfileop)
endif (WITH_GZFILEOP)

#
# Check to see if we have large file support
#
set(CMAKE_REQUIRED_DEFINITIONS -D_LARGEFILE64_SOURCE=1)
check_type_size(off64_t OFF64_T)
if(HAVE_OFF64_T)
   add_feature(_largefile64_source)
else()
   check_type_size(_off64_t _OFF64_T)
   if (HAVE__OFF64_T)
      add_feature(_largefile64_source)
   endif()
endif()
set(CMAKE_REQUIRED_DEFINITIONS) # clear variable

#
# Check for fseeko
#
check_function_exists(fseeko HAVE_FSEEKO)
if(NOT HAVE_FSEEKO)
    add_feature(no_fseeko)
endif()

if(NOT CMAKE_C_COMPILER_ID STREQUAL "MSVC")
    add_feature(have_builtin_ctzl)
endif()

add_debug_feature(zlib_debug)

set(ZLIB_PC ${CMAKE_CURRENT_BINARY_DIR}/zlib.pc)
configure_file( ${CMAKE_CURRENT_SOURCE_DIR}/zlib.pc.cmakein
		${ZLIB_PC} @ONLY)


#============================================================================
# zlib
#============================================================================

set(ZLIB_PUBLIC_HDRS
    zconf.rs
    zlib.rs
)
set(ZLIB_PRIVATE_HDRS
    gzguts.rs
    inffixed.rs
)
set(ZLIB_SRCS
    adler32.rs
    compress.rs
    crc32.rs
    deflate.rs
    deflate_fast.rs
    deflate_medium.rs
    deflate_slow.rs
    inflate.rs
    infback.rs
    inftrees.rs
    inffast.rs
    match.rs
    trees.rs
    uncompr.rs
    zutil.rs
)
if (WITH_GZFILEOP)
    set(ZLIB_GZFILE_SRCS
        gzclose.rs
        gzlib.rs
        gzread.rs
        gzwrite.rs
    )
else()
    set(ZLIB_GZFILE_SRCS
    )
endif (WITH_GZFILEOP)

# parse the full version number from zlib.rs and include in ZLIB_FULL_VERSION
file(READ ${CMAKE_CURRENT_SOURCE_DIR}/zlib.rs _zlib_h_contents)
string(REGEX REPLACE ".*const ZLIB_VERSION: &CStr = c\"([-0-9A-Za-z.]+)\".*"
    "\\1" ZLIB_FULL_VERSION ${_zlib_h_contents})

add_crate_root(${ZLIB_SRCS} ${ZLIB_GZFILE_SRCS} ${ZLIB_PUBLIC_HDRS} ${ZLIB_PRIVATE_HDRS})

add_library(zlib SHARED ${ZLIB_ROOT} ${ZLIB_SRCS} ${ZLIB_GZFILE_SRCS} ${ZLIB_PUBLIC_HDRS} ${ZLIB_PRIVATE_HDRS})
add_library(zlibstatic STATIC ${ZLIB_ROOT} ${ZLIB_SRCS} ${ZLIB_GZFILE_SRCS} ${ZLIB_PUBLIC_HDRS} ${ZLIB_PRIVATE_HDRS})

# The programs and tests use this.
add_crate(zlibstatic zlib)

set_target_properties(zlib PROPERTIES SOVERSION 1)

if(UNIX AND NOT APPLE AND NOT CYGWIN)
    set(MAP ${CMAKE_CURRENT_SOURCE_DIR}/zlib.map)
    set(CC ${CMAKE_C_COMPILER})
    configure_file(${CMAKE_CURRENT_SOURCE_DIR}/tools/ldshared.in ${CMAKE_CURRENT_BINARY_DIR}/ldshared-gcc @ONLY)
    target_link_options(zlib PRIVATE "SHELL:-C linker=${CMAKE_CURRENT_BINARY_DIR}/ldshared-gcc")
endif()

if(NOT CYGWIN)
    # This property causes shared libraries on Linux to have the full version
    # encoded into their final filename.  We disable this on Cygwin because
    # it causes cygz-${ZLIB_FULL_VERSION}.dll to be created when cygz.dll
    # seems to be the default.
    #
    # This has no effect with MSVC, on that platform the version info for
    # the DLL comes from the resource file win32/zlib1.rc
    set_target_properties(zlib PROPERTIES VERSION ${ZLIB_FULL_VERSION})
endif()

if(UNIX)
    # On unix-like platforms the library is almost always called libz
   set_target_properties(zlib zlibstatic PROPERTIES OUTPUT_NAME z)
elseif(MSYS)
   # Suppress version number from shared library name
   set(CMAKE_SHARED_LIBRARY_NAME_WITH_VERSION 0)
elseif(BUILD_SHARED_LIBS AND WIN32)
    # Creates zlib1.dll when building shared library version
    set_target_properties(zlib PROPERTIES SUFFIX "1.dll")
endif()

if(NOT SKIP_INSTALL_LIBRARIES AND NOT SKIP_INSTALL_ALL )
    install(TARGETS zlib zlibstatic
        RUNTIME DESTINATION "${INSTALL_BIN_DIR}"
        ARCHIVE DESTINATION "${INSTALL_LIB_DIR}"
        LIBRARY DESTINATION "${INSTALL_LIB_DIR}" )
endif()
if(NOT SKIP_INSTALL_FILES AND NOT SKIP_INSTALL_ALL )
    install(FILES zlib.3 DESTINATION "${INSTALL_MAN_DIR}/man3")
endif()
if(NOT SKIP_INSTALL_FILES AND NOT SKIP_INSTALL_ALL )
    install(FILES ${ZLIB_PC} DESTINATION "${INSTALL_PKGCONFIG_DIR}")
endif()

#============================================================================
# Example binaries
#============================================================================

add_executable(example test/example.rs)
target_link_libraries(example zlibcrate)
add_test(example example)

add_executable(minigzip test/minigzip.rs)
target_link_libraries(minigzip zlibcrate)

