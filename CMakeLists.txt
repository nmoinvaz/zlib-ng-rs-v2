cmake_minimum_required(VERSION 4.4)
set(CMAKE_ALLOW_LOOSE_LOOP_CONSTRUCTS ON)

# CMake accepts only the value that its own version expects. This one is for 4.4 and 4.5.
if(NOT DEFINED CMAKE_EXPERIMENTAL_RUST)
    set(CMAKE_EXPERIMENTAL_RUST "b6fdddce-bf66-41a5-bc5f-077f6fa4d2a1")
endif()

project(zlib C Rust)

include(cmake/rust.cmake)

if(NOT DEFINED BUILD_SHARED_LIBS)
    option(BUILD_SHARED_LIBS "Build a shared library form of zlib" ON)
endif()

include(CheckTypeSize)
include(CheckFunctionExists)
include(CheckCSourceCompiles)
enable_testing()

#
# Check to see if we have large file support
#
set(CMAKE_REQUIRED_DEFINITIONS -D_LARGEFILE64_SOURCE)

check_type_size(off64_t OFF64_T)

if(HAVE_OFF64_T)
   add_feature(_largefile64_source)
endif()
set(CMAKE_REQUIRED_DEFINITIONS) # clear variable

#
# Check for fseeko
#
check_function_exists(fseeko HAVE_FSEEKO)
if(NOT HAVE_FSEEKO)
    add_feature(no_fseeko)
endif()

#
# Check for mmap support
#
set(mmap_test_code "
#include <sys/types.h>
#include <sys/mman.h>
#include <sys/stat.h>
caddr_t hello() {
  return mmap((caddr_t)0, (off_t)0, PROT_READ, MAP_SHARED, 0, (off_t)0);
}
int main() { return 0; }
")
check_c_source_compiles("${mmap_test_code}" USE_MMAP)
if(USE_MMAP)
    add_feature(use_mmap)
endif()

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
    gzclose.rs
    gzio.rs
    gzlib.rs
    gzread.rs
    gzwrite.rs
    inflate.rs
    infback.rs
    inftrees.rs
    inffast.rs
    trees.rs
    uncompr.rs
    zutil.rs
)

add_crate_root(${ZLIB_SRCS} ${ZLIB_PUBLIC_HDRS} ${ZLIB_PRIVATE_HDRS})

add_library(zlib ${ZLIB_ROOT} ${ZLIB_SRCS} ${ZLIB_PUBLIC_HDRS} ${ZLIB_PRIVATE_HDRS})

# The programs and tests use this.
add_crate(zlib)
set_target_properties(zlib PROPERTIES VERSION 1.2.3.4)
set_target_properties(zlib PROPERTIES SOVERSION 1)
if(UNIX)
   # On unix like platforms the library is almost always called libz
   set_target_properties(zlib PROPERTIES OUTPUT_NAME z)
endif()

if(NOT SKIP_INSTALL_LIBRARIES AND NOT SKIP_INSTALL_ALL )
    install(TARGETS zlib
        RUNTIME DESTINATION bin
        ARCHIVE DESTINATION lib
        LIBRARY DESTINATION lib )
endif()
if(NOT SKIP_INSTALL_FILES AND NOT SKIP_INSTALL_ALL )
    install(FILES zlib.3 DESTINATION share/man/man3)
endif()

#============================================================================
# Example binaries
#============================================================================

add_executable(example example.rs)
target_link_libraries(example zlibcrate)
add_test(example example)

add_executable(minigzip minigzip.rs)
target_link_libraries(minigzip zlibcrate)

