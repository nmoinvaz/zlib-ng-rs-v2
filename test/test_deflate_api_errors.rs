/* test_deflate_api_errors.rs - Verify that the deflate-family API functions reject invalid parameters */

use crate::test_data_p::*;
use std::ffi::{c_int, c_void};
use std::mem::zeroed;
use std::ptr::{null, null_mut, write_bytes};
use std::slice::from_raw_parts;
use z::zbuild::z_uintmax_t;
use z::zconf::{MAX_MEM_LEVEL, MAX_WBITS, MIN_WBITS};
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

/* A zeroed stream stands in for an uninitialized (or already ended) stream. */
unsafe fn zeroed_stream() -> z_stream {
    let strm: z_stream = zeroed();
    strm
}

/* Initialize a zlib-wrapped stream with the given window size. The stream is zeroed first, as callers must. */
unsafe fn init_deflate(strm: *mut z_stream, window_bits: i32) -> i32 {
    *strm = zeroed();
    deflateInit2(strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, window_bits, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY)
}

/* Initialize a gzip-wrapped stream (windowBits > MAX_WBITS selects the gzip wrapper). */
unsafe fn init_gzip(strm: *mut z_stream) -> i32 {
    *strm = zeroed();
    deflateInit2(strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, MAX_WBITS + 16, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY)
}

/* Feed a little input so the stream leaves INIT_STATE and becomes BUSY. */
unsafe fn start_compression(strm: *mut z_stream) -> i32 {
    let mut output: [u8; 256] = [0; 256];
    (*strm).next_in = c"hello, world".as_ptr() as *const u8;
    (*strm).avail_in = 12;
    (*strm).next_out = output.as_mut_ptr();
    (*strm).avail_out = size_of_val(&output) as u32;
    deflate(strm, Z_NO_FLUSH)
}

/* ========================================================================== */
/* zng_compress                                                               */
/* ========================================================================== */

/* compress() with a NULL destLen pointer:
 * - in native mode the call is rejected with Z_STREAM_ERROR;
 * - in compat mode a NULL destLen is treated as a zero-byte buffer, so the
 *   call runs out of output space and returns Z_BUF_ERROR;
 * - the caller's output length is left untouched either way. */
#[test]
fn compress_null_dest_len() {
    unsafe {
        let mut output: [u8; 64] = [0; 64];
        let output_length: z_uintmax_t = size_of_val(&output) as z_uintmax_t;
        /* The compat wrapper treats a NULL destLen as a zero-byte buffer. */
        #[cfg(feature = "zlib_compat")]
        assert_eq!(compress(output.as_mut_ptr(), null_mut(), c"hello".as_ptr() as *const u8, 5), Z_BUF_ERROR);
        #[cfg(not(feature = "zlib_compat"))]
        assert_eq!(compress(output.as_mut_ptr(), null_mut(), c"hello".as_ptr() as *const u8, 5), Z_STREAM_ERROR);
        assert_eq!(output_length as usize, size_of_val(&output));
    }
}

/* zng_compress with a NULL source and a non-zero sourceLen:
 * - rejected with Z_STREAM_ERROR;
 * - the error path does not touch destLen. */
#[test]
fn compress_null_source_with_length() {
    unsafe {
        let mut output: [u8; 64] = [0; 64];
        let mut output_length: z_uintmax_t = size_of_val(&output) as z_uintmax_t;
        assert_eq!(compress(output.as_mut_ptr(), &mut output_length, null(), 5), Z_STREAM_ERROR);
        assert_eq!(output_length as usize, size_of_val(&output));
    }
}

/* zng_compress with a NULL output buffer and a non-zero destLen:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn compress_null_output_with_length() {
    unsafe {
        let mut output_length: z_uintmax_t = 64;
        assert_eq!(compress(null_mut(), &mut output_length, c"hello".as_ptr() as *const u8, 5), Z_STREAM_ERROR);
    }
}

/* zng_compress with a zero-length source:
 * - a NULL source is legal when sourceLen is 0, the one case the
 *   validation allows;
 * - the empty stream compresses successfully (Z_OK). */
#[test]
fn compress_empty_source() {
    unsafe {
        let mut output: [u8; 64] = [0; 64];
        let mut output_length: z_uintmax_t = size_of_val(&output) as z_uintmax_t;
        assert_eq!(compress(output.as_mut_ptr(), &mut output_length, null(), 0), Z_OK);
    }
}

/* ========================================================================== */
/* zng_compress2                                                              */
/* ========================================================================== */

/* compress2() with a NULL destLen pointer:
 * - in native mode the call is rejected with Z_STREAM_ERROR;
 * - in compat mode a NULL destLen is treated as a zero-byte buffer, so the
 *   call runs out of output space and returns Z_BUF_ERROR. */
#[test]
fn compress2_null_dest_len() {
    unsafe {
        let mut output: [u8; 64] = [0; 64];
        /* The compat wrapper treats a NULL destLen as a zero-byte buffer. */
        #[cfg(feature = "zlib_compat")]
        assert_eq!(compress2(output.as_mut_ptr(), null_mut(), c"hello".as_ptr() as *const u8, 5, Z_DEFAULT_COMPRESSION), Z_BUF_ERROR);
        #[cfg(not(feature = "zlib_compat"))]
        assert_eq!(compress2(output.as_mut_ptr(), null_mut(), c"hello".as_ptr() as *const u8, 5, Z_DEFAULT_COMPRESSION), Z_STREAM_ERROR);
    }
}

/* zng_compress2 with a NULL source and a non-zero sourceLen:
 * - rejected with Z_STREAM_ERROR;
 * - the error path does not touch destLen. */
#[test]
fn compress2_null_source_with_length() {
    unsafe {
        let mut output: [u8; 64] = [0; 64];
        let mut output_length: z_uintmax_t = size_of_val(&output) as z_uintmax_t;
        assert_eq!(compress2(output.as_mut_ptr(), &mut output_length, null(), 5, Z_DEFAULT_COMPRESSION), Z_STREAM_ERROR);
        assert_eq!(output_length as usize, size_of_val(&output));
    }
}

