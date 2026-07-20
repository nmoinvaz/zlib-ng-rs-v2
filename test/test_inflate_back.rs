/* test_inflate_back.rs - Test inflateBack() with safe mode match bailout
 * Verifies that inflateBack() correctly handles the MATCH state when
 * inflate_fast() bails out due to insufficient output space.
 */

use std::ffi::{c_int, c_void};
use std::mem::zeroed;
use std::ptr::copy_nonoverlapping;
use std::slice::from_raw_parts;
use z::zbuild::z_uintmax_t;
use z::zconf::{MAX_MEM_LEVEL, MAX_WBITS};
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

/* Callback to provide all input at once */
unsafe extern "C" fn pull_all(desc: *mut c_void, buf: *mut *const u8) -> u32 {
    let strm = desc as *mut z_stream;
    if (*strm).avail_in == 0 {
        return 0;
    }
    *buf = (*strm).next_in;
    let avail: u32 = (*strm).avail_in;
    (*strm).avail_in = 0;
    avail
}

struct output_state {
    buf: *mut u8,
    size: usize,
    pos: usize,
}

/* Callback to collect all output */
unsafe extern "C" fn push_all(desc: *mut c_void, buf: *mut u8, len: u32) -> i32 {
    let out = desc as *mut output_state;
    if (*out).pos + len as usize > (*out).size {
        return 1; /* overflow */
    }
    copy_nonoverlapping(buf, (*out).buf.add((*out).pos), len as usize);
    (*out).pos += len as usize;
    0
}

const wbits: c_int = 9;
const wsize: u32 = 1 << wbits;
const data_size: u32 = wsize * 64;

/* Test that inflateBack() handles the MATCH state when inflate_fast() bails
 * out due to insufficient output space. */
#[test]
fn match_state() {
    unsafe {
        let mut err: c_int;

        let window = malloc(wsize as usize) as *mut u8;
        let decompressed = malloc(data_size as usize) as *mut u8;
        let original = malloc(data_size as usize) as *mut u8;
        assert!(!window.is_null());
        assert!(!decompressed.is_null());
        assert!(!original.is_null());

        /* Generate data that triggers MATCH bailout */
        /* 5-byte repeating pattern -> len=258 dist=5 tokens */
        for i in 0..data_size as usize {
            *original.add(i) = (i % 5) as u8;
        }

        /* Compress with raw deflate (no zlib/gzip header) */
        let mut c_strm: z_stream = zeroed();
        err = deflateInit2(&mut c_strm, Z_BEST_COMPRESSION, Z_DEFLATED,
                           -wbits, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        let comp_bound: z_uintmax_t = deflateBound(&mut c_strm, data_size as _) as z_uintmax_t;
        let compressed = malloc(comp_bound as usize) as *mut u8;
        assert!(!compressed.is_null());

        c_strm.next_in = original;
        c_strm.avail_in = data_size;
        c_strm.next_out = compressed;
        c_strm.avail_out = comp_bound as u32;

        err = deflate(&mut c_strm, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);
        let compressed_size: u32 = c_strm.total_out as u32;
        deflateEnd(&mut c_strm);

        /* Decompress with inflateBack() */
        let mut d_strm: z_stream = zeroed();

        err = inflateBackInit(&mut d_strm, wbits, window);
        assert_eq!(err, Z_OK);

        d_strm.next_in = compressed;
        d_strm.avail_in = compressed_size;

        let mut out_state = output_state { buf: decompressed, size: data_size as usize, pos: 0 };

        let desc = &raw mut d_strm;
        err = inflateBack(desc, Some(pull_all), desc as *mut c_void, Some(push_all), &raw mut out_state as *mut c_void);
        assert_eq!(err, Z_STREAM_END);

        inflateBackEnd(&mut d_strm);

        /* Verify decompressed output matches original */
        assert_eq!(out_state.pos, data_size as usize);
        assert!(from_raw_parts(decompressed, data_size as usize) == from_raw_parts(original, data_size as usize));

        free(compressed as *mut c_void);
        free(original as *mut c_void);
        free(decompressed as *mut c_void);
        free(window as *mut c_void);
    }
}

/* Test that inflateBack() rejects a distance that reaches past its window when
 * inflate_fast() bails out to the MATCH state, instead of copying from before
 * the caller-supplied window. */
#[test]
fn match_state_invalid_distance() {
    unsafe {
        let mut err: c_int;
        /* Prefix length is chosen so the repeat below starts late in a window pass,
         * leaving fewer than 258 bytes of window space and forcing inflate_fast()
         * into its MATCH bailout. */
        let small_wbits: c_int = 8;
        let small_wsize: u32 = 1 << small_wbits;
        let prefix: u32 = small_wsize + 144;
        let src_size: u32 = prefix + 258 + 42;

        let decompressed = malloc(data_size as usize) as *mut u8;
        let original = malloc(data_size as usize) as *mut u8;
        assert!(!decompressed.is_null());
        assert!(!original.is_null());

        /* Unpredictable prefix so the first long-distance match is the one below,
         * then a 258-byte repeat of the start, giving dist > wsize. */
        let mut seed: u32 = 0x12345678;
        for i in 0..src_size as usize {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            *original.add(i) = (seed >> 16) as u8;
        }
        copy_nonoverlapping(original, original.add(prefix as usize), 258);

        /* Compress with a full-size window so the encoder may use the long distance */
        let mut c_strm: z_stream = zeroed();
        err = deflateInit2(&mut c_strm, Z_BEST_COMPRESSION, Z_DEFLATED,
                           -MAX_WBITS, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        let comp_bound: z_uintmax_t = deflateBound(&mut c_strm, src_size as _) as z_uintmax_t;
        let compressed = malloc(comp_bound as usize) as *mut u8;
        assert!(!compressed.is_null());

        c_strm.next_in = original;
        c_strm.avail_in = src_size;
        c_strm.next_out = compressed;
        c_strm.avail_out = comp_bound as u32;

        err = deflate(&mut c_strm, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);
        let compressed_size: u32 = c_strm.total_out as u32;
        deflateEnd(&mut c_strm);

        /* Decompress with a window too small for that distance */
        let mut d_strm: z_stream = zeroed();

        let small_window = malloc(small_wsize as usize) as *mut u8;
        assert!(!small_window.is_null());

        err = inflateBackInit(&mut d_strm, small_wbits, small_window);
        assert_eq!(err, Z_OK);

        d_strm.next_in = compressed;
        d_strm.avail_in = compressed_size;

        let mut out_state = output_state { buf: decompressed, size: data_size as usize, pos: 0 };

        let desc = &raw mut d_strm;
        err = inflateBack(desc, Some(pull_all), desc as *mut c_void, Some(push_all), &raw mut out_state as *mut c_void);
        assert_eq!(err, Z_DATA_ERROR);

        inflateBackEnd(&mut d_strm);
        free(small_window as *mut c_void);
        free(compressed as *mut c_void);
        free(original as *mut c_void);
        free(decompressed as *mut c_void);
    }
}
