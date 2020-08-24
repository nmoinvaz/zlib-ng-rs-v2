Contents
--------

| Name             | Description                                                    |
|:-----------------|:---------------------------------------------------------------|
| arch/            | Architecture-specific code                                     |
| doc/             | Documentation for formats and algorithms                       |
| test/example.rs  | Zlib usages examples for build testing                         |
| test/minigzip.rs | Minimal gzip-like functionality for build testing              |
| test/infcover.rs | Inflate code coverage for build testing                        |
| win32/           | Shared library version resources for Windows                   |
| CMakeLists.txt   | Cmake build script                                             |
| configure        | Bash configure/build script                                    |
| adler32.rs       | Compute the Adler-32 checksum of a data stream                 |
| chunkset.*       | Inline functions to copy small data chunks                     |
| compress.rs      | Compress a memory buffer                                       |
| deflate.*        | Compress data using the deflate algorithm                      |
| deflate_fast.rs  | Compress data using the deflate algorithm with fast strategy   |
| deflate_medium.rs | Compress data using the deflate algorithm with medium stragety |
| deflate_slow.rs  | Compress data using the deflate algorithm with slow strategy   |
| functable.*      | Struct containing function pointers to optimized functions     |
| gzclose.rs       | Close gzip files                                               |
| gzguts.rs        | Internal definitions for gzip operations                       |
| gzlib.rs         | Functions common to reading and writing gzip files             |
| gzread.rs        | Read gzip files                                                |
| gzwrite.rs       | Write gzip files                                               |
| infback.*        | Inflate using a callback interface                             |
| inflate.*        | Decompress data                                                |
| inffast.*        | Decompress data with speed optimizations                       |
| inffixed_tbl.rs  | Table for decoding fixed codes                                 |
| inftrees.rs      | Generate Huffman trees for efficient decoding                  |
| trees.*          | Output deflated data using Huffman coding                      |
| uncompr.rs       | Decompress a memory buffer                                     |
| zconf.h.cmakein  | zconf.h template for cmake                                     |
| zendian.h        | BYTE_ORDER for endian tests                                    |
| zlib.3           | Man page for zlib                                              |
| zlib.map         | Linux symbol information                                       |
| zlib.pc.in       | Pkg-config template                                            |