/* zng_compress2 with a NULL output buffer and a non-zero destLen:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn compress2_null_output_with_length() {
    unsafe {
        let mut output_length: z_uintmax_t = 64;
        assert_eq!(compress2(null_mut(), &mut output_length, c"hello".as_ptr() as *const u8, 5, Z_DEFAULT_COMPRESSION), Z_STREAM_ERROR);
    }
}

/* zng_compress2 with out-of-range compression levels:
 * - level -2, below the valid range, is rejected with Z_STREAM_ERROR;
 * - level 10, above the valid range, is rejected with Z_STREAM_ERROR. */
#[test]
fn compress2_invalid_level() {
    unsafe {
        let mut output: [u8; 64] = [0; 64];
        let mut output_length: z_uintmax_t = size_of_val(&output) as z_uintmax_t;
        assert_eq!(compress2(output.as_mut_ptr(), &mut output_length, c"hello".as_ptr() as *const u8, 5, -2), Z_STREAM_ERROR);
        assert_eq!(compress2(output.as_mut_ptr(), &mut output_length, c"hello".as_ptr() as *const u8, 5, 10), Z_STREAM_ERROR);
    }
}

/* zng_compress2 whose output buffer cannot hold the compressed data:
 * - 64 bytes of input do not fit in a 4-byte buffer -> Z_BUF_ERROR. */
#[test]
fn compress2_small_output() {
    unsafe {
        let mut input: [u8; 64] = [0; 64];
        let mut output: [u8; 4] = [0; 4];
        let mut output_length: z_uintmax_t = size_of_val(&output) as z_uintmax_t;
        input.fill(b'a');
        assert_eq!(compress2(output.as_mut_ptr(), &mut output_length, input.as_ptr(), size_of_val(&input) as _, Z_DEFAULT_COMPRESSION), Z_BUF_ERROR);
    }
}

/* zng_compress2 with an empty source: even an empty stream must emit its
 * wrapper header, block, and checksum, so the buffer must hold that framing:
 * - a 4-byte buffer is too small -> Z_BUF_ERROR;
 * - a compressBound(0)-sized buffer is always sufficient -> Z_OK. */
#[test]
fn compress2_empty_source_small_output() {
    unsafe {
        let mut output: [u8; 64] = [0; 64];
        let mut output_length: z_uintmax_t = 4; /* too small for the empty stream's framing */
        assert_eq!(compress2(output.as_mut_ptr(), &mut output_length, c"".as_ptr() as *const u8, 0, Z_DEFAULT_COMPRESSION), Z_BUF_ERROR);
        output_length = compressBound(0) as z_uintmax_t;
        assert_eq!(compress2(output.as_mut_ptr(), &mut output_length, c"".as_ptr() as *const u8, 0, Z_DEFAULT_COMPRESSION), Z_OK);
    }
}

/* ========================================================================== */
/* zng_compressBound                                                          */
/* ========================================================================== */

/* zng_compressBound sanity check across source sizes (0 to 65536):
 * - the bound is always at least as large as the source. */
#[test]
fn compress_bound_sanity() {
    unsafe {
        let source_sizes: [z_uintmax_t; 6] = [0, 1, 8, 64, 1024, 65536];
        for index in 0..source_sizes.len() {
            assert!(compressBound(source_sizes[index] as _) as z_uintmax_t >= source_sizes[index]);
        }
    }
}

/* ========================================================================== */
/* zng_deflate                                                                */
/* ========================================================================== */

/* zng_deflate on a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_null_stream() {
    unsafe {
        assert_eq!(deflate(null_mut(), Z_NO_FLUSH), Z_STREAM_ERROR);
    }
}

/* zng_deflate on a zeroed (uninitialized) stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_uninitialized_stream() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(deflate(&mut strm, Z_NO_FLUSH), Z_STREAM_ERROR);
    }
}

/* zng_deflate with out-of-range flush values on an initialized stream:
 * - flush -1, below Z_NO_FLUSH, is rejected with Z_STREAM_ERROR;
 * - flush Z_BLOCK + 1, above the maximum, is rejected with Z_STREAM_ERROR;
 * - a writable output buffer with space is provided, so the rejection can
 *   only come from the flush-range validation itself (a NULL next_out would
 *   be rejected independently);
 * - the stream remains usable and ends cleanly. */
