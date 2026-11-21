/* test_deflate_stored.rs - Test deflate_stored() with input lengths near the 32-bit limit */

use std::ffi::{c_int, c_void};
use std::mem::zeroed;
use std::ptr::write_bytes;
use z::zconf::MAX_WBITS;
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

/* With bytes still in the window, an avail_in close to 4 GiB made left + avail_in wrap around to a
 * length that fit in avail_out. That block was then taken to be all of the input, so Z_FINISH wrote
 * it as the last block and returned Z_STREAM_END with nearly all of the input never consumed.
 *
 * The case needs an input buffer of just under 4 GiB, so the test is opt-in: run gtest_zlib with
 * --include-ignored to include it. It is only built where usize can hold a length
 * that large, since a 32-bit target cannot allocate the buffer at all. */
#[cfg(target_pointer_width = "64")]
#[test]
#[ignore]
fn stored_avail_in_wrap() {
    unsafe {
        let big_len: usize = u32::MAX as usize;
        let buffered: u32 = 100;
        let mut strm: z_stream = zeroed();
        let mut out: [u8; 256] = [0; 256];
        let big: *mut u8;
        let mut err: c_int;

        big = malloc(big_len) as *mut u8;
        if big.is_null() {
            eprintln!("could not allocate a 4 GiB input buffer");
            return;
        }
        /* Only the start of the input is read before deflate() runs out of output space. */
        write_bytes(big, b'a', 1024 * 1024);

        err = deflateInit2(&mut strm, Z_NO_COMPRESSION, Z_DEFLATED, -MAX_WBITS, 8, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);
        if err != Z_OK {
            free(big as *mut c_void);
            return;
        }

        /* Leave a short run of input in the window. */
        strm.next_in = big;
        strm.avail_in = buffered;
        strm.next_out = out.as_mut_ptr();
        strm.avail_out = size_of_val(&out) as u32;
        assert_eq!(deflate(&mut strm, Z_NO_FLUSH), Z_OK);
        assert_eq!(strm.avail_in, 0);
        assert_eq!(strm.total_out, 0);

        /* left + avail_in wraps to buffered - 1, which is exactly what fits after the 5 header bytes. */
        strm.next_in = big.add(buffered as usize);
        strm.avail_in = big_len as u32;
        strm.next_out = out.as_mut_ptr();
        strm.avail_out = 5 + buffered - 1;
        err = deflate(&mut strm, Z_FINISH);
        assert_eq!(err, Z_OK);
        /* The block written is not the last one. */
        assert_eq!(out[0] & 1, 0);
        assert!(strm.avail_in < big_len as u32);

        assert_eq!(deflateEnd(&mut strm), Z_DATA_ERROR);
        free(big as *mut c_void);
    }
}
