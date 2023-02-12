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