#[test]
fn deflate_flush_out_of_range() {
    unsafe {
        let mut strm: z_stream = zeroed();
        let mut output: [u8; 64] = [0; 64];
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(deflate(&mut strm, -1), Z_STREAM_ERROR);
        assert_eq!(deflate(&mut strm, Z_BLOCK + 1), Z_STREAM_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* zng_deflate with space but no output buffer (next_out NULL, avail_out > 0):
 * - rejected with Z_STREAM_ERROR;
 * - the stream remains usable and ends cleanly. */
#[test]
fn deflate_missing_output_buffer() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        strm.next_out = null_mut();
        strm.avail_out = 64;
        assert_eq!(deflate(&mut strm, Z_NO_FLUSH), Z_STREAM_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* zng_deflate with pending input but no input buffer (next_in NULL, avail_in > 0):
 * - rejected with Z_STREAM_ERROR;
 * - the stream remains usable and ends cleanly. */
#[test]
fn deflate_input_without_buffer() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        strm.next_in = null();
        strm.avail_in = 12;
        strm.next_out = c"".as_ptr() as *mut u8;
        strm.avail_out = 64;
        assert_eq!(deflate(&mut strm, Z_NO_FLUSH), Z_STREAM_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* zng_deflate with zero output space on an initialized stream:
 * - reported as Z_BUF_ERROR (a buffer problem, not a state error);
 * - the stream remains usable and ends cleanly. */
#[test]
fn deflate_zero_output_space() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        strm.next_out = c"".as_ptr() as *mut u8;
        strm.avail_out = 0;
        assert_eq!(deflate(&mut strm, Z_NO_FLUSH), Z_BUF_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_deflateBound                                                           */
/* ========================================================================== */

/* zng_deflateBound on broken streams must fall back to the conservative
 * bound instead of crashing:
 * - a NULL stream yields a bound of at least sourceLen;
 * - a zeroed (uninitialized) stream does the same. */
#[test]
fn deflate_bound_null_stream() {
    unsafe {
        assert!(deflateBound(null_mut(), 1024) >= 1024);
        let mut strm: z_stream = zeroed_stream();
        assert!(deflateBound(&mut strm, 1024) >= 1024);
    }
}

/* ========================================================================== */
/* zng_deflateCopy                                                            */
/* ========================================================================== */

/* zng_deflateCopy with a NULL destination:
 * - rejected with Z_STREAM_ERROR;
 * - the source stream is unaffected and ends cleanly. */
#[test]
fn deflate_copy_null_dest() {
    unsafe {
        let mut source: z_stream = zeroed();
        assert_eq!(init_deflate(&mut source, MAX_WBITS), Z_OK);
        assert_eq!(deflateCopy(null_mut(), &mut source), Z_STREAM_ERROR);
        assert_eq!(deflateEnd(&mut source), Z_OK);
    }
}

/* zng_deflateCopy with a NULL source:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_copy_null_source() {
    unsafe {
        let mut dest: z_stream = zeroed();
        assert_eq!(deflateCopy(&mut dest, null_mut()), Z_STREAM_ERROR);
    }
}

/* zng_deflateCopy from a zeroed (uninitialized) source:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_copy_uninitialized_source() {
    unsafe {
        let mut dest: z_stream = zeroed();
        let mut source: z_stream = zeroed_stream();
        assert_eq!(deflateCopy(&mut dest, &mut source), Z_STREAM_ERROR);
    }
}

/* ========================================================================== */
/* zng_deflateEnd                                                             */
/* ========================================================================== */

/* zng_deflateEnd on a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_end_null_stream() {
    unsafe {
        assert_eq!(deflateEnd(null_mut()), Z_STREAM_ERROR);
    }
}

/* zng_deflateEnd on a zeroed (uninitialized) stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_end_uninitialized_stream() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(deflateEnd(&mut strm), Z_STREAM_ERROR);
    }
}

/* zng_deflateEnd called twice on the same stream:
 * - the first end succeeds;
 * - the second fails with Z_STREAM_ERROR, as the state is already gone. */
#[test]
fn deflate_end_twice() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
        assert_eq!(deflateEnd(&mut strm), Z_STREAM_ERROR);
    }
}

/* zng_deflateEnd on a stream that is still mid-compression:
 * - rejected with Z_DATA_ERROR, as in upstream zlib. */
#[test]
fn deflate_end_mid_stream() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        assert_eq!(start_compression(&mut strm), Z_OK);
        assert_eq!(deflateEnd(&mut strm), Z_DATA_ERROR);
    }
}

/* ========================================================================== */
/* zng_deflateGetDictionary                                                   */
/* ========================================================================== */

/* zng_deflateGetDictionary on a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_get_dictionary_null_stream() {
    unsafe {
        let mut dict_length: u32 = 0;
        assert_eq!(deflateGetDictionary(null_mut(), null_mut(), &mut dict_length), Z_STREAM_ERROR);
    }
}

/* zng_deflateGetDictionary on a zeroed (uninitialized) stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_get_dictionary_uninitialized_stream() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut dict_length: u32 = 0;
        assert_eq!(deflateGetDictionary(&mut strm, null_mut(), &mut dict_length), Z_STREAM_ERROR);
    }
}

/* zng_deflateGetDictionary with NULL out-params on an initialized stream:
 * - both out-params NULL is legal -> Z_OK;
 * - a NULL dictionary with a live length is legal -> Z_OK, reporting the
 *   (empty) dictionary as 0 bytes. */
#[test]
fn deflate_get_dictionary_null_out_params() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        assert_eq!(deflateGetDictionary(&mut strm, null_mut(), null_mut()), Z_OK);
        let mut dict_length: u32 = 123;
        assert_eq!(deflateGetDictionary(&mut strm, null_mut(), &mut dict_length), Z_OK);
        assert_eq!(dict_length, 0);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_deflateGetParams (native API only)                                     */
/* ========================================================================== */

/* zng_deflateGetParams on a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[cfg(not(feature = "zlib_compat"))]
#[test]
fn deflate_get_params_null_stream() {
    unsafe {
        let mut value: i32 = 0;
        let mut params: [zng_deflate_param_value; 1] = zeroed();
        params[0].param = Z_DEFLATE_LEVEL;
        params[0].buf = &raw mut value as *mut c_void;
        params[0].size = size_of_val(&value);
        assert_eq!(zng_deflateGetParams(null_mut(), params.as_mut_ptr(), 1), Z_STREAM_ERROR);
    }
}

/* zng_deflateGetParams on a zeroed (uninitialized) stream:
 * - rejected with Z_STREAM_ERROR. */
#[cfg(not(feature = "zlib_compat"))]
#[test]
fn deflate_get_params_uninitialized_stream() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut value: i32 = 0;
        let mut params: [zng_deflate_param_value; 1] = zeroed();
        params[0].param = Z_DEFLATE_LEVEL;
        params[0].buf = &raw mut value as *mut c_void;
        params[0].size = size_of_val(&value);
        assert_eq!(zng_deflateGetParams(&mut strm, params.as_mut_ptr(), 1), Z_STREAM_ERROR);
    }
}

/* zng_deflateGetParams with a NULL params array but count > 0:
 * - rejected with Z_BUF_ERROR (the documented buffer-problem code) instead
 *   of dereferencing the NULL array;
 * - a NULL array is accepted when the count is zero (Z_OK);
 * - the stream remains usable and ends cleanly. */
#[cfg(not(feature = "zlib_compat"))]
#[test]
fn deflate_get_params_null_params() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        assert_eq!(zng_deflateGetParams(&mut strm, null_mut(), 1), Z_BUF_ERROR);
        /* A NULL array is fine when there are no parameters to process. */
        assert_eq!(zng_deflateGetParams(&mut strm, null_mut(), 0), Z_OK);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* zng_deflateGetParams with a value buffer too small for the parameter:
 * - the call reports Z_BUF_ERROR;
 * - the per-parameter status carries Z_BUF_ERROR as well. */
