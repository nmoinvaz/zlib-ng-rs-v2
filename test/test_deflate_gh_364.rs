/* test_deflate_gh_364.rs - Test deflate() after switching compression levels */

use std::ffi::c_int;
use std::mem::zeroed;
use z::zconf::MAX_WBITS;
use z::zlib::*;

const LEVEL1_LEN: usize = 5;
const LEVEL9_LEN: usize = 3;

#[test]
fn gh_364() {
    unsafe {
        let mut strm: z_stream = zeroed();
        let plain: [u8; LEVEL1_LEN + LEVEL9_LEN] = [0; LEVEL1_LEN + LEVEL9_LEN];
        let mut compr: [u8; 1024] = [0; 1024];
        let mut uncompr: [u8; LEVEL1_LEN + LEVEL9_LEN] = [0; LEVEL1_LEN + LEVEL9_LEN];
        let compr_len: u32;
        let mut err: c_int;

        err = deflateInit2(&mut strm, 1, Z_DEFLATED, MAX_WBITS + 16, 8, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        strm.next_out = compr.as_mut_ptr();
        strm.avail_out = size_of_val(&compr) as u32;

        /* Only provide the output buffer to deflateParams(), it should not compress anything new */
        err = deflateParams(&mut strm, 1, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        strm.next_in = plain.as_ptr();
        strm.avail_in = LEVEL1_LEN as u32;
        err = deflate(&mut strm, Z_SYNC_FLUSH);
        assert_eq!(err, Z_OK);
        assert_eq!(strm.avail_in, 0);

        err = deflateParams(&mut strm, 9, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        strm.avail_in = LEVEL9_LEN as u32;
        err = deflate(&mut strm, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);
        assert_eq!(strm.avail_in, 0);
        compr_len = strm.total_out as u32;

        err = deflateEnd(&mut strm);
        assert_eq!(err, Z_OK);

        strm = zeroed();

        err = inflateInit2(&mut strm, MAX_WBITS + 16);
        assert_eq!(err, Z_OK);

        strm.next_in = compr.as_ptr();
        strm.avail_in = compr_len;
        strm.next_out = uncompr.as_mut_ptr();
        strm.avail_out = size_of_val(&uncompr) as u32;

        err = inflate(&mut strm, Z_NO_FLUSH);
        assert_eq!(err, Z_STREAM_END);
        assert_eq!(strm.total_out as usize, size_of_val(&plain));

        err = inflateEnd(&mut strm);
        assert_eq!(err, Z_OK);

        assert!(uncompr[..size_of_val(&plain)] == plain[..size_of_val(&plain)]);
    }
}

