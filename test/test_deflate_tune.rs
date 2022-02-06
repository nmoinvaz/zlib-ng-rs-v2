/* test_deflate_tune.rs - Test deflateTune() with small buffers */

use crate::test_shared::*;
use std::ffi::c_int;
use std::mem::zeroed;
use z::zbuild::z_size_t;
use z::zlib::*;

#[test]
fn deflate_tune() {
    unsafe {
        let mut c_stream: z_stream = zeroed();
        let mut compr: [u8; 128] = [0; 128];
        let compr_len: z_size_t = size_of_val(&compr) as _;
        let mut err: c_int;
        let good_length: c_int = 3;
        let max_lazy: c_int = 5;
        let nice_length: c_int = 18;
        let max_chain: c_int = 6;

        err = deflateInit(&mut c_stream, Z_BEST_COMPRESSION);
        assert_eq!(err, Z_OK);

        err = deflateTune(&mut c_stream, good_length, max_lazy, nice_length, max_chain);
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

        err = deflateEnd(&mut c_stream);
        assert_eq!(err, Z_OK);
    }
}
