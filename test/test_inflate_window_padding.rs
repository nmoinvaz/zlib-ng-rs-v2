/* test_inflate_window_padding.rs - Test that the window's read-ahead padding is readable
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use std::ffi::c_int;
use std::mem::zeroed;
use z::inflate::inflate_state;
use z::zconf::MAX_WBITS;
use z::zlib::*;

/* When the chunked copies read the last bytes of the window they load whole vector
   registers, so the read runs up to 64 bytes past the window contents. alloc_inflate()
   keeps that read-ahead padding at the end of the window buffer. Check that the padding
   lives inside the window buffer. */
#[test]
fn window_read_ahead_padding() {
    unsafe {
        let mut strm: z_stream = zeroed();
        let window_bytes: u32 = 1 << MAX_WBITS;
        let mut err: c_int;

        err = inflateInit2(&mut strm, MAX_WBITS);
        assert_eq!(err, Z_OK);

        let state = strm.state as *mut inflate_state;
        assert!(!(*state).window.data().is_null());

        assert!((*state).window.size() >= window_bytes + 64);

        err = inflateEnd(&mut strm);
        assert_eq!(err, Z_OK);
    }
}
