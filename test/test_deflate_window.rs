/* test_deflate_window.rs - Test that deflate match distances fill but never exceed the window
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use std::ffi::{CStr, c_int};
use std::mem::zeroed;
use z::zlib::*;

const DATA_SIZE: usize = 64 * 1024;

fn next_rand(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
    *seed >> 16
}

/* Literal runs and repeats at distances up to the last byte of the window, so a distance past the
   window fails to decode */
fn gen_data(wsize: usize) -> Vec<u8> {
    let dists: [usize; 7] = [wsize - 1, wsize - 2, wsize - 130, wsize / 2, 1, 7, 33];
    let mut data: Vec<u8> = Vec::new();
    let mut seed: u32 = 1;

    while data.len() < DATA_SIZE {
        let run = 1 + next_rand(&mut seed) % 40;
        for _ in 0..run {
            data.push(next_rand(&mut seed) as u8);
        }
        let dist = dists[next_rand(&mut seed) as usize % dists.len()];
        let len = 3 + next_rand(&mut seed) % 120;
        if dist <= data.len() {
            for _ in 0..len {
                data.push(data[data.len() - dist]);
            }
        }
    }
    data.truncate(DATA_SIZE);
    data
}

/* Compress in 1000 byte pieces so the window buffer slides */
unsafe fn compress(data: &[u8], window_bits: c_int, level: c_int, strategy: c_int) -> Vec<u8> {
    let mut strm: z_stream = zeroed();
    let mut out: Vec<u8> = vec![0; data.len() * 2 + 1024];

    assert_eq!(deflateInit2(&mut strm, level, Z_DEFLATED, window_bits, 8, strategy), Z_OK);
    strm.next_out = out.as_mut_ptr();
    strm.avail_out = out.len() as u32;
    for piece in data.chunks(1000) {
        strm.next_in = piece.as_ptr();
        strm.avail_in = piece.len() as u32;
        assert_eq!(deflate(&mut strm, Z_NO_FLUSH), Z_OK);
        assert_eq!(strm.avail_in, 0);
    }
    assert_eq!(deflate(&mut strm, Z_FINISH), Z_STREAM_END);
    out.truncate(strm.total_out as usize);
    assert_eq!(deflateEnd(&mut strm), Z_OK);
    out
}

/* One output byte per call, so every match copies from a window of the declared size and a distance
   past it fails with Z_DATA_ERROR */
unsafe fn inflate_strict(compr: &[u8], window_bits: c_int, expected: &[u8]) {
    let mut strm: z_stream = zeroed();
    let mut out: Vec<u8> = vec![0; expected.len() + 1];

    assert_eq!(inflateInit2(&mut strm, window_bits), Z_OK);
    strm.next_in = compr.as_ptr();
    strm.avail_in = compr.len() as u32;
    let mut err: c_int = Z_OK;
    while err == Z_OK && strm.total_out as usize <= expected.len() {
        strm.next_out = out.as_mut_ptr().add(strm.total_out as usize);
        strm.avail_out = 1;
        err = inflate(&mut strm, Z_NO_FLUSH);
    }
    assert_eq!(err, Z_STREAM_END, "{:?}", if strm.msg.is_null() { c"" } else { CStr::from_ptr(strm.msg) });
    assert_eq!(strm.total_out as usize, expected.len());
    assert!(out[..expected.len()] == *expected);
    assert_eq!(inflateEnd(&mut strm), Z_OK);
}

#[test]
fn strict_roundtrip() {
    for window_bits in 9..16 {
        for level in 0..10 {
            for strategy in [Z_DEFAULT_STRATEGY, Z_FILTERED, Z_FIXED] {
                unsafe {
                    let data: Vec<u8> = gen_data(1 << window_bits);
                    let compr: Vec<u8> = compress(&data, window_bits, level, strategy);
                    inflate_strict(&compr, window_bits, &data);
                }
            }
        }
    }
}

/* Random bytes repeated one byte short of the window. Window bits 9 to 11 leave room for the
   lookahead past two windows in every build, so those matches must be found. */
#[test]
fn reach_last_byte() {
    for window_bits in 9..=11 {
        let dist: usize = (1 << window_bits) - 1;
        let mut data: Vec<u8> = vec![0; 2 * dist];
        let mut seed: u32 = 7;
        for i in 0..dist {
            data[i] = next_rand(&mut seed) as u8;
            data[i + dist] = data[i];
        }

        for level in [6, 9] {
            unsafe {
                let compr: Vec<u8> = compress(&data, window_bits, level, Z_DEFAULT_STRATEGY);
                assert!(compr.len() < dist + dist / 8, "window bits {}, level {}", window_bits, level);
                inflate_strict(&compr, window_bits, &data);
            }
        }
    }
}
