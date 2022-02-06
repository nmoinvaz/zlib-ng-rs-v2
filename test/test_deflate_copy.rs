/* test_deflate_copy.rs - Test deflateCopy() with small buffers */

use crate::test_shared::*;
use std::ffi::c_int;
use std::mem::zeroed;
use z::deflate::deflate_state;
use z::zbuild::z_size_t;
use z::zlib::*;

#[test]
fn deflate_copy() {
    unsafe {
        let (mut c_stream, mut c_stream_copy): (z_stream, z_stream) = (zeroed(), zeroed());
        let mut compr: [u8; 128] = [0; 128];
        let compr_len: z_size_t = size_of_val(&compr) as _;
        let mut err: c_int;

        err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
        assert_eq!(err, Z_OK);

        c_stream.next_in = hello as _;
        c_stream.next_out = compr.as_mut_ptr();

        while c_stream.total_in != hello_len as _ && c_stream.total_out < compr_len as _ {
            c_stream.avail_in = 1; /* force small buffers */
            c_stream.avail_out = 1;
            err = deflate(&mut c_stream, Z_NO_FLUSH);
            assert_eq!(err, Z_OK);
        }

        /* Finish the stream, still forcing small buffers: */
        loop {
            c_stream.avail_out = 1;
            err = deflate(&mut c_stream, Z_FINISH);
            if err == Z_STREAM_END {
                break;
            }
            assert_eq!(err, Z_OK);
        }

        err = deflateCopy(&mut c_stream_copy, &mut c_stream);
        assert_eq!(err, Z_OK);

        assert_eq!((*(c_stream.state as *mut deflate_state)).status, (*(c_stream_copy.state as *mut deflate_state)).status);

        err = deflateEnd(&mut c_stream);
        assert_eq!(err, Z_OK);

        err = deflateEnd(&mut c_stream_copy);
        assert_eq!(err, Z_OK);
    }
}
