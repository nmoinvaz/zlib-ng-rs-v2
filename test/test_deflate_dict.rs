/* test_deflate_dict.rs - Test deflateGetDictionary() with small buffers */

use crate::test_shared::*;
use std::ffi::{c_int, c_void};
use std::mem::zeroed;
use z::zconf::MAX_WBITS;
use z::zlib::*;

unsafe extern "C" {
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

#[test]
fn deflate_dictionary() {
    unsafe {
        let mut c_stream: z_stream = zeroed();
        let mut compr: [u8; 128] = [0; 128];
        let compr_len: u32 = size_of_val(&compr) as _;
        let dict_new: *mut u8;
        let dict_len: *mut u32;
        let mut err: c_int;

        err = deflateInit(&mut c_stream, Z_BEST_COMPRESSION);
        assert_eq!(err, Z_OK);

        c_stream.next_out = compr.as_mut_ptr();
        c_stream.avail_out = compr_len;

        c_stream.next_in = hello as _;
        c_stream.avail_in = hello_len as _;

        err = deflate(&mut c_stream, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);

        dict_new = calloc(256, 1) as *mut u8;
        assert!(!dict_new.is_null());
        dict_len = calloc(4, 1) as *mut u32;
        assert!(!dict_len.is_null());

        err = deflateGetDictionary(&mut c_stream, dict_new, dict_len);
        assert_eq!(err, Z_OK);

        err = deflateEnd(&mut c_stream);
        assert_eq!(err, Z_OK);

        free(dict_new as *mut c_void);
        free(dict_len as *mut c_void);
    }
}

/* A raw stream accepts a dictionary only on a block boundary. */
#[test]
fn set_dictionary_raw_mid_block() {
    unsafe {
        static dict: &[u8; 37] = b"0123456789abcdefghijklmnopqrstuvwxyz\0";
        let (mut plain, mut compr): ([u8; 200], [u8; 512]) = ([0; 200], [0; 512]);
        let mut err: c_int;

        for i in 0..plain.len() {
            plain[i] = (b'a' as usize + (i * 7) % 11) as u8;
        }

        for level in 0..=9 {
            let mut strm: z_stream = zeroed();

            err = deflateInit2(&mut strm, level, Z_DEFLATED, -MAX_WBITS, 8, Z_DEFAULT_STRATEGY);
            assert_eq!(err, Z_OK);

            err = deflateSetDictionary(&mut strm, dict.as_ptr(), dict.len() as u32);
            assert_eq!(err, Z_OK, "level {} before any input", level);

            strm.next_in = plain.as_ptr();
            strm.avail_in = size_of_val(&plain) as u32;
            strm.next_out = compr.as_mut_ptr();
            strm.avail_out = size_of_val(&compr) as u32;
            err = deflate(&mut strm, Z_NO_FLUSH);
            assert_eq!(err, Z_OK);

            /* DFLTCC compresses level 1 in hardware and leaves the block state untouched. */
            #[cfg(feature = "s390_dfltcc_deflate")]
            if level == 1 {
                deflateEnd(&mut strm);
                continue;
            }
            err = deflateSetDictionary(&mut strm, dict.as_ptr(), dict.len() as u32);
            assert_eq!(err, Z_STREAM_ERROR, "level {} in the middle of a block", level);

            /* The stream is abandoned unfinished, so deflateEnd() reports Z_DATA_ERROR. */
            deflateEnd(&mut strm);
        }
    }
}
