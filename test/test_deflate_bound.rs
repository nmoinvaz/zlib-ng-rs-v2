/* test_deflate_bound.rs - Test deflateBound() with small buffers */

use std::ffi::{c_int, c_void};
use std::mem::zeroed;
use std::ptr::null_mut;
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

const MAX_LENGTH: usize = 32;

struct deflate_bound_test {
    level: i32,
    window_size: i32,
    mem_level: i32,
}

static tests: &[deflate_bound_test] = &[
    deflate_bound_test { level: 0, window_size: MAX_WBITS + 16, mem_level: 1 },
    deflate_bound_test { level: Z_BEST_SPEED, window_size: MAX_WBITS, mem_level: MAX_MEM_LEVEL },
    deflate_bound_test { level: Z_BEST_COMPRESSION, window_size: MAX_WBITS, mem_level: MAX_MEM_LEVEL },
];

unsafe fn estimate(param: &deflate_bound_test) {
    let mut c_stream: z_stream;
    let mut estimate_len: c_int;
    let uncompressed: *mut u8;
    let mut out_buf: *mut u8 = null_mut();
    let mut err: c_int;

    uncompressed = malloc(MAX_LENGTH) as *mut u8;
    assert!(!uncompressed.is_null());
    uncompressed.write_bytes(b'a', MAX_LENGTH);

    for i in 0..MAX_LENGTH {
        c_stream = zeroed();

        c_stream.avail_in = i as u32;
        c_stream.next_in = uncompressed;
        c_stream.avail_out = 0;
        c_stream.next_out = out_buf;

        err = deflateInit2(&mut c_stream, param.level, Z_DEFLATED,
            param.window_size, param.mem_level, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        /* calculate actual output length and update structure */
        estimate_len = deflateBound(&mut c_stream, i as _) as c_int;
        out_buf = malloc(estimate_len as usize) as *mut u8;

        if !out_buf.is_null() {
            /* update zlib configuration */
            c_stream.avail_out = estimate_len as u32;
            c_stream.next_out = out_buf;

            /* do the compression */
            err = deflate(&mut c_stream, Z_FINISH);
            assert_eq!(err, Z_STREAM_END,
                "level: {}\nwindow_size: {}\nmem_level: {}\nlength: {}",
                param.level, param.window_size, param.mem_level, i);

            free(out_buf as *mut c_void);
        }

        err = deflateEnd(&mut c_stream);
        assert_eq!(err, Z_OK);
    }

    free(uncompressed as *mut c_void);
}

#[test]
fn deflate_bound_variant_estimate() {
    for param in tests {
        unsafe { estimate(param) };
    }
}
