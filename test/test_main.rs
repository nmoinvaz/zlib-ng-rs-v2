/* test_test.rs - Main entry point for test framework */

#![allow(non_upper_case_globals, non_camel_case_types, unused_unsafe)]

#[cfg(not(feature = "test_stock_zlib"))]
mod hash_test_strings_p;
#[cfg(not(feature = "test_stock_zlib"))] /* adler32_neon(), etc */
mod test_adler32;
#[cfg(not(feature = "test_stock_zlib"))] /* adler32_copy implementations */
mod test_adler32_copy;
mod test_chunked;
#[cfg(not(feature = "test_stock_zlib"))] /* compare256_neon(), etc */
mod test_compare256;
#[cfg(not(feature = "test_stock_zlib"))] /* compare256_rle(), etc */
mod test_compare256_rle;
mod test_compress;
mod test_compress_bound;
#[cfg(all(feature = "zlib_dual_link", not(feature = "zlib_compat")))]
mod test_compress_dual;
#[cfg(all(not(feature = "test_stock_zlib"), not(feature = "disable_runtime_cpu_detection")))]
mod test_cpu_features;
#[cfg(not(feature = "test_stock_zlib"))] /* crc32_armv8(), etc */
mod test_crc32;
mod test_crc32_combine;
#[cfg(not(feature = "test_stock_zlib"))] /* crc32_copy implementations */
mod test_crc32_copy;
#[path = "test_cve-2003-0107.rs"]
mod test_cve_2003_0107;
mod test_data_p;
mod test_deflate;
mod test_deflate_api_errors;
mod test_deflate_bound;
#[cfg(not(target_os = "emscripten"))] /* no threads */
mod test_deflate_concurrency;
mod test_deflate_copy;
#[cfg(not(target_os = "emscripten"))] /* cannot read files of the source tree */
mod test_deflate_cve;
#[cfg(not(feature = "test_stock_zlib"))] /* deterministic output after deflateReset */
mod test_deflate_deterministic;
mod test_deflate_dict;
mod test_deflate_gh_361;
mod test_deflate_gh_364;
mod test_deflate_hash_head_0;
mod test_deflate_header;
mod test_deflate_params;
mod test_deflate_pending;
mod test_deflate_prime;
mod test_deflate_quick_bi_valid;
mod test_deflate_quick_block_open;
mod test_deflate_quick_gh_382;
mod test_deflate_stored;
mod test_deflate_tune;
mod test_deflate_window;
mod test_dict;
mod test_dict_params;
mod test_gzfile_api_errors;
mod test_gzio;
mod test_gzseek;
mod test_inflate_adler32;
mod test_inflate_api_errors;
mod test_inflate_back;
mod test_inflate_copy;
mod test_inflate_cve;
mod test_inflate_enough;
mod test_inflate_far_distance;
mod test_inflate_gh_1600;
#[cfg(not(feature = "test_stock_zlib"))] /* MAX_LEN_ROOT_BITS, etc */
mod test_inflate_long_codes;
mod test_inflate_invalid_code;
mod test_inflate_mark;
mod test_inflate_overlap;
mod test_inflate_window_padding;
#[cfg(not(feature = "test_stock_zlib"))] /* expects a certain compressed block layout */
mod test_inflate_sync;
mod test_raw;
mod test_shared;
mod test_shared_ng;
#[cfg(not(feature = "test_stock_zlib"))] /* slide_hash_neon(), etc */
mod test_slide_hash;
mod test_small_window;
#[cfg(not(feature = "test_stock_zlib"))] /* expects a fixed version string */
mod test_version;
