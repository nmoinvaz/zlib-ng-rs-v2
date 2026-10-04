/* test_deflate_gh_361.rs - Test deflate_medium() with overlapping matches */

use std::ffi::c_int;
use std::mem::zeroed;
use z::zconf::MAX_WBITS;
use z::zlib::*;

/* Excerpt of hexdump output that triggered the match[2] assertion in longest_match() */
static hexdump: [u8; 275] = *b".....-.u..|u....-...!..A.#?)9.._B..F..|\n00000650  fa 13 88 89 2c 1f 81 0f  e4 e9 ce 39 a0 87 2e 2e  |....,......9....|\n00000660  a5 0c 08 9c ec fc 88 6d  16 02 0a a0 3d fc 36 29  |.......m....=.6)|\n00000670  8d f5 c3 ba 1d 07 f4 78  e1 a0 41 f9 89 15 a5 69  |.......x..A....\0";
const HEXDUMP_LEN: usize = size_of_val(&hexdump) - 1;

#[test]
fn gh_361() {
    unsafe {
        let mut strm: z_stream = zeroed();
        let mut compr: [u8; 1024] = [0; 1024];
        let mut uncompr: [u8; HEXDUMP_LEN] = [0; HEXDUMP_LEN];
        let compr_len: u32;
        let mut err: c_int;

        err = deflateInit2(&mut strm, 4, Z_DEFLATED, MAX_WBITS + 16, 8, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        strm.next_in = hexdump.as_ptr();
        strm.avail_in = HEXDUMP_LEN as u32;
        strm.next_out = compr.as_mut_ptr();
        strm.avail_out = size_of_val(&compr) as u32;

        err = deflate(&mut strm, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);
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
        assert_eq!(strm.total_out as usize, HEXDUMP_LEN);

        err = inflateEnd(&mut strm);
        assert_eq!(err, Z_OK);

        assert!(uncompr[..HEXDUMP_LEN] == hexdump[..HEXDUMP_LEN]);
    }
}

