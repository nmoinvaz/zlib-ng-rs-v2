/* test_inflate_sync.rs - Test inflateSync using full flush deflate and corrupted data */

use crate::test_shared::*;
use std::ffi::c_int;
use std::mem::zeroed;
use z::zbuild::z_size_t;
use z::zlib::*;

#[test]
fn inflate_sync() {
    unsafe {
        let (mut c_stream, mut d_stream): (z_stream, z_stream) = (zeroed(), zeroed());
        let (mut compr, mut uncompr): ([u8; 128], [u8; 128]) = ([0; 128], [0; 128]);
        let (mut compr_len, uncompr_len): (z_size_t, z_size_t) = (size_of_val(&compr) as _, size_of_val(&uncompr) as _);
        let mut err: c_int;

        c_stream = zeroed();

        /* build compressed stream with full flush */
        err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
        assert_eq!(err, Z_OK);

        c_stream.next_in  = hello as _;
        c_stream.next_out = compr.as_mut_ptr();
        c_stream.avail_in = 3;
        c_stream.avail_out = compr_len as _;

        err = deflate(&mut c_stream, Z_FULL_FLUSH);
        assert_eq!(err, Z_OK);

        /* force an error in first compressed block */
        compr[3] = compr[3].wrapping_add(1);
        c_stream.avail_in = hello_len as u32 - 3;

        err = deflate(&mut c_stream, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);

        err = deflateEnd(&mut c_stream);
        assert_eq!(err, Z_OK);

        compr_len = c_stream.total_out as _;

        d_stream = zeroed();
        /* just read the zlib header */
        d_stream.next_in = compr.as_ptr();
        d_stream.avail_in = 2;

        err = inflateInit(&mut d_stream);
        assert_eq!(err, Z_OK);

        d_stream.next_out = uncompr.as_mut_ptr();
        d_stream.avail_out = uncompr_len as _;

        err = inflate(&mut d_stream, Z_NO_FLUSH);
        assert_eq!(err, Z_OK);

        /* read all compressed data, but skip damaged part */
        d_stream.avail_in = compr_len as u32 - 2;
        err = inflateSync(&mut d_stream);
        assert_eq!(err, Z_OK);

        err = inflate(&mut d_stream, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);

        err = inflateEnd(&mut d_stream);
        assert_eq!(err, Z_OK);
    }
}
