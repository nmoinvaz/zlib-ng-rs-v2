#![cfg_attr(feature = "lib_fuzzing_engine", no_main)]

#[cfg(not(feature = "lib_fuzzing_engine"))]
#[path = "standalone_fuzz_target_runner.rs"]
mod standalone_fuzz_target_runner;

use std::ffi::{c_int, c_uchar};
use std::process::exit;
use std::ptr::null_mut;
use std::slice::from_raw_parts;
use z::zbuild::z_uintmax_t;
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
 * Test deflate() with small buffers
 */
unsafe fn test_deflate(compr: &mut [c_uchar]) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;
    let len: usize = dataLen;

    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = null_mut();

    err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    c_stream.next_in = data;
    c_stream.next_out = compr.as_mut_ptr();

    while c_stream.total_in as usize != len && (c_stream.total_out as usize) < compr.len() {
        c_stream.avail_in = 1; /* force small buffers */
        c_stream.avail_out = 1;
        err = deflate(&mut c_stream, Z_NO_FLUSH);
        CHECK_ERR!(err, "deflate small 1");
    }
    /* Finish the stream, still forcing small buffers: */
    loop {
        c_stream.avail_out = 1;
        err = deflate(&mut c_stream, Z_FINISH);
        if err == Z_STREAM_END {
            break;
        }
        CHECK_ERR!(err, "deflate small 2");
    }

    err = deflateEnd(&mut c_stream);
    CHECK_ERR!(err, "deflateEnd");
}

/* ===========================================================================
 * Test inflate() with small buffers
 */
unsafe fn test_inflate(compr: &mut [c_uchar], uncompr: &mut [c_uchar]) {
    let mut err: c_int;
    let mut d_stream: z_stream = std::mem::zeroed(); /* decompression stream */

    d_stream.zalloc = zalloc;
    d_stream.zfree = zfree;
    d_stream.opaque = null_mut();

    d_stream.next_in = compr.as_ptr();
    d_stream.avail_in = 0;
    d_stream.next_out = uncompr.as_mut_ptr();

    err = inflateInit(&mut d_stream);
    CHECK_ERR!(err, "inflateInit");

    while (d_stream.total_out as usize) < uncompr.len() && (d_stream.total_in as usize) < compr.len() {
        d_stream.avail_in = 1; /* force small buffers */
        d_stream.avail_out = 1;
        err = inflate(&mut d_stream, Z_NO_FLUSH);
        if err == Z_STREAM_END {
            break;
        }
        CHECK_ERR!(err, "inflate");
    }

    err = inflateEnd(&mut d_stream);
    CHECK_ERR!(err, "inflateEnd");

    if uncompr[..dataLen] != *from_raw_parts(data, dataLen) {
        eprintln!("bad inflate");
        exit(1);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn LLVMFuzzerTestOneInput(d: *const u8, size: usize) -> c_int {
    let comprLen: usize = compressBound(size as z_uintmax_t) as usize;
    let uncomprLen: usize = size;

    /* Discard inputs larger than 1Mb. */
    static kMaxSize: usize = 1024 * 1024;

    if size < 1 || size > kMaxSize {
        return 0;
    }

    data = d;
    dataLen = size;
    let mut compr: Vec<c_uchar> = vec![0; comprLen];
    let mut uncompr: Vec<c_uchar> = vec![0; uncomprLen];

    test_deflate(&mut compr);
    test_inflate(&mut compr, &mut uncompr);

    /* This function must return 0. */
    0
}

#[cfg(not(feature = "lib_fuzzing_engine"))]
fn main() {
    standalone_fuzz_target_runner::main();
}
