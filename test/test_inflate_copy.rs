/* test_inflate_copy.rs - Test copying inflate stream */

use std::ffi::c_int;
use std::mem::zeroed;
use z::zlib::*;

#[test]
fn copy_back_and_forth() {
    unsafe {
        let (mut d1_stream, mut d2_stream): (z_stream, z_stream) = (zeroed(), zeroed());
        let mut err: c_int;

        err = inflateInit2(&mut d1_stream, MAX_WBITS + 14);
        assert_eq!(err, Z_OK);
        err = inflateCopy(&mut d2_stream, &mut d1_stream);
        assert_eq!(err, Z_OK);
        err = inflateEnd(&mut d1_stream);
        assert_eq!(err, Z_OK);
        err = inflateCopy(&mut d1_stream, &mut d2_stream);
        assert_eq!(err, Z_OK);
        err = inflateEnd(&mut d1_stream);
        assert_eq!(err, Z_OK);
        err = inflateEnd(&mut d2_stream);
        assert_eq!(err, Z_OK);
    }
}
