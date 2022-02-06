/* test_large_buffers.rs - Test deflate() and inflate() with large buffers */

use std::ffi::{c_int, c_uint, c_void};
use std::mem::zeroed;
use z::zlib::*;

#[cfg(any(windows, target_os = "emscripten"))]
type time_t = i64;
#[cfg(not(any(windows, target_os = "emscripten")))]
type time_t = std::ffi::c_long;

unsafe extern "C" {
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
    fn rand() -> c_int;
    fn srand(seed: c_uint);
    #[cfg_attr(windows, link_name = "_time64")]
    fn time(tloc: *mut time_t) -> time_t;
}

const COMPR_BUFFER_SIZE: u32 = 48 * 1024;
const UNCOMPR_BUFFER_SIZE: u32 = 32 * 1024;
const UNCOMPR_RAND_SIZE: u32 = 8 * 1024;

#[test]
fn deflate_large_buffers() {
    unsafe {
        let (mut c_stream, mut d_stream): (z_stream, z_stream) = (zeroed(), zeroed());
        let (compr, uncompr): (*mut u8, *mut u8);
        let (compr_len, uncompr_len): (u32, u32);
        let mut now: time_t = 0;
        let mut err: c_int;

        compr = calloc(1, COMPR_BUFFER_SIZE as usize) as *mut u8;
        assert!(!compr.is_null());
        uncompr = calloc(1, UNCOMPR_BUFFER_SIZE as usize) as *mut u8;
        assert!(!uncompr.is_null());

        compr_len = COMPR_BUFFER_SIZE;
        uncompr_len = UNCOMPR_BUFFER_SIZE;

        srand(time(&mut now) as c_uint);
        for i in 0..UNCOMPR_RAND_SIZE as usize {
            *uncompr.add(i) = (rand() % 256) as u8;
        }

        err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
        assert_eq!(err, Z_OK);

        c_stream.next_out = compr;
        c_stream.avail_out = compr_len;
        c_stream.next_in = uncompr;
        c_stream.avail_in = uncompr_len;

        err = deflate(&mut c_stream, Z_NO_FLUSH);
        assert_eq!(err, Z_OK);
        assert_eq!(c_stream.avail_in, 0);

        err = deflate(&mut c_stream, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);

        err = deflateEnd(&mut c_stream);
        assert_eq!(err, Z_OK);

        d_stream.next_in = compr;
        d_stream.avail_in = compr_len;
        d_stream.next_out = uncompr;

        err = inflateInit(&mut d_stream);
        assert_eq!(err, Z_OK);

        loop {
            d_stream.next_out = uncompr; /* discard the output */
            d_stream.avail_out = uncompr_len;
            err = inflate(&mut d_stream, Z_NO_FLUSH);
            if err == Z_STREAM_END {
                break;
            }
            assert_eq!(err, Z_OK);
        }

        err = inflateEnd(&mut d_stream);
        assert_eq!(err, Z_OK);

        assert_eq!(d_stream.total_out, uncompr_len as _);

        free(compr as *mut c_void);
        free(uncompr as *mut c_void);
    }
}
