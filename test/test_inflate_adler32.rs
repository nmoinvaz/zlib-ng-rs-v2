/* GH-1066 - inflate small amount of data and validate with adler32 checksum. */

use std::ffi::c_int;
use std::mem::zeroed;
use std::cmp::min;
use z::zlib::*;

const original: &[u8] = b"The quick brown fox jumped over the lazy dog";

static compressed: [u8; 52] = [
    0x78, 0x9c, 0x0b, 0xc9, 0x48, 0x55, 0x28, 0x2c, 0xcd, 0x4c, 0xce, 0x56, 0x48,
    0x2a, 0xca, 0x2f, 0xcf, 0x53, 0x48, 0xcb, 0xaf, 0x50, 0xc8, 0x2a, 0xcd, 0x2d,
    0x48, 0x4d, 0x51, 0xc8, 0x2f, 0x4b, 0x2d, 0x52, 0x28, 0xc9, 0x48, 0x55, 0xc8,
    0x49, 0xac, 0xaa, 0x54, 0x48, 0xc9, 0x4f, 0x07, 0x00, 0x6b, 0x93, 0x10, 0x30,
];

#[test]
fn inflate_adler32() {
    unsafe {
        let mut uncompressed: [u8; 1024] = [0; 1024];
        let mut strm: z_stream = zeroed();

        let mut err: c_int = inflateInit2(&mut strm, 32 + MAX_WBITS);
        assert_eq!(err, Z_OK);

        strm.next_in = compressed.as_ptr();
        strm.avail_in = size_of_val(&compressed) as _;
        strm.next_out = uncompressed.as_mut_ptr();
        strm.avail_out = size_of_val(&uncompressed) as _;

        err = inflate(&mut strm, Z_NO_FLUSH);
        assert_eq!(err, Z_STREAM_END);

        assert_eq!(strm.adler, 0x6b931030);

        err = inflateEnd(&mut strm);
        assert_eq!(err, Z_OK);

        let len: usize = min(strm.total_out as usize, original.len());
        assert!(uncompressed[..len] == original[..len]);
    }
}
