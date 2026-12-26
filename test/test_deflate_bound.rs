/* test_deflate_bound.rs - Test deflateBound() with small buffers */

use crate::test_shared::*;
use std::ffi::{c_int, c_void};
use std::mem::zeroed;
use std::ptr::null_mut;
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

#[test]
fn deflate_bound() {
    unsafe {
        let mut c_stream: z_stream = zeroed();
        let estimate_len: c_int;
        let mut out_buf: *mut u8 = null_mut();
        let mut err: c_int;

        c_stream.avail_in = hello_len as u32;
        c_stream.next_in = hello as _;
        c_stream.avail_out = 0;
        c_stream.next_out = out_buf;

        err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
        assert_eq!(err, Z_OK);

        /* calculate actual output length and update structure */
        estimate_len = deflateBound(&mut c_stream, hello_len as _) as c_int;
        out_buf = malloc(estimate_len as usize) as _;

        if !out_buf.is_null() {
            /* update zlib configuration */
            c_stream.avail_out = estimate_len as u32;
            c_stream.next_out = out_buf;

            /* do the compression */
            err = deflate(&mut c_stream, Z_FINISH);
            assert_eq!(err, Z_STREAM_END);
        }

        err = deflateEnd(&mut c_stream);
        assert_eq!(err, Z_OK);

        free(out_buf as *mut c_void);
    }
}
