/* test_deflate_pending.rs - Test deflatePending() with small buffers */

use crate::test_shared::*;
use std::ffi::{c_int, c_uint, c_void};
use std::mem::zeroed;
use z::zbuild::z_size_t;
use z::zlib::*;

unsafe extern "C" {
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

#[test]
fn deflate_pending() {
    unsafe {
        let mut c_stream: z_stream = zeroed();
        let mut compr: [u8; 128] = [0; 128];
        let compr_len: z_size_t = size_of_val(&compr) as _;
        let bits: *mut c_int;
        let ped: *mut c_uint;
        let mut err: c_int;

        bits = calloc(256, 1) as *mut c_int;
        assert!(!bits.is_null());
        ped = calloc(256, 1) as *mut c_uint;
        assert!(!ped.is_null());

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

        err = deflatePending(&mut c_stream, ped, bits);
        assert_eq!(err, Z_OK);

        assert!(*bits >= 0);
        assert!(*bits <= 7);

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

        free(bits as *mut c_void);
        free(ped as *mut c_void);
    }
}
