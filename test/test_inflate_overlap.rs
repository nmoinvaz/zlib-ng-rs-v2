/* test_inflate_overlap.rs - Test inflate of overlapped matches at distances near the chunk size */

use std::ffi::c_int;
use std::mem::zeroed;
use z::zconf::{MAX_MEM_LEVEL, MAX_WBITS};
use z::zlib::*;

const UNCOMPR_SIZE: usize = 64 * 1024;
const COMPR_SIZE: usize = UNCOMPR_SIZE + 1024;

/* Compress uncompr at level 9, decompress it, and compare */
unsafe fn roundtrip_verify(uncompr: &[u8]) {
    let mut compr: Vec<u8> = vec![0; COMPR_SIZE];
    let mut decompr: Vec<u8> = vec![0; UNCOMPR_SIZE];
    let mut compr_size: usize = COMPR_SIZE;
    let mut err: c_int;

    let mut c_stream: z_stream = zeroed();
    err = deflateInit2(&mut c_stream, Z_BEST_COMPRESSION, Z_DEFLATED, -MAX_WBITS,
        MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY);
    assert_eq!(err, Z_OK);
    c_stream.next_in = uncompr.as_ptr();
    c_stream.avail_in = UNCOMPR_SIZE as u32;
    c_stream.next_out = compr.as_mut_ptr();
    c_stream.avail_out = compr_size as u32;
    err = deflate(&mut c_stream, Z_FINISH);
    assert_eq!(err, Z_STREAM_END);
    compr_size = c_stream.total_out as usize;
    err = deflateEnd(&mut c_stream);
    assert_eq!(err, Z_OK);

    let mut d_stream: z_stream = zeroed();
    err = inflateInit2(&mut d_stream, -MAX_WBITS);
    assert_eq!(err, Z_OK);
    d_stream.next_in = compr.as_ptr();
    d_stream.avail_in = compr_size as u32;
    d_stream.next_out = decompr.as_mut_ptr();
    d_stream.avail_out = UNCOMPR_SIZE as u32;
    err = inflate(&mut d_stream, Z_FINISH);
    assert_eq!(err, Z_STREAM_END);
    assert_eq!(d_stream.total_out as usize, UNCOMPR_SIZE);
    err = inflateEnd(&mut d_stream);
    assert_eq!(err, Z_OK);

    assert!(*uncompr == decompr[..]);
}

/* Cover every distance around the 16, 32, and 64 byte chunk sizes and their doubles */
#[test]
fn inflate_overlap_roundtrip() {
    for period in 1..131 {
        let mut uncompr: Vec<u8> = vec![0; UNCOMPR_SIZE];

        for i in 0..period {
            uncompr[i] = (i * 37 + 11) as u8;
        }
        for i in period..UNCOMPR_SIZE {
            uncompr[i] = uncompr[i - period];
        }

        unsafe { roundtrip_verify(&uncompr) };
    }
}

/* Repeating 16-byte runs broken up by unique bytes keep every match under 35
   bytes, so no block decodes through the wide-copy fast loop variant */
#[test]
fn inflate_overlap_narrow_roundtrip() {
    let mut uncompr: Vec<u8> = vec![0; UNCOMPR_SIZE];

    for i in 0..UNCOMPR_SIZE {
        let pos = i % 24;
        if pos < 16 {
            uncompr[i] = (pos * 29 + 3) as u8;
        } else {
            uncompr[i] = ((i / 24) >> ((pos & 1) * 8)) as u8;
        }
    }

    unsafe { roundtrip_verify(&uncompr) };
}
