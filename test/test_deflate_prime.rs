/* test_deflate_prime.rs - Test deflatePrime() wrapping gzip around deflate stream */

use crate::test_shared::*;
use std::ffi::{CStr, c_int};
use std::mem::zeroed;
use z::zbuild::z_size_t;
use z::zlib::*;

#[test]
fn deflate_prime() {
    unsafe {
        let (mut c_stream, mut d_stream): (z_stream, z_stream) = (zeroed(), zeroed());
        let (mut compr, mut uncompr): ([u8; 128], [u8; 128]) = ([0; 128], [0; 128]);
        let (compr_len, uncompr_len): (z_size_t, z_size_t) = (size_of_val(&compr) as _, size_of_val(&uncompr) as _);
        let crc: u32;
        let mut err: c_int;

        /* Raw deflate windowBits is -15 */
        err = deflateInit2(&mut c_stream, Z_DEFAULT_COMPRESSION, Z_DEFLATED, -MAX_WBITS, 8, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        /* Gzip magic number */
        err = deflatePrime(&mut c_stream, 16, 0x8b1f);
        assert_eq!(err, Z_OK);
        /* Gzip compression method (deflate) */
        err = deflatePrime(&mut c_stream, 8, 0x08);
        assert_eq!(err, Z_OK);
        /* Gzip flags (one byte, using two odd bit calls) */
        err = deflatePrime(&mut c_stream, 3, 0x0);
        assert_eq!(err, Z_OK);
        err = deflatePrime(&mut c_stream, 5, 0x0);
        assert_eq!(err, Z_OK);
        /* Gzip modified time */
        err = deflatePrime(&mut c_stream, 32, 0x0);
        assert_eq!(err, Z_OK);
        /* Gzip extra flags */
        err = deflatePrime(&mut c_stream, 8, 0x0);
        assert_eq!(err, Z_OK);
        /* Gzip operating system */
        err = deflatePrime(&mut c_stream, 8, 255);
        assert_eq!(err, Z_OK);

        c_stream.next_in = hello as _;
        c_stream.avail_in = hello_len as _;
        c_stream.next_out = compr.as_mut_ptr();
        c_stream.avail_out = compr_len as _;

        err = deflate(&mut c_stream, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);

        /* Gzip uncompressed data crc32 */
        crc = crc32(0, hello as *const u8, hello_len as _) as u32;
        err = deflatePrime(&mut c_stream, 32, crc as c_int);
        assert_eq!(err, Z_OK);
        /* Gzip uncompressed data length */
        err = deflatePrime(&mut c_stream, 32, hello_len as _);
        assert_eq!(err, Z_OK);

        err = deflateEnd(&mut c_stream);
        assert_eq!(err, Z_OK);

        d_stream.next_in = compr.as_ptr();
        d_stream.avail_in = c_stream.total_out as _;
        d_stream.next_out = uncompr.as_mut_ptr();
        d_stream.avail_out = uncompr_len as _;
        d_stream.total_in = 0;
        d_stream.total_out = 0;

        /* Inflate with gzip header */
        err = inflateInit2(&mut d_stream, MAX_WBITS + 32);
        assert_eq!(err, Z_OK);

        err = inflate(&mut d_stream, Z_FINISH);
        assert_eq!(err, Z_BUF_ERROR);

        err = inflateEnd(&mut d_stream);
        assert_eq!(err, Z_OK);

        assert_eq!(CStr::from_ptr(uncompr.as_mut_ptr() as _), CStr::from_ptr(hello));
    }
}
