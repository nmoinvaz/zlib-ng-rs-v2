/* test_raw.rs - Test raw streams. */

use std::ffi::{c_int, c_uint};
use std::mem::zeroed;
use z::zlib::*;

#[test]
fn raw_basic() {
    unsafe {
        let mut stream: z_stream;
        let mut err: c_int;
        let mut plain: [u8; 512] = [0; 512];
        let mut compr: [u8; 512] = [0; 512];
        let compr_len: c_uint;
        let mut plain_again: [u8; 512] = [0; 512];

        stream = zeroed();
        err = deflateInit2(&mut stream, Z_BEST_SPEED, Z_DEFLATED, -15, 8, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        for i in 0..plain.len() {
            plain[i] = i as u8;
        }
        stream.adler = 0x12345678;
        stream.next_in = plain.as_ptr();
        stream.avail_in = plain.len() as u32;
        stream.next_out = compr.as_mut_ptr();
        stream.avail_out = compr.len() as u32;
        err = deflate(&mut stream, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);
        assert_eq!(stream.adler, 0x12345678);
        compr_len = compr.len() as c_uint - stream.avail_out;

        err = deflateEnd(&mut stream);
        assert_eq!(err, Z_OK);

        stream = zeroed();
        err = inflateInit2(&mut stream, -MAX_WBITS);
        assert_eq!(err, Z_OK);

        stream.adler = 0x87654321;
        stream.next_in = compr.as_ptr();
        stream.avail_in = compr_len;
        stream.next_out = plain_again.as_mut_ptr();
        stream.avail_out = plain_again.len() as c_uint;

        err = inflate(&mut stream, Z_NO_FLUSH);
        assert_eq!(err, Z_STREAM_END);
        assert_eq!(stream.adler, 0x87654321);

        err = inflateEnd(&mut stream);
        assert_eq!(err, Z_OK);

        assert!(plain_again == plain);
    }
}

/* A raw stream that exactly fills the output buffer finishes in that call. */
#[test]
fn raw_finish_exact_capacity() {
    unsafe {
        static strategies: [c_int; 5] = [Z_DEFAULT_STRATEGY, Z_FILTERED, Z_HUFFMAN_ONLY, Z_RLE, Z_FIXED];
        let mut plain: [u8; 5000] = [0; 5000];
        let mut expected: [u8; 6000] = [0; 6000];
        let mut compr: [u8; 6000] = [0; 6000];
        let mut seed: u32 = 11;
        let mut i: usize;
        let (mut level, mut err): (c_int, c_int);

        i = 0;
        while i < size_of_val(&plain) {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            plain[i] = if i % 7 < 4 && i >= 16 { plain[i - 1 - (seed >> 28) as usize] } else { (b'a' as u32 + (seed >> 16) % 6) as u8 };
            i += 1;
        }

        for s in 0..strategies.len() {
            level = 0;
            while level <= 9 {
                let mut strm: z_stream = zeroed();
                let expected_len: u32;

                err = deflateInit2(&mut strm, level, Z_DEFLATED, -MAX_WBITS, 8, strategies[s]);
                assert_eq!(err, Z_OK);
                strm.next_in = plain.as_ptr();
                strm.avail_in = size_of_val(&plain) as u32;
                strm.next_out = expected.as_mut_ptr();
                strm.avail_out = size_of_val(&expected) as u32;
                err = deflate(&mut strm, Z_FINISH);
                assert_eq!(err, Z_STREAM_END);
                expected_len = size_of_val(&expected) as u32 - strm.avail_out;
                err = deflateEnd(&mut strm);
                assert_eq!(err, Z_OK);

                strm = zeroed();
                err = deflateInit2(&mut strm, level, Z_DEFLATED, -MAX_WBITS, 8, strategies[s]);
                assert_eq!(err, Z_OK);
                strm.next_in = plain.as_ptr();
                strm.avail_in = size_of_val(&plain) as u32;
                strm.next_out = compr.as_mut_ptr();
                strm.avail_out = expected_len;
                err = deflate(&mut strm, Z_FINISH);
                assert_eq!(err, Z_STREAM_END, "strategy {} level {}", strategies[s], level);
                assert_eq!(strm.avail_in, 0);
                assert_eq!(strm.avail_out, 0);
                assert!(compr[..expected_len as usize] == expected[..expected_len as usize]);
                err = deflateEnd(&mut strm);
                assert_eq!(err, Z_OK);
                level += 1;
            }
        }
    }
}
