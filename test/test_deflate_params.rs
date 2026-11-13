/* test_deflate_params.rs - Test deflate() with dynamic change of compression level */

use std::ffi::{c_int, c_void};
use std::mem::zeroed;
use std::ptr::copy_nonoverlapping;
use std::slice::from_raw_parts;
use z::zlib::*;

unsafe extern "C" {
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

const COMPR_BUFFER_SIZE: u32 = 48 * 1024;
const UNCOMPR_BUFFER_SIZE: u32 = 64 * 1024;
const UNCOMPR_RAND_SIZE: u32 = 8 * 1024;

/* Fill a buffer with deterministic, effectively incompressible bytes. */
unsafe fn fill_random(buf: *mut u8, len: u32) {
    let mut r: u32 = 0xa5a5a5a5;
    for i in 0..len as usize {
        r = r.wrapping_mul(1664525).wrapping_add(1013904223);
        *buf.add(i) = (r >> 24) as u8;
    }
}

#[test]
fn deflate_params() {
    unsafe {
        let (mut c_stream, mut d_stream): (z_stream, z_stream) = (zeroed(), zeroed());
        let (compr, uncompr): (*mut u8, *mut u8);
        let (compr_len, uncompr_len): (u32, u32);
        let diff: u32;
        let mut err: c_int;
        #[cfg(not(feature = "zlib_compat"))]
        let mut level: c_int = -1;
        #[cfg(not(feature = "zlib_compat"))]
        let mut strategy: c_int = -1;
        #[cfg(not(feature = "zlib_compat"))]
        let mut params: [zng_deflate_param_value; 2] = [
            zng_deflate_param_value { param: Z_DEFLATE_LEVEL, buf: &raw mut level as *mut c_void, size: size_of_val(&level), status: 0 },
            zng_deflate_param_value { param: Z_DEFLATE_STRATEGY, buf: &raw mut strategy as *mut c_void, size: size_of_val(&strategy), status: 0 },
        ];

        compr = calloc(1, COMPR_BUFFER_SIZE as usize) as *mut u8;
        assert!(!compr.is_null());
        uncompr = calloc(1, UNCOMPR_BUFFER_SIZE as usize) as *mut u8;
        assert!(!uncompr.is_null());

        compr_len = COMPR_BUFFER_SIZE;
        uncompr_len = UNCOMPR_BUFFER_SIZE;

        fill_random(uncompr, UNCOMPR_RAND_SIZE);

        err = deflateInit(&mut c_stream, Z_BEST_SPEED);
        assert_eq!(err, Z_OK);

        c_stream.next_out = compr;
        c_stream.avail_out = compr_len;
        c_stream.next_in = uncompr;
        c_stream.avail_in = uncompr_len;

        err = deflate(&mut c_stream, Z_NO_FLUSH);
        assert_eq!(err, Z_OK);
        assert_eq!(c_stream.avail_in, 0);

        /* Feed in already compressed data and switch to no compression: */
        #[cfg(not(feature = "zlib_compat"))]
        {
            zng_deflateGetParams(&mut c_stream, params.as_mut_ptr(), params.len());
            assert_eq!(level, Z_BEST_SPEED);
            assert_eq!(strategy, Z_DEFAULT_STRATEGY);

            level = Z_NO_COMPRESSION;
            strategy = Z_DEFAULT_STRATEGY;
            zng_deflateSetParams(&mut c_stream, params.as_mut_ptr(), params.len());
        }
        #[cfg(feature = "zlib_compat")]
        {
            deflateParams(&mut c_stream, Z_NO_COMPRESSION, Z_DEFAULT_STRATEGY);
        }

        c_stream.next_in = compr;
        diff = c_stream.next_out.offset_from(compr) as u32;
        c_stream.avail_in = diff;
        err = deflate(&mut c_stream, Z_NO_FLUSH);
        assert_eq!(err, Z_OK);

        /* Switch back to compressing mode: */
        #[cfg(not(feature = "zlib_compat"))]
        {
            level = -1;
            strategy = -1;
            zng_deflateGetParams(&mut c_stream, params.as_mut_ptr(), params.len());
            assert_eq!(level, Z_NO_COMPRESSION);
            assert_eq!(strategy, Z_DEFAULT_STRATEGY);

            level = Z_BEST_COMPRESSION;
            strategy = Z_FILTERED;
            zng_deflateSetParams(&mut c_stream, params.as_mut_ptr(), params.len());
        }
        #[cfg(feature = "zlib_compat")]
        {
            deflateParams(&mut c_stream, Z_BEST_COMPRESSION, Z_FILTERED);
        }

        c_stream.next_in = uncompr;
        c_stream.avail_in = uncompr_len as _;
        err = deflate(&mut c_stream, Z_NO_FLUSH);
        assert_eq!(err, Z_OK);

        err = deflate(&mut c_stream, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);

        err = deflateEnd(&mut c_stream);
        assert_eq!(err, Z_OK);

        d_stream.next_in = compr;
        d_stream.avail_in = compr_len as _;

        err = inflateInit(&mut d_stream);
        assert_eq!(err, Z_OK);

        loop {
            d_stream.next_out = uncompr; /* discard the output */
            d_stream.avail_out = uncompr_len;
            err = inflate(&mut d_stream, Z_NO_FLUSH);
            if err == Z_STREAM_END {
                break;
            }
            assert_eq!(err, Z_OK);
            if err != Z_OK {
                break;
            }
        }

        err = inflateEnd(&mut d_stream);
        assert_eq!(err, Z_OK);

        assert_eq!(d_stream.total_out, ((2 * uncompr_len) + diff) as _);

        free(compr as *mut c_void);
        free(uncompr as *mut c_void);
    }
}

/* deflateParams must preserve match history when the params change mid-stream.
 * The second half of the input is an exact copy of the first and sits within
 * the 32K window, so preserved history turns it into cross-boundary matches.
 * If the chains were dropped at the switch the copy is re-emitted and the
 * stream nearly doubles. */
unsafe fn deflate_params_history(from_level: c_int, from_strategy: c_int, to_level: c_int, to_strategy: c_int) {
    let half: u32 = 16 * 1024;
    let len: u32 = 2 * half;

    let uncompr = calloc(1, len as usize) as *mut u8;
    let compr = calloc(1, 2 * len as usize) as *mut u8;
    let check = calloc(1, len as usize) as *mut u8;
    assert!(!uncompr.is_null() && !compr.is_null() && !check.is_null());

    fill_random(uncompr, half);
    copy_nonoverlapping(uncompr, uncompr.add(half as usize), half as usize);

    let mut c_stream: z_stream = zeroed();
    assert_eq!(deflateInit2(&mut c_stream, from_level, Z_DEFLATED, 15, 8, from_strategy), Z_OK);

    c_stream.next_out = compr;
    c_stream.avail_out = 2 * len;
    c_stream.next_in = uncompr;
    c_stream.avail_in = half;
    assert_eq!(deflate(&mut c_stream, Z_NO_FLUSH), Z_OK);
    assert_eq!(c_stream.avail_in, 0);

    assert_eq!(deflateParams(&mut c_stream, to_level, to_strategy), Z_OK);

    c_stream.next_in = uncompr.add(half as usize);
    c_stream.avail_in = half;
    assert_eq!(deflate(&mut c_stream, Z_FINISH), Z_STREAM_END);

    let compr_len: u32 = c_stream.next_out.offset_from(compr) as u32;
    assert_eq!(deflateEnd(&mut c_stream), Z_OK);

    let mut d_stream: z_stream = zeroed();
    assert_eq!(inflateInit(&mut d_stream), Z_OK);
    d_stream.next_in = compr;
    d_stream.avail_in = compr_len;
    d_stream.next_out = check;
    d_stream.avail_out = len;
    assert_eq!(inflate(&mut d_stream, Z_FINISH), Z_STREAM_END);
    assert_eq!(d_stream.total_out, len as _);
    assert!(from_raw_parts(uncompr, len as usize) == from_raw_parts(check, len as usize));
    assert_eq!(inflateEnd(&mut d_stream), Z_OK);

    assert!(compr_len < half + half / 2);

    free(uncompr as *mut c_void);
    free(compr as *mut c_void);
    free(check as *mut c_void);
}

#[test]
fn deflate_params_history_level9_down() {
    unsafe { deflate_params_history(9, Z_DEFAULT_STRATEGY, 6, Z_DEFAULT_STRATEGY) };
}

#[test]
fn deflate_params_history_level9_up() {
    unsafe { deflate_params_history(6, Z_DEFAULT_STRATEGY, 9, Z_DEFAULT_STRATEGY) };
}

/* Switching from a hashless strategy (Z_RLE/Z_HUFFMAN_ONLY) back to a hashing one
 * at the same level must also rebuild, since those strategies never insert. */
#[test]
fn deflate_params_history_rle() {
    unsafe { deflate_params_history(6, Z_RLE, 6, Z_DEFAULT_STRATEGY) };
}

#[test]
fn deflate_params_history_huffman() {
    unsafe { deflate_params_history(6, Z_HUFFMAN_ONLY, 6, Z_DEFAULT_STRATEGY) };
}

/* Level 0 fills the window buffer, which is larger than 2 * w_size for small windows. The next
 * matching level must refill from that position without reading past the buffer. */
unsafe fn deflate_params_from(window_bits: c_int, to_level: c_int) {
    let len: u32 = 128 * 1024;
    let compr_size: u32 = 2 * len;

    let uncompr = calloc(1, len as usize) as *mut u8;
    let compr = calloc(1, compr_size as usize) as *mut u8;
    let check = calloc(1, len as usize) as *mut u8;
    assert!(!uncompr.is_null() && !compr.is_null() && !check.is_null());

    fill_random(uncompr, len);

    let mut c_stream: z_stream = zeroed();
    assert_eq!(deflateInit2(&mut c_stream, 0, Z_DEFLATED, window_bits, 8, Z_DEFAULT_STRATEGY), Z_OK);

    /* A small output buffer keeps level 0 from copying straight through, so input fills the
     * window */
    c_stream.next_out = compr;
    c_stream.avail_out = 16;
    c_stream.next_in = uncompr;
    c_stream.avail_in = len;
    assert_eq!(deflate(&mut c_stream, Z_NO_FLUSH), Z_OK);

    /* Hold back the rest so the switch leaves level 0's data in the window */
    let remaining: u32 = c_stream.avail_in;
    c_stream.avail_in = 0;
    c_stream.avail_out = compr_size - c_stream.next_out.offset_from(compr) as u32;
    assert_eq!(deflateParams(&mut c_stream, to_level, Z_DEFAULT_STRATEGY), Z_OK);

    c_stream.avail_in = remaining;
    assert_eq!(deflate(&mut c_stream, Z_FINISH), Z_STREAM_END);

    let compr_len: u32 = c_stream.next_out.offset_from(compr) as u32;
    assert_eq!(deflateEnd(&mut c_stream), Z_OK);

    let mut d_stream: z_stream = zeroed();
    assert_eq!(inflateInit2(&mut d_stream, window_bits), Z_OK);
    d_stream.next_in = compr;
    d_stream.avail_in = compr_len;
    d_stream.next_out = check;
    d_stream.avail_out = len;
    assert_eq!(inflate(&mut d_stream, Z_FINISH), Z_STREAM_END);
    assert_eq!(d_stream.total_out, len as _);
    assert!(from_raw_parts(uncompr, len as usize) == from_raw_parts(check, len as usize));
    assert_eq!(inflateEnd(&mut d_stream), Z_OK);

    free(uncompr as *mut c_void);
    free(compr as *mut c_void);
    free(check as *mut c_void);
}

#[test]
fn deflate_params_from_stored() {
    for window_bits in 9..=15 {
        for level in [1, 2, 6, 9] {
            eprintln!("window bits {}, level {}", window_bits, level);
            unsafe { deflate_params_from(window_bits, level) };
        }
    }
}
