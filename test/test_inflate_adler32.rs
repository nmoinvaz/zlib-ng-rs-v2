/* GH-1066 - inflate small amount of data and validate with adler32 checksum. */

use std::cmp::min;
use std::ffi::{c_uchar, c_uint};
use std::mem::zeroed;
use std::process::ExitCode;
use z::zlib::*;

const original: &[u8] = b"The quick brown fox jumped over the lazy dog";

static compressed: [c_uchar; 52] = [
    0x78, 0x9c, 0x0b, 0xc9, 0x48, 0x55, 0x28, 0x2c, 0xcd, 0x4c, 0xce, 0x56, 0x48,
    0x2a, 0xca, 0x2f, 0xcf, 0x53, 0x48, 0xcb, 0xaf, 0x50, 0xc8, 0x2a, 0xcd, 0x2d,
    0x48, 0x4d, 0x51, 0xc8, 0x2f, 0x4b, 0x2d, 0x52, 0x28, 0xc9, 0x48, 0x55, 0xc8,
    0x49, 0xac, 0xaa, 0x54, 0x48, 0xc9, 0x4f, 0x07, 0x00, 0x6b, 0x93, 0x10, 0x30,
];

fn main() -> ExitCode {
    let mut uncompressed: [c_uchar; 1024] = [0; 1024];

    unsafe {
        let mut strm: z_stream = zeroed();

        let mut ret = inflateInit2(&mut strm, 32 + MAX_WBITS);
        if ret != Z_OK {
            eprintln!("inflateInit2() failed with code {}", ret);
            return ExitCode::FAILURE;
        }

        strm.next_in = compressed.as_ptr();
        strm.avail_in = compressed.len() as c_uint;
        strm.next_out = uncompressed.as_mut_ptr();
        strm.avail_out = uncompressed.len() as c_uint;

        ret = inflate(&mut strm, Z_NO_FLUSH);
        if ret != Z_STREAM_END {
            eprintln!("inflate() failed with code {}", ret);
            return ExitCode::FAILURE;
        }

        ret = inflateEnd(&mut strm);
        if ret != Z_OK {
            eprintln!("inflateEnd() failed with code {}", ret);
            return ExitCode::FAILURE;
        }

        let len = min(strm.total_out as usize, original.len());
        if uncompressed[..len] != original[..len] {
            eprintln!("expected output does not match");
            return ExitCode::FAILURE;
        }
    }

    ExitCode::SUCCESS
}
