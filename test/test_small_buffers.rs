/* test_small_buffers.rs - Test deflate() and inflate() with small buffers */

use crate::test_shared::*;
use std::ffi::{CStr, c_char, c_int};
use std::mem::zeroed;
use z::zbuild::z_size_t;
use z::zlib::*;

unsafe extern "C" {
    fn strcpy(dst: *mut c_char, src: *const c_char) -> *mut c_char;
}

#[test]
fn deflate_small_buffers() {
    unsafe {
        let (mut c_stream, mut d_stream): (z_stream, z_stream) = (zeroed(), zeroed());
        let (mut compr, mut uncompr): ([u8; 128], [u8; 128]) = ([0; 128], [0; 128]);
        let (compr_len, uncompr_len): (z_size_t, z_size_t) = (size_of_val(&compr) as _, size_of_val(&uncompr) as _);
        let mut err: c_int;

        err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
        assert_eq!(err, Z_OK);

        c_stream.next_in  = hello as _;
        c_stream.next_out = compr.as_mut_ptr();

        while c_stream.total_in != hello_len as _ && c_stream.total_out < compr_len as _ {
            c_stream.avail_in = 1; /* force small buffers */
            c_stream.avail_out = 1;
            err = deflate(&mut c_stream, Z_NO_FLUSH);
            assert_eq!(err, Z_OK);
        }
        /* Finish the stream, still forcing small buffers */
        loop {
            c_stream.avail_out = 1;
            err = deflate(&mut c_stream, Z_FINISH);
            if err == Z_STREAM_END {
                break;
            }
            assert_eq!(err, Z_OK);
        }

        err = deflateEnd(&mut c_stream);
        assert_eq!(err, Z_OK);

        strcpy(uncompr.as_mut_ptr() as *mut c_char, c"garbage".as_ptr());

        d_stream.next_in = compr.as_ptr();
        d_stream.next_out = uncompr.as_mut_ptr();

        err = inflateInit(&mut d_stream);
        assert_eq!(err, Z_OK);

        while d_stream.total_out < uncompr_len as _ && d_stream.total_in < compr_len as _ {
            d_stream.avail_in = 1; /* force small buffers */
            d_stream.avail_out = 1;
            err = inflate(&mut d_stream, Z_NO_FLUSH);
            if err == Z_STREAM_END {
                break;
            }
            assert_eq!(err, Z_OK);
        }

        err = inflateEnd(&mut d_stream);
        assert_eq!(err, Z_OK);

        assert_eq!(CStr::from_ptr(uncompr.as_mut_ptr() as _), CStr::from_ptr(hello));
    }
}