#[cfg(not(feature = "zlib_compat"))]
#[test]
fn deflate_get_params_buffer_too_small() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        let mut value: i32 = 0;
        let mut params: [zng_deflate_param_value; 1] = zeroed();
        params[0].param = Z_DEFLATE_LEVEL;
        params[0].buf = &raw mut value as *mut c_void;
        params[0].size = 1; /* too small for an int */
        assert_eq!(zng_deflateGetParams(&mut strm, params.as_mut_ptr(), 1), Z_BUF_ERROR);
        assert_eq!(params[0].status, Z_BUF_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* zng_deflateGetParams with an unknown parameter id:
 * - rejected with Z_VERSION_ERROR, the code the API uses for unsupported
 *   parameters. */
#[cfg(not(feature = "zlib_compat"))]
#[test]
fn deflate_get_params_unknown_param() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        let mut value: i32 = 0;
        let mut params: [zng_deflate_param_value; 1] = zeroed();
        params[0].param = Z_DEFLATE_REPRODUCIBLE + 1;
        params[0].buf = &raw mut value as *mut c_void;
        params[0].size = size_of_val(&value);
        assert_eq!(zng_deflateGetParams(&mut strm, params.as_mut_ptr(), 1), Z_VERSION_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_deflateInit / zng_deflateInit_                                         */
/* ========================================================================== */

/* zng_deflateInit on a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_init_null_stream() {
    unsafe {
        assert_eq!(deflateInit(null_mut(), Z_DEFAULT_COMPRESSION), Z_STREAM_ERROR);
    }
}

/* zng_deflateInit with out-of-range compression levels:
 * - level -2 is rejected with Z_STREAM_ERROR;
 * - level 10 is rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_init_level_out_of_range() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(deflateInit(&mut strm, -2), Z_STREAM_ERROR);
        assert_eq!(deflateInit(&mut strm, 10), Z_STREAM_ERROR);
    }
}

/* zng_deflateInit_ (compat-only versioned entry point) with bad version
 * arguments:
 * - a NULL version string is rejected with Z_VERSION_ERROR;
 * - a wrong stream size is rejected with Z_VERSION_ERROR, before any
 *   allocation happens. */
#[cfg(feature = "zlib_compat")]
#[test]
fn deflate_init_versioned_bad_args() {
    unsafe {
        let mut strm: z_stream = zeroed();
        /* NULL version and wrong stream size are both rejected before any allocation. */
        assert_eq!(deflateInit_(&mut strm, Z_DEFAULT_COMPRESSION, null(), size_of_val(&strm) as i32), Z_VERSION_ERROR);
        assert_eq!(deflateInit_(&mut strm, Z_DEFAULT_COMPRESSION, ZLIB_VERSION.as_ptr(), 12), Z_VERSION_ERROR);
    }
}

/* ========================================================================== */
/* zng_deflateInit2 / zng_deflateInit2_                                       */
/* ========================================================================== */

/* zng_deflateInit2 on a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_init2_null_stream() {
    unsafe {
        assert_eq!(deflateInit2(null_mut(), Z_DEFAULT_COMPRESSION, Z_DEFLATED, MAX_WBITS, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
    }
}

/* zng_deflateInit2 with out-of-range compression levels:
 * - level -2 is rejected with Z_STREAM_ERROR;
 * - level 10 is rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_init2_level_out_of_range() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(deflateInit2(&mut strm, -2, Z_DEFLATED, MAX_WBITS, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
        assert_eq!(deflateInit2(&mut strm, 10, Z_DEFLATED, MAX_WBITS, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
    }
}

/* zng_deflateInit2 with an unsupported compression method:
 * - Z_DEFLATED + 1 is rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_init2_bad_method() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(deflateInit2(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED + 1, MAX_WBITS, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
    }
}

/* zng_deflateInit2 with out-of-range windowBits:
 * - a raw window larger than MAX_WBITS (-MAX_WBITS - 1) is rejected;
 * - a zlib-wrapped window below MIN_WBITS (MIN_WBITS - 1) is rejected;
 * - an 8-bit window is only allowed with the zlib wrapper, so its raw
 *   form (-MIN_WBITS) is rejected;
 * - a gzip window below MIN_WBITS + 16 (MAX_WBITS + 1) is rejected;
 * - a gzip window above MAX_WBITS + 16 (MAX_WBITS + 16 + 1) is rejected. */
#[test]
fn deflate_init2_window_bits_out_of_range() {
    unsafe {
        let mut strm: z_stream = zeroed();
        /* Raw windows below MIN_WBITS, the 16-bit gzip window, and out-of-range gzip sizes. */
        assert_eq!(deflateInit2(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, -MAX_WBITS - 1, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
        assert_eq!(deflateInit2(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, MIN_WBITS - 1, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
        /* windowBits == 8 is only allowed with the zlib wrapper. */
        assert_eq!(deflateInit2(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, -MIN_WBITS, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
        assert_eq!(deflateInit2(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, MAX_WBITS + 1, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
        assert_eq!(deflateInit2(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, MAX_WBITS + 16 + 1, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
    }
}

/* zng_deflateInit2 with out-of-range memory levels:
 * - memLevel 0 is rejected with Z_STREAM_ERROR;
 * - memLevel MAX_MEM_LEVEL + 1 is rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_init2_mem_level_out_of_range() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(deflateInit2(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, MAX_WBITS, 0, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
        assert_eq!(deflateInit2(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, MAX_WBITS, MAX_MEM_LEVEL + 1, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
    }
}

/* zng_deflateInit2 with out-of-range strategies:
 * - strategy -1 is rejected with Z_STREAM_ERROR;
 * - strategy Z_FIXED + 1 is rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_init2_strategy_out_of_range() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(deflateInit2(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, MAX_WBITS, MAX_MEM_LEVEL, -1), Z_STREAM_ERROR);
        assert_eq!(deflateInit2(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, MAX_WBITS, MAX_MEM_LEVEL, Z_FIXED + 1), Z_STREAM_ERROR);
    }
}

/* zng_deflateInit2_ (compat-only versioned entry point) with a NULL
 * version string:
 * - rejected with Z_VERSION_ERROR before any allocation happens. */
#[cfg(feature = "zlib_compat")]
#[test]
fn deflate_init2_versioned_bad_args() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(deflateInit2_(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, MAX_WBITS, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY, null(), size_of_val(&strm) as i32), Z_VERSION_ERROR);
    }
}

/* ========================================================================== */
/* zng_deflateParams                                                          */
/* ========================================================================== */

/* zng_deflateParams on a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_params_null_stream() {
    unsafe {
        assert_eq!(deflateParams(null_mut(), Z_DEFAULT_COMPRESSION, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
    }
}

/* zng_deflateParams on a zeroed (uninitialized) stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_params_uninitialized_stream() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(deflateParams(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
    }
}

/* zng_deflateParams with out-of-range values on an initialized stream:
 * - level -2 is rejected with Z_STREAM_ERROR;
 * - level 10 is rejected with Z_STREAM_ERROR;
 * - strategy -1 is rejected with Z_STREAM_ERROR;
 * - strategy Z_FIXED + 1 is rejected with Z_STREAM_ERROR;
 * - the stream remains usable and ends cleanly. */
#[test]
fn deflate_params_out_of_range() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        assert_eq!(deflateParams(&mut strm, -2, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
        assert_eq!(deflateParams(&mut strm, 10, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
        assert_eq!(deflateParams(&mut strm, Z_DEFAULT_COMPRESSION, -1), Z_STREAM_ERROR);
        assert_eq!(deflateParams(&mut strm, Z_DEFAULT_COMPRESSION, Z_FIXED + 1), Z_STREAM_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_deflatePending                                                         */
/* ========================================================================== */

/* zng_deflatePending on a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_pending_null_stream() {
    unsafe {
        let mut pending: u32 = 0;
        let mut bits: i32 = 0;
        assert_eq!(deflatePending(null_mut(), &mut pending, &mut bits), Z_STREAM_ERROR);
    }
}

/* zng_deflatePending on a zeroed (uninitialized) stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_pending_uninitialized_stream() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut pending: u32 = 0;
        let mut bits: i32 = 0;
        assert_eq!(deflatePending(&mut strm, &mut pending, &mut bits), Z_STREAM_ERROR);
    }
}

/* zng_deflatePending with NULL out-params on an initialized stream:
 * - each combination of NULL pending/bits out-params is legal -> Z_OK;
 * - the stream ends cleanly. */
#[test]
fn deflate_pending_null_out_params() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        let mut pending: u32 = 0;
        let mut bits: i32 = 0;
        assert_eq!(deflatePending(&mut strm, null_mut(), &mut bits), Z_OK);
        assert_eq!(deflatePending(&mut strm, &mut pending, null_mut()), Z_OK);
        assert_eq!(deflatePending(&mut strm, null_mut(), null_mut()), Z_OK);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_deflatePrime                                                           */
/* ========================================================================== */

/* zng_deflatePrime on a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_prime_null_stream() {
    unsafe {
        assert_eq!(deflatePrime(null_mut(), 8, 0xff), Z_STREAM_ERROR);
    }
}

/* zng_deflatePrime on a zeroed (uninitialized) stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_prime_uninitialized_stream() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(deflatePrime(&mut strm, 8, 0xff), Z_STREAM_ERROR);
    }
}

/* zng_deflatePrime with out-of-range bit counts on an initialized stream:
 * - bits -1 is rejected with Z_BUF_ERROR;
 * - bits 65, above the bit buffer capacity, is rejected with Z_BUF_ERROR;
 * - the stream remains usable and ends cleanly. */
#[test]
fn deflate_prime_bits_out_of_range() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        assert_eq!(deflatePrime(&mut strm, -1, 0xff), Z_BUF_ERROR);
        assert_eq!(deflatePrime(&mut strm, 65, 0xff), Z_BUF_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_deflateReset / zng_deflateResetKeep                                    */
/* ========================================================================== */

/* zng_deflateReset / zng_deflateResetKeep on a NULL stream:
 * - both are rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_reset_null_stream() {
    unsafe {
        assert_eq!(deflateReset(null_mut()), Z_STREAM_ERROR);
        assert_eq!(deflateResetKeep(null_mut()), Z_STREAM_ERROR);
    }
}

/* zng_deflateReset / zng_deflateResetKeep on a zeroed (uninitialized) stream:
 * - both are rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_reset_uninitialized_stream() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(deflateReset(&mut strm), Z_STREAM_ERROR);
        assert_eq!(deflateResetKeep(&mut strm), Z_STREAM_ERROR);
    }
}

/* ========================================================================== */
/* zng_deflateSetDictionary                                                   */
/* ========================================================================== */

/* zng_deflateSetDictionary on a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_set_dictionary_null_stream() {
    unsafe {
        assert_eq!(deflateSetDictionary(null_mut(), c"abc".as_ptr() as *const u8, 3), Z_STREAM_ERROR);
    }
}

/* zng_deflateSetDictionary on a zeroed (uninitialized) stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_set_dictionary_uninitialized_stream() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(deflateSetDictionary(&mut strm, c"abc".as_ptr() as *const u8, 3), Z_STREAM_ERROR);
    }
}

/* zng_deflateSetDictionary with a NULL dictionary on an initialized stream:
 * - rejected with Z_STREAM_ERROR even when the length is 0;
 * - the stream remains usable and ends cleanly. */
#[test]
fn deflate_set_dictionary_null_dictionary() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        assert_eq!(deflateSetDictionary(&mut strm, null(), 0), Z_STREAM_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* zng_deflateSetDictionary on a gzip-wrapped stream:
 * - rejected with Z_STREAM_ERROR, as dictionaries are not supported for
 *   gzip streams;
 * - the stream remains usable and ends cleanly. */
#[test]
fn deflate_set_dictionary_gzip_stream() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_gzip(&mut strm), Z_OK);
        assert_eq!(deflateSetDictionary(&mut strm, c"abc".as_ptr() as *const u8, 3), Z_STREAM_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* zng_deflateSetDictionary after compression has started:
 * - rejected with Z_STREAM_ERROR once the stream is BUSY;
 * - the half-used stream ends with Z_DATA_ERROR, as it never finished. */
#[test]
fn deflate_set_dictionary_after_compression() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        assert_eq!(start_compression(&mut strm), Z_OK);
        assert_eq!(deflateSetDictionary(&mut strm, c"abc".as_ptr() as *const u8, 3), Z_STREAM_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_DATA_ERROR);
    }
}

/* ========================================================================== */
/* zng_deflateSetHeader                                                       */
/* ========================================================================== */

/* zng_deflateSetHeader on a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_set_header_null_stream() {
    unsafe {
        let mut header: gz_header = zeroed();
        assert_eq!(deflateSetHeader(null_mut(), &mut header), Z_STREAM_ERROR);
    }
}

/* zng_deflateSetHeader on a zeroed (uninitialized) stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_set_header_uninitialized_stream() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut header: gz_header = zeroed();
        assert_eq!(deflateSetHeader(&mut strm, &mut header), Z_STREAM_ERROR);
    }
}

/* zng_deflateSetHeader on a zlib-wrapped (non-gzip) stream:
 * - rejected with Z_STREAM_ERROR, even when the header is NULL;
 * - the stream remains usable and ends cleanly. */
#[test]
fn deflate_set_header_non_gzip_stream() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        assert_eq!(deflateSetHeader(&mut strm, null_mut()), Z_STREAM_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* zng_deflateSetHeader on a gzip-wrapped stream:
 * - a NULL header is legal (it means "no extra header") -> Z_OK;
 * - a zeroed gz_header is accepted -> Z_OK;
 * - the stream ends cleanly. */
#[test]
fn deflate_set_header_gzip_stream() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_gzip(&mut strm), Z_OK);
        assert_eq!(deflateSetHeader(&mut strm, null_mut()), Z_OK);
        let mut header: gz_header = zeroed();
        assert_eq!(deflateSetHeader(&mut strm, &mut header), Z_OK);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_deflateSetParams (native API only)                                     */
/* ========================================================================== */

/* zng_deflateSetParams on a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[cfg(not(feature = "zlib_compat"))]
#[test]
fn deflate_set_params_null_stream() {
    unsafe {
        let mut value: i32 = 1;
        let mut params: [zng_deflate_param_value; 1] = zeroed();
        params[0].param = Z_DEFLATE_LEVEL;
        params[0].buf = &raw mut value as *mut c_void;
        params[0].size = size_of_val(&value);
        assert_eq!(zng_deflateSetParams(null_mut(), params.as_mut_ptr(), 1), Z_STREAM_ERROR);
    }
}

/* zng_deflateSetParams on a zeroed (uninitialized) stream:
 * - rejected with Z_STREAM_ERROR. */
#[cfg(not(feature = "zlib_compat"))]
#[test]
fn deflate_set_params_uninitialized_stream() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut value: i32 = 1;
        let mut params: [zng_deflate_param_value; 1] = zeroed();
        params[0].param = Z_DEFLATE_LEVEL;
        params[0].buf = &raw mut value as *mut c_void;
        params[0].size = size_of_val(&value);
        assert_eq!(zng_deflateSetParams(&mut strm, params.as_mut_ptr(), 1), Z_STREAM_ERROR);
    }
}

/* zng_deflateSetParams with a NULL params array but count > 0:
 * - rejected with Z_BUF_ERROR (the documented buffer-problem code) instead
 *   of dereferencing the NULL array;
 * - a NULL array is accepted when the count is zero (Z_OK);
 * - the stream remains usable and ends cleanly. */
#[cfg(not(feature = "zlib_compat"))]
#[test]
fn deflate_set_params_null_params() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        assert_eq!(zng_deflateSetParams(&mut strm, null_mut(), 1), Z_BUF_ERROR);
        /* A NULL array is fine when there are no parameters to process. */
        assert_eq!(zng_deflateSetParams(&mut strm, null_mut(), 0), Z_OK);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* zng_deflateSetParams with a value buffer too small for the parameter:
 * - the call reports Z_BUF_ERROR;
 * - the per-parameter status carries Z_BUF_ERROR as well. */
#[cfg(not(feature = "zlib_compat"))]
#[test]
fn deflate_set_params_buffer_too_small() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        let mut value: i32 = 1;
        let mut params: [zng_deflate_param_value; 1] = zeroed();
        params[0].param = Z_DEFLATE_LEVEL;
        params[0].buf = &raw mut value as *mut c_void;
        params[0].size = 1; /* too small for an int */
        assert_eq!(zng_deflateSetParams(&mut strm, params.as_mut_ptr(), 1), Z_BUF_ERROR);
        assert_eq!(params[0].status, Z_BUF_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* zng_deflateSetParams with the same parameter listed twice:
 * - rejected with Z_BUF_ERROR. */
#[cfg(not(feature = "zlib_compat"))]
#[test]
fn deflate_set_params_duplicate_param() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        let mut first: i32 = 1;
        let mut second: i32 = 2;
        let mut params: [zng_deflate_param_value; 2] = zeroed();
        params[0].param = Z_DEFLATE_LEVEL;
        params[0].buf = &raw mut first as *mut c_void;
        params[0].size = size_of_val(&first);
        params[1].param = Z_DEFLATE_LEVEL;
        params[1].buf = &raw mut second as *mut c_void;
        params[1].size = size_of_val(&second);
        assert_eq!(zng_deflateSetParams(&mut strm, params.as_mut_ptr(), 2), Z_BUF_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* zng_deflateSetParams with an unknown parameter id:
 * - the call reports Z_VERSION_ERROR, the code the API uses for unsupported
 *   parameters;
 * - the per-parameter status carries Z_VERSION_ERROR as well. */
#[cfg(not(feature = "zlib_compat"))]
#[test]
fn deflate_set_params_unknown_param() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        let mut value: i32 = 1;
        let mut params: [zng_deflate_param_value; 1] = zeroed();
        params[0].param = Z_DEFLATE_REPRODUCIBLE + 1;
        params[0].buf = &raw mut value as *mut c_void;
        params[0].size = size_of_val(&value);
        assert_eq!(zng_deflateSetParams(&mut strm, params.as_mut_ptr(), 1), Z_VERSION_ERROR);
        assert_eq!(params[0].status, Z_VERSION_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_deflateTune                                                            */
/* ========================================================================== */

/* zng_deflateTune on a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_tune_null_stream() {
    unsafe {
        assert_eq!(deflateTune(null_mut(), 4, 4, 8, 4), Z_STREAM_ERROR);
    }
}

/* zng_deflateTune on a zeroed (uninitialized) stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_tune_uninitialized_stream() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(deflateTune(&mut strm, 4, 4, 8, 4), Z_STREAM_ERROR);
    }
}

/* zng_deflateTune on an initialized stream:
 * - accepted with Z_OK; the tuning values themselves are not range-checked,
 *   as in upstream zlib;
 * - the stream ends cleanly. */
#[test]
fn deflate_tune_initialized_stream() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        assert_eq!(deflateTune(&mut strm, 4, 4, 8, 4), Z_OK);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_deflateUsed                                                            */
/* ========================================================================== */

/* zng_deflateUsed on a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_used_null_stream() {
    unsafe {
        let mut bits: i32 = 0;
        assert_eq!(deflateUsed(null_mut(), &mut bits), Z_STREAM_ERROR);
    }
}

/* zng_deflateUsed on a zeroed (uninitialized) stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn deflate_used_uninitialized_stream() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut bits: i32 = 0;
        assert_eq!(deflateUsed(&mut strm, &mut bits), Z_STREAM_ERROR);
    }
}

/* zng_deflateUsed with a NULL out-param on an initialized stream:
 * - the NULL variant is legal and returns Z_OK;
 * - the live-pointer variant also returns Z_OK;
 * - the stream ends cleanly. */
#[test]
fn deflate_used_null_out_param() {
    unsafe {
        let mut strm: z_stream = zeroed();
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        let mut bits: i32 = 0;
        assert_eq!(deflateUsed(&mut strm, null_mut()), Z_OK);
        assert_eq!(deflateUsed(&mut strm, &mut bits), Z_OK);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* Induced allocation failures (after test/infcover.c)                        */
/* ========================================================================== */

/* A memory zone that counts allocations and can be told to fail after a
 * number of successful ones. Allocations are filled with 0xa5 so the code is
 * not allowed to rely on zeroed memory, as in infcover. */
struct mem_zone {
    allocs: c_int,     /* successful allocations so far */
    frees: c_int,      /* frees so far */
    fail_after: c_int, /* fail once this many allocations have succeeded */
}

unsafe extern "C" fn zone_alloc(opaque: *mut c_void, count: u32, size: u32) -> *mut c_void {
    let zone: *mut mem_zone = opaque as *mut mem_zone;
    if zone.is_null() || (*zone).allocs >= (*zone).fail_after {
        return null_mut();
    }
    let ptr: *mut c_void = malloc(count as usize * size as usize);
    if ptr.is_null() {
        return null_mut();
    }
    write_bytes(ptr as *mut u8, 0xa5, count as usize * size as usize);
    (*zone).allocs += 1;
    ptr
}

unsafe extern "C" fn zone_free(opaque: *mut c_void, ptr: *mut c_void) {
    let zone: *mut mem_zone = opaque as *mut mem_zone;
    if zone.is_null() {
        return;
    }
    /* Count real frees only; free(NULL) is a no-op. */
    (*zone).frees += !ptr.is_null() as c_int;
    free(ptr);
}

/* Point the stream's allocator at the zone. */
unsafe fn install_zone(strm: *mut z_stream, zone: *mut mem_zone) {
    (*strm).zalloc = Some(zone_alloc);
    (*strm).zfree = Some(zone_free);
    (*strm).opaque = zone as *mut c_void;
}

/* zng_deflateInit when the very first allocation fails:
 * - Z_MEM_ERROR is returned;
 * - nothing was allocated, so nothing can leak (0 allocs, 0 frees);
 * - no partial state exists (the stream's state pointer stays NULL). */
#[test]
fn deflate_init_alloc_failure() {
    unsafe {
        let mut strm: z_stream = zeroed();
        let mut zone: mem_zone = zeroed();
        zone.fail_after = 0; /* fail the very first allocation */
        install_zone(&mut strm, &mut zone);

        assert_eq!(deflateInit(&mut strm, Z_DEFAULT_COMPRESSION), Z_MEM_ERROR);
        /* Nothing was allocated, so nothing may be leaked, and no state exists. */
        assert_eq!(zone.allocs, 0);
        assert_eq!(zone.frees, 0);
        assert!(strm.state.is_null());
    }
}

/* zng_deflateInit after a failed initialization:
 * - the first init fails with Z_MEM_ERROR;
 * - the same stream and allocator initialize fine once allocation succeeds,
 *   using exactly one allocation;
 * - deflateEnd releases that single allocation. */
#[test]
fn deflate_init_recover_after_alloc_failure() {
    unsafe {
        let mut strm: z_stream = zeroed();
        let mut zone: mem_zone = zeroed();
        zone.fail_after = 0;
        install_zone(&mut strm, &mut zone);

        assert_eq!(deflateInit(&mut strm, Z_DEFAULT_COMPRESSION), Z_MEM_ERROR);

        /* The same stream and allocator work once the allocation succeeds. */
        zone.fail_after = 16;
        assert_eq!(deflateInit(&mut strm, Z_DEFAULT_COMPRESSION), Z_OK);
        assert_eq!(zone.allocs, 1);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
        assert_eq!(zone.frees, 1);
    }
}

/* zng_deflateCopy when the copy's allocation fails:
 * - Z_MEM_ERROR is returned and no extra allocation leaks (the source's
 *   init allocation is the only one);
 * - as in upstream zlib, the destination is clobbered by the failed attempt
 *   (its state aliases the source's) and must not be used;
 * - the source stream is unaffected: it still compresses, ends with
 *   Z_DATA_ERROR (mid-stream), and releases exactly one allocation. */
#[test]
fn deflate_copy_alloc_failure() {
    unsafe {
        let mut source: z_stream = zeroed();
        let mut dest: z_stream = zeroed();
        let mut zone: mem_zone = zeroed();
        zone.fail_after = 1; /* the init allocation succeeds, the copy's fails */
        install_zone(&mut source, &mut zone);

        assert_eq!(deflateInit2(&mut source, Z_DEFAULT_COMPRESSION, Z_DEFLATED, MAX_WBITS, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY), Z_OK);
        assert_eq!(deflateCopy(&mut dest, &mut source), Z_MEM_ERROR);
        /* The failed copy must not leak: only the one init allocation exists. */
        assert_eq!(zone.allocs, 1);
        assert_eq!(zone.frees, 0);
        /* As in upstream zlib, dest is clobbered by the copy attempt (its state
         * now aliases source's); it must simply not be used afterwards. The
         * source stream is unaffected and still works. */
        assert_eq!(start_compression(&mut source), Z_OK);
        assert_eq!(deflateEnd(&mut source), Z_DATA_ERROR);
        assert_eq!(zone.frees, 1);
    }
}

/* Every deflate entry point on a stream whose initialization failed:
 * - zng_deflate, zng_deflateParams, zng_deflateReset and zng_deflateEnd all
 *   reject it with Z_STREAM_ERROR;
 * - zng_deflateBound falls back to the conservative value instead of
 *   crashing. */
#[test]
fn deflate_after_failed_init() {
    unsafe {
        let mut strm: z_stream = zeroed();
        let mut zone: mem_zone = zeroed();
        let mut output: [u8; 64] = [0; 64];
        zone.fail_after = 0;
        install_zone(&mut strm, &mut zone);

        assert_eq!(deflateInit(&mut strm, Z_DEFAULT_COMPRESSION), Z_MEM_ERROR);

        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(deflate(&mut strm, Z_NO_FLUSH), Z_STREAM_ERROR);
        assert_eq!(deflateParams(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
        assert_eq!(deflateReset(&mut strm), Z_STREAM_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_STREAM_ERROR);
        /* The bound falls back to the conservative value instead of crashing. */
        assert!(deflateBound(&mut strm, 1024) >= 1024);
    }
}

/* ========================================================================== */
/* Stream state machine errors                                                */
/* ========================================================================== */

/* Repeating a flush without new input:
 * - the first Z_PARTIAL_FLUSH on an empty stream succeeds;
 * - repeating it with no new input is rejected with Z_BUF_ERROR;
 * - the half-flushed stream ends with Z_DATA_ERROR, as it never finished. */
#[test]
fn deflate_duplicate_flush_without_input() {
    unsafe {
        let mut strm: z_stream = zeroed();
        let mut output: [u8; 256] = [0; 256];
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(deflate(&mut strm, Z_PARTIAL_FLUSH), Z_OK);
        assert_eq!(deflate(&mut strm, Z_PARTIAL_FLUSH), Z_BUF_ERROR);
        assert_eq!(deflateEnd(&mut strm), Z_DATA_ERROR);
    }
}

/* Stream state machine rules after the stream has been finished:
 * - the initial Z_FINISH completes the 128-byte input (Z_STREAM_END);
 * - any other flush is rejected with Z_STREAM_ERROR;
 * - supplying new input is rejected with Z_BUF_ERROR;
 * - repeated Z_FINISH calls keep returning Z_STREAM_END;
 * - the finished stream can still be ended normally. */
#[test]
fn deflate_finish_state_rules() {
    unsafe {
        let mut strm: z_stream = zeroed();
        let mut input: [u8; 128] = [0; 128];
        let mut output: [u8; 512] = [0; 512];
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        input.fill(b'a');
        strm.next_in = input.as_ptr();
        strm.avail_in = size_of_val(&input) as u32;
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(deflate(&mut strm, Z_FINISH), Z_STREAM_END);

        assert_eq!(deflate(&mut strm, Z_NO_FLUSH), Z_STREAM_ERROR);
        strm.avail_in = size_of_val(&input) as u32;
        assert_eq!(deflate(&mut strm, Z_FINISH), Z_BUF_ERROR);
        strm.avail_in = 0;
        assert_eq!(deflate(&mut strm, Z_FINISH), Z_STREAM_END);
        assert_eq!(deflateEnd(&mut strm), Z_OK);
    }
}

/* zng_deflateParams when the mandatory block flush cannot complete: 64 KiB
 * of incompressible data are fed through a 32-byte output buffer, so the
 * pending block cannot drain:
 * - the initial Z_NO_FLUSH consumes the input and returns Z_OK;
 * - the parameter change (strategy default -> filtered) is rejected with
 *   Z_BUF_ERROR; a strategy change forces the flush in every build
 *   configuration, unlike a level change whose compression function may not
 *   change (e.g. WITH_NEW_STRATEGIES=OFF);
 * - the stream is not corrupted: finishing with a big buffer succeeds
 *   (Z_STREAM_END) and the stream ends cleanly;
 * - the recovered data is intact: decompressing everything emitted yields
 *   exactly the original input (this catches truncation or corruption of the
 *   buffered data across the Z_BUF_ERROR interruption). */
#[test]
fn deflate_params_pending_data() {
    unsafe {
        let mut strm: z_stream = zeroed();
        /* Heap-allocated (std::vector): a 70 KiB stack frame would overflow the
         * default 64 KB wasm stack in the Emscripten build, and RAII keeps the
         * buffer freed on the assertion-failure return paths. */
        let mut output: Vec<u8> = vec![0; 65536 + 4096];
        let input: *mut u8 = gen_test_data(TEST_DATA_RANDOM, 65536);
        assert!(!input.is_null());
        assert_eq!(init_deflate(&mut strm, MAX_WBITS), Z_OK);
        strm.next_in = input;
        strm.avail_in = 65536;
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = 32; /* too small to drain the pending block */
        assert_eq!(deflate(&mut strm, Z_NO_FLUSH), Z_OK);

        assert_eq!(deflateParams(&mut strm, Z_DEFAULT_COMPRESSION, Z_FILTERED), Z_BUF_ERROR);

        if strm.avail_out == 0 {
            strm.next_out = output.as_ptr().add(strm.total_out as usize) as *mut u8;
        }
        strm.avail_out = (output.len() - strm.total_out as usize) as u32;
        assert_eq!(deflate(&mut strm, Z_FINISH), Z_STREAM_END);

        /* Decompress everything emitted and compare with the original input. */
        let compressed_size: u32 = strm.total_out as u32;
        let mut recovered: Vec<u8> = vec![0; compressed_size as usize];
        /* The stream must be zeroed before inflateInit2: the allocator hooks are
         * read from it and an uninitialized stream would call through garbage. */
        let mut inf: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut inf, MAX_WBITS), Z_OK);
        inf.next_in = output.as_ptr();
        inf.avail_in = compressed_size;
        inf.next_out = recovered.as_mut_ptr();
        inf.avail_out = compressed_size;
        assert_eq!(inflate(&mut inf, Z_FINISH), Z_STREAM_END);
        assert_eq!(inf.total_in as u32, compressed_size);
        assert_eq!(inf.total_out, 65536);
        assert!(from_raw_parts(recovered.as_ptr(), 65536) == from_raw_parts(input, 65536));
        assert_eq!(inflateEnd(&mut inf), Z_OK);

        assert_eq!(deflateEnd(&mut strm), Z_OK);
        free(input as *mut c_void);
    }
}
