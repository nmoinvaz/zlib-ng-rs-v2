/* test_deflate.rs -- Test deflate/inflate round-trip with various levels, sizes, and strategies */

use crate::test_data_p::*;
use std::ffi::{c_int, c_ulong, c_void};
use std::mem::zeroed;
use std::ptr::null_mut;
use std::slice::from_raw_parts;
use z::zconf::{MAX_MEM_LEVEL, MAX_WBITS};
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

const MAX_SIZE: usize = 1024 * 1024;

unsafe fn round_trip(inbuf: *const u8, size: usize, level: c_int, window_bits: c_int, strategy: c_int) {
    let compbuf: *mut u8;
    let decompbuf: *mut u8;
    let (mut c_stream, mut d_stream): (z_stream, z_stream);
    let mut err: c_int;

    /* Allocate output buffer */
    let compbuf_size: c_ulong = deflateBound(null_mut(), size as c_ulong);
    compbuf = malloc(compbuf_size as usize) as *mut u8;
    assert!(!compbuf.is_null());

    /* Compress */
    c_stream = zeroed();
    err = deflateInit2(&mut c_stream, level, Z_DEFLATED, window_bits, MAX_MEM_LEVEL, strategy);
    assert_eq!(err, Z_OK, "deflateInit2 failed");

    c_stream.next_in = inbuf;
    c_stream.avail_in = size as u32;
    c_stream.next_out = compbuf;
    c_stream.avail_out = compbuf_size as u32;

    err = deflate(&mut c_stream, Z_FINISH);
    assert_eq!(err, Z_STREAM_END,
        "size: {}\nlevel: {}\nwindow_bits: {}\nstrategy: {}", size, level, window_bits, strategy);

    let comp_size: usize = c_stream.total_out as usize;

    err = deflateEnd(&mut c_stream);
    assert_eq!(err, Z_OK);

    /* Decompress and verify round-trip */
    decompbuf = malloc(size) as *mut u8;
    assert!(!decompbuf.is_null());

    d_stream = zeroed();
    err = inflateInit2(&mut d_stream, window_bits);
    assert_eq!(err, Z_OK, "inflateInit2 failed");

    d_stream.next_in = compbuf;
    d_stream.avail_in = comp_size as u32;
    d_stream.next_out = decompbuf;
    d_stream.avail_out = size as u32;

    err = inflate(&mut d_stream, Z_FINISH);
    assert_eq!(err, Z_STREAM_END,
        "size: {}\nlevel: {}\nwindow_bits: {}\nstrategy: {}", size, level, window_bits, strategy);

    assert_eq!(d_stream.total_in as usize, comp_size);
    assert_eq!(d_stream.total_out as usize, size);
    assert!(from_raw_parts(inbuf, size) == from_raw_parts(decompbuf, size), "round-trip data mismatch");

    err = inflateEnd(&mut d_stream);
    assert_eq!(err, Z_OK);

    free(compbuf as *mut c_void);
    free(decompbuf as *mut c_void);
}

#[test]
fn deflate_variant_round_trip() {
    unsafe {
        let inbuf: *mut u8 = gen_test_data(TEST_DATA_TEXT, MAX_SIZE);
        assert!(!inbuf.is_null());

        for size in [1024, 16384, 131072, 1048576] {
            for level in [1, 3, 6, 9] {
                for window_bits in [MAX_WBITS, -MAX_WBITS] {
                    for strategy in [Z_DEFAULT_STRATEGY, Z_FILTERED, Z_HUFFMAN_ONLY, Z_RLE, Z_FIXED] {
                        round_trip(inbuf, size, level, window_bits, strategy);
                    }
                }
            }
        }

        /* Windows below 32K slide the window buffer by more than w_size. */
        for size in [131072, 1048576] {
            for level in [1, 3, 6, 9] {
                round_trip(inbuf, size, level, -9, Z_DEFAULT_STRATEGY);
            }
        }

        free(inbuf as *mut c_void);
    }
}

/* deflateResetKeep() in the middle of a stream drops the input that was buffered but not yet
 * compressed, so none of it ends up in the next stream. */
#[test]
fn reset_keep_drops_buffered_input() {
    unsafe {
        let (first, mut second): ([u8; 5000], [u8; 3000]) = ([0; 5000], [0; 3000]);
        let (mut out, mut decoded): ([u8; 8192], [u8; 8192]) = ([0; 8192], [0; 8192]);
        /* No byte of the second input occurs in the first, so no match reaches back into it. */
        for i in 0..second.len() {
            second[i] = (1 + i % 255) as u8;
        }

        for level in 0..=9 {
            let (mut c_strm, mut d_strm): (z_stream, z_stream) = (zeroed(), zeroed());
            assert_eq!(deflateInit2(&mut c_strm, level, Z_DEFLATED, -MAX_WBITS, 8, Z_DEFAULT_STRATEGY), Z_OK);
            c_strm.next_in = first.as_ptr();
            c_strm.avail_in = size_of_val(&first) as u32;
            c_strm.next_out = out.as_mut_ptr();
            c_strm.avail_out = size_of_val(&out) as u32;
            assert_eq!(deflate(&mut c_strm, Z_NO_FLUSH), Z_OK);
            assert_eq!(deflateResetKeep(&mut c_strm), Z_OK);
            c_strm.next_in = second.as_ptr();
            c_strm.avail_in = size_of_val(&second) as u32;
            c_strm.next_out = out.as_mut_ptr();
            c_strm.avail_out = size_of_val(&out) as u32;
            assert_eq!(deflate(&mut c_strm, Z_FINISH), Z_STREAM_END);
            let comp_len: u32 = c_strm.total_out as u32;
            assert_eq!(deflateEnd(&mut c_strm), Z_OK);

            assert_eq!(inflateInit2(&mut d_strm, -MAX_WBITS), Z_OK);
            d_strm.next_in = out.as_ptr();
            d_strm.avail_in = comp_len;
            d_strm.next_out = decoded.as_mut_ptr();
            d_strm.avail_out = size_of_val(&decoded) as u32;
            assert_eq!(inflate(&mut d_strm, Z_FINISH), Z_STREAM_END, "level {}", level);
            assert_eq!(d_strm.total_out as usize, size_of_val(&second), "level {}", level);
            assert!(decoded[..second.len()] == second, "level {}", level);
            assert_eq!(inflateEnd(&mut d_strm), Z_OK);
        }
    }
}
