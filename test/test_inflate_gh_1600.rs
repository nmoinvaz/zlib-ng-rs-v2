/* test_inflate_gh_1600.rs - Test inflate() with Z_FINISH and no sliding window */

use std::ffi::c_int;
use std::mem::zeroed;
use z::zconf::MAX_WBITS;
use z::zlib::*;

/* Small git pack object followed by trailing data that is not part of the zlib stream */
static packobj: [u8; 46] = [
    0x78, 0x9c, 0x4b, 0xcc, 0xc9, 0xcf, 0x4b, 0x55, 0xc8, 0xcc, 0x53, 0x28, 0xc9, 0x48, 0x55, 0x48,
    0x49, 0x2c, 0xca, 0xe6, 0x02, 0x00, 0x3e, 0x03, 0x06, 0x34, 0xfa, 0xc1, 0x99, 0x06, 0xba, 0x9a,
    0x21, 0x81, 0xe9, 0xb1, 0xcd, 0xe3, 0xdc, 0xb3, 0x17, 0xf0, 0xb5, 0x2a, 0xcb, 0x31,
];
const PACKOBJ_STREAM_LEN: usize = 26;

static packobj_text: [u8; 19] = *b"alone in the dark\n\0";
const PACKOBJ_TEXT_LEN: usize = size_of_val(&packobj_text) - 1;

/* Inflate should not use a sliding window when it is given Z_FINISH */
unsafe fn inflate_finish(read_len: u32) {
    let mut strm: z_stream = zeroed();
    let mut uncompr: [u8; 1024] = [0; 1024];
    let mut err: c_int;

    err = inflateInit2(&mut strm, MAX_WBITS + 32);
    assert_eq!(err, Z_OK);

    strm.next_in = packobj.as_ptr();
    strm.avail_in = read_len;
    strm.next_out = uncompr.as_mut_ptr();
    strm.avail_out = size_of_val(&uncompr) as u32;

    err = inflate(&mut strm, Z_FINISH);
    if (read_len as usize) < PACKOBJ_STREAM_LEN {
        /* Not enough input to finish the stream */
        assert_eq!(err, Z_BUF_ERROR);
        assert_eq!(strm.avail_in, 0);

        strm.avail_in = size_of_val(&packobj) as u32 - read_len;
        err = inflate(&mut strm, Z_FINISH);
    }
    assert_eq!(err, Z_STREAM_END);
    assert_eq!(strm.avail_in as usize, size_of_val(&packobj) - PACKOBJ_STREAM_LEN);

    assert_eq!(strm.total_out as usize, PACKOBJ_TEXT_LEN);
    assert!(uncompr[..PACKOBJ_TEXT_LEN] == packobj_text[..PACKOBJ_TEXT_LEN]);

    err = inflateEnd(&mut strm);
    assert_eq!(err, Z_OK);
}

#[test]
fn gh_1600_no_window_check() {
    unsafe {
        inflate_finish(size_of_val(&packobj) as u32);
    }
}

/* Limit the first read so that inflate has to bail early in CHECK mode */
#[test]
fn gh_1600_no_window_no_check() {
    unsafe {
        inflate_finish((PACKOBJ_STREAM_LEN - 1) as u32);
    }
}

