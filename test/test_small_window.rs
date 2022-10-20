/* test_small_window.rs - Test deflate() and inflate() with a small window and a preset dictionary */

use std::ffi::{c_int, c_uint};
use std::mem::zeroed;
use z::zlib::*;

#[test]
fn small_window_basic() {
    unsafe {
        let mut stream: z_stream;
        let mut err: c_int;
        let mut plain: [u8; 128] = [0; 128];
        let dictionary1: [u8; (1 << 9) - 128 / 2];
        let mut compr: [u8; 128] = [0; 128];
        let compr_len: c_uint;
        let mut plain_again: [u8; 128] = [0; 128];

        stream = zeroed();
        err = deflateInit2(&mut stream, Z_BEST_COMPRESSION, Z_DEFLATED, -9, 8, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        /* Use a large dictionary that is loaded in two parts */
        dictionary1 = [b'a'; (1 << 9) - 128 / 2];
        err = deflateSetDictionary(&mut stream, dictionary1.as_ptr(), dictionary1.len() as c_uint);
        assert_eq!(err, Z_OK);
        for i in 0..plain.len() {
            plain[i] = i as u8;
        }
        err = deflateSetDictionary(&mut stream, plain.as_ptr(), plain.len() as c_uint);
        assert_eq!(err, Z_OK);

        stream.next_in = plain.as_ptr();
        stream.avail_in = plain.len() as u32;
        stream.next_out = compr.as_mut_ptr();
        stream.avail_out = compr.len() as u32;
        err = deflate(&mut stream, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);
        compr_len = compr.len() as c_uint - stream.avail_out;

        err = deflateEnd(&mut stream);
        assert_eq!(err, Z_OK);

        stream = zeroed();
        err = inflateInit2(&mut stream, -9);
        assert_eq!(err, Z_OK);

        err = inflateSetDictionary(&mut stream, dictionary1.as_ptr(), dictionary1.len() as c_uint);
        assert_eq!(err, Z_OK);
        err = inflateSetDictionary(&mut stream, plain.as_ptr(), plain.len() as c_uint);
        assert_eq!(err, Z_OK);

        stream.next_in = compr.as_ptr();
        stream.avail_in = compr_len;
        stream.next_out = plain_again.as_mut_ptr();
        stream.avail_out = plain_again.len() as c_uint;

        err = inflate(&mut stream, Z_NO_FLUSH);
        assert_eq!(err, Z_STREAM_END);

        err = inflateEnd(&mut stream);
        assert_eq!(err, Z_OK);

        assert!(plain_again == plain);
    }
}
