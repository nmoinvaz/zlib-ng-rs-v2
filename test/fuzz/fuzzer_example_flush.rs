#![cfg_attr(feature = "lib_fuzzing_engine", no_main)]

#[cfg(not(feature = "lib_fuzzing_engine"))]
#[path = "standalone_fuzz_target_runner.rs"]
mod standalone_fuzz_target_runner;

use std::ffi::{c_int, c_uchar, c_uint};
use std::process::exit;
use std::ptr::null_mut;
use z::zbuild::{z_size_t, z_uintmax_t};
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

/* ===========================================================================
 * Test deflate() with full flush
 */
unsafe fn test_flush(compr: &mut [c_uchar], comprLen: &mut z_size_t) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;
    let len: c_uint = dataLen as c_uint;

    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = null_mut();

    err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    c_stream.next_in = data;
    c_stream.next_out = compr.as_mut_ptr();
    c_stream.avail_in = 3;
    c_stream.avail_out = *comprLen as c_uint;
    err = deflate(&mut c_stream, Z_FULL_FLUSH);
    CHECK_ERR!(err, "deflate flush 1");

    compr[3] = compr[3].wrapping_add(1); /* force an error in first compressed block */
    c_stream.avail_in = len - 3;

    err = deflate(&mut c_stream, Z_FINISH);
    if err != Z_STREAM_END {
        CHECK_ERR!(err, "deflate flush 2");
    }
    err = deflateEnd(&mut c_stream);
    CHECK_ERR!(err, "deflateEnd");

    *comprLen = c_stream.total_out as z_size_t;
}

/* ===========================================================================
 * Test inflateSync()
 */
unsafe fn test_sync(compr: &mut [c_uchar], uncompr: &mut [c_uchar]) {
    let mut err: c_int;
    let mut d_stream: z_stream = std::mem::zeroed(); /* decompression stream */

    d_stream.zalloc = zalloc;
    d_stream.zfree = zfree;
    d_stream.opaque = null_mut();

    d_stream.next_in = compr.as_ptr();
    d_stream.avail_in = 2; /* just read the zlib header */

    err = inflateInit(&mut d_stream);
    CHECK_ERR!(err, "inflateInit");

    d_stream.next_out = uncompr.as_mut_ptr();
    d_stream.avail_out = uncompr.len() as c_uint;

    err = inflate(&mut d_stream, Z_NO_FLUSH);
    CHECK_ERR!(err, "inflate");

    d_stream.avail_in = compr.len() as c_uint - 2; /* read all compressed data */
    err = inflateSync(&mut d_stream);              /* but skip the damaged part */
    CHECK_ERR!(err, "inflateSync");

    err = inflate(&mut d_stream, Z_FINISH);
    if err != Z_STREAM_END {
        eprintln!("inflate should report Z_STREAM_END");
        exit(1);
    }
    err = inflateEnd(&mut d_stream);
    CHECK_ERR!(err, "inflateEnd");
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn LLVMFuzzerTestOneInput(d: *const u8, size: usize) -> c_int {
    let mut comprLen: z_size_t = 100 + 2 * compressBound(size as z_uintmax_t) as z_size_t;
    let uncomprLen: z_size_t = size as z_size_t;

    /* Discard inputs larger than 1Mb. */
    static kMaxSize: usize = 1024 * 1024;

    // This test requires at least 3 bytes of input data.
    if size <= 3 || size > kMaxSize {
        return 0;
    }

    data = d;
    dataLen = size;
    let mut compr: Vec<c_uchar> = vec![0; comprLen as usize];
    let mut uncompr: Vec<c_uchar> = vec![0; uncomprLen as usize];

    test_flush(&mut compr, &mut comprLen);
    test_sync(&mut compr[..comprLen as usize], &mut uncompr);

    /* This function must return 0. */
    0
}

#[cfg(not(feature = "lib_fuzzing_engine"))]
fn main() {
    standalone_fuzz_target_runner::main();
}
