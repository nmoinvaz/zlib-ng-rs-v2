/* test_deflate_dict.rs - Test deflateGetDictionary() with small buffers */

use crate::test_shared::*;
use std::ffi::{c_int, c_void};
use std::mem::zeroed;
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
