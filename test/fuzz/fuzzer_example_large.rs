#![cfg_attr(feature = "lib_fuzzing_engine", no_main)]

#[cfg(not(feature = "lib_fuzzing_engine"))]
#[path = "standalone_fuzz_target_runner.rs"]
mod standalone_fuzz_target_runner;

use std::ffi::{c_int, c_uchar, c_uint};
use std::process::exit;
use std::ptr::null_mut;
use z::zlib::*;

macro_rules! CHECK_ERR {
    ($err:expr, $msg:expr) => {
        if $err != Z_OK {
            eprintln!("{} error: {}", $msg, $err);
            exit(1);
        }
    };
}

static mut data: *const u8 = std::ptr::null();
static mut dataLen: usize = 0;
static zalloc: alloc_func = None;
static zfree: free_func = None;
static mut diff: c_uint = 0;

/* ===========================================================================
 * Test deflate() with large buffers and dynamic change of compression level
 */
unsafe fn test_large_deflate(compr: &mut [c_uchar], uncompr: &mut [c_uchar]) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;

    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = null_mut();

    err = deflateInit(&mut c_stream, Z_BEST_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    c_stream.next_out = compr.as_mut_ptr();
    c_stream.avail_out = compr.len() as c_uint;

    /* At this point, uncompr is still mostly zeroes, so it should compress
     * very well:
     */
    c_stream.next_in = uncompr.as_ptr();
    c_stream.avail_in = uncompr.len() as c_uint;
    err = deflate(&mut c_stream, Z_NO_FLUSH);
    CHECK_ERR!(err, "deflate large 1");
    if c_stream.avail_in != 0 {
        eprintln!("deflate not greedy");
        exit(1);
    }

    /* Feed in already compressed data and switch to no compression: */
    deflateParams(&mut c_stream, Z_NO_COMPRESSION, Z_DEFAULT_STRATEGY);
    c_stream.next_in = compr.as_ptr();
    diff = c_stream.next_out.offset_from(compr.as_ptr()) as c_uint;
    c_stream.avail_in = diff;
    err = deflate(&mut c_stream, Z_NO_FLUSH);
    CHECK_ERR!(err, "deflate large 2");

    /* Switch back to compressing mode: */
    deflateParams(&mut c_stream, Z_BEST_COMPRESSION, Z_FILTERED);
    c_stream.next_in = uncompr.as_ptr();
    c_stream.avail_in = uncompr.len() as c_uint;
    err = deflate(&mut c_stream, Z_NO_FLUSH);
    CHECK_ERR!(err, "deflate large 3");

    err = deflate(&mut c_stream, Z_FINISH);
    if err != Z_STREAM_END {
        eprintln!("deflate large should report Z_STREAM_END");
        exit(1);
    }
    err = deflateEnd(&mut c_stream);
    CHECK_ERR!(err, "deflateEnd");
}

/* ===========================================================================
 * Test inflate() with large buffers
 */
unsafe fn test_large_inflate(compr: &mut [c_uchar], uncompr: &mut [c_uchar]) {
    let mut err: c_int;
    let mut d_stream: z_stream = std::mem::zeroed(); /* decompression stream */

    d_stream.zalloc = zalloc;
    d_stream.zfree = zfree;
    d_stream.opaque = null_mut();

    d_stream.next_in = compr.as_ptr();
    d_stream.avail_in = compr.len() as c_uint;

    err = inflateInit(&mut d_stream);
    CHECK_ERR!(err, "inflateInit");

    loop {
        d_stream.next_out = uncompr.as_mut_ptr(); /* discard the output */
        d_stream.avail_out = uncompr.len() as c_uint;
        err = inflate(&mut d_stream, Z_NO_FLUSH);
        if err == Z_STREAM_END {
            break;
        }
        CHECK_ERR!(err, "large inflate");
    }

    err = inflateEnd(&mut d_stream);
    CHECK_ERR!(err, "inflateEnd");

    if d_stream.total_out as usize != 2 * uncompr.len() + diff as usize {
        eprintln!("bad large inflate: {}", d_stream.total_out);
        exit(1);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn LLVMFuzzerTestOneInput(d: *const u8, size: usize) -> c_int {
    let comprLen: usize = 100 + 3 * size;
    let uncomprLen: usize = comprLen;

    /* Discard inputs larger than 512Kb. */
    static kMaxSize: usize = 512 * 1024;

    if size < 1 || size > kMaxSize {
        return 0;
    }

    data = d;
    dataLen = size;
    let mut compr: Vec<c_uchar> = vec![0; comprLen];
    let mut uncompr: Vec<c_uchar> = vec![0; uncomprLen];

    test_large_deflate(&mut compr, &mut uncompr);
    test_large_inflate(&mut compr, &mut uncompr);

    /* This function must return 0. */
    0
}

#[cfg(not(feature = "lib_fuzzing_engine"))]
fn main() {
    standalone_fuzz_target_runner::main();
}
