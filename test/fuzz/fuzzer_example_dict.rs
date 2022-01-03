#![cfg_attr(feature = "lib_fuzzing_engine", no_main)]

#[cfg(not(feature = "lib_fuzzing_engine"))]
#[path = "standalone_fuzz_target_runner.rs"]
mod standalone_fuzz_target_runner;

use std::ffi::{c_int, c_uchar, c_uint};
use std::process::exit;
use std::ptr::null_mut;
use std::slice::from_raw_parts;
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
static mut dictionaryLen: c_uint = 0;
static mut dictId: u32 = 0; /* Adler32 value of the dictionary */

/* ===========================================================================
 * Test deflate() with preset dictionary
 */
unsafe fn test_dict_deflate(compr: &mut Vec<c_uchar>) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;
    let mut level: c_int = *data as c_int % 11 - 1; /* [-1..9]
      compression levels
      #define Z_NO_COMPRESSION         0
      #define Z_BEST_SPEED             1
      #define Z_BEST_COMPRESSION       9
      #define Z_DEFAULT_COMPRESSION  (-1) */

    let method: c_int = Z_DEFLATED; /* The deflate compression method (the only one
                                supported in this version) */
    let windowBits: c_int = 8 + *data.add(if dataLen > 1 { 1 } else { 0 }) as c_int % 8; /* The windowBits parameter is the base
      two logarithm of the window size (the size of the history buffer).  It
      should be in the range 8..15 for this version of the library. */
    let memLevel: c_int = 1 + *data.add(if dataLen > 2 { 2 } else { 0 }) as c_int % 9; /* memLevel=1 uses minimum memory but is
      slow and reduces compression ratio; memLevel=9 uses maximum memory for
      optimal speed. */
    let strategy: c_int = *data.add(if dataLen > 3 { 3 } else { 0 }) as c_int % 5; /* [0..4]
      #define Z_FILTERED            1
      #define Z_HUFFMAN_ONLY        2
      #define Z_RLE                 3
      #define Z_FIXED               4
      #define Z_DEFAULT_STRATEGY    0 */

    /* deflate would fail for no-compression or for speed levels. */
    if level == 0 || level == 1 {
        level = -1;
    }

    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = null_mut();

    err = deflateInit2(&mut c_stream, level, method, windowBits, memLevel, strategy);
    CHECK_ERR!(err, "deflateInit");

    err = deflateSetDictionary(&mut c_stream, data, dictionaryLen);
    CHECK_ERR!(err, "deflateSetDictionary");

    /* deflateBound does not provide enough space for low compression levels. */
    *compr = vec![0; 100 + 2 * deflateBound(&mut c_stream, dataLen as _) as usize];

    dictId = c_stream.adler as u32;
    c_stream.next_out = compr.as_mut_ptr();
    c_stream.avail_out = compr.len() as c_uint;

    c_stream.next_in = data;
    c_stream.avail_in = dataLen as c_uint;

    err = deflate(&mut c_stream, Z_FINISH);
    if err != Z_STREAM_END {
        eprintln!("deflate dict should report Z_STREAM_END");
        exit(1);
    }
    err = deflateEnd(&mut c_stream);
    CHECK_ERR!(err, "deflateEnd");
}

/* ===========================================================================
 * Test inflate() with a preset dictionary
 */
unsafe fn test_dict_inflate(compr: &mut [c_uchar]) {
    let mut err: c_int;
    let mut d_stream: z_stream = std::mem::zeroed(); /* decompression stream */

    d_stream.zalloc = zalloc;
    d_stream.zfree = zfree;
    d_stream.opaque = null_mut();

    d_stream.next_in = compr.as_ptr();
    d_stream.avail_in = compr.len() as c_uint;

    err = inflateInit(&mut d_stream);
    CHECK_ERR!(err, "inflateInit");

    let mut uncompr: Vec<c_uchar> = vec![0; dataLen];
    d_stream.next_out = uncompr.as_mut_ptr();
    d_stream.avail_out = dataLen as c_uint;

    loop {
        err = inflate(&mut d_stream, Z_NO_FLUSH);
        if err == Z_STREAM_END {
            break;
        }
        if err == Z_NEED_DICT {
            if d_stream.adler as u32 != dictId {
                eprint!("unexpected dictionary");
                exit(1);
            }
            err = inflateSetDictionary(&mut d_stream, data, dictionaryLen);
        }
        CHECK_ERR!(err, "inflate with dict");
    }

    err = inflateEnd(&mut d_stream);
    CHECK_ERR!(err, "inflateEnd");

    if uncompr[..] != *from_raw_parts(data, dataLen) {
        eprintln!("bad inflate with dict");
        exit(1);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn LLVMFuzzerTestOneInput(d: *const u8, size: usize) -> c_int {
    let mut compr: Vec<c_uchar> = Vec::new();

    /* Discard inputs larger than 100Kb. */
    static kMaxSize: usize = 100 * 1024;

    if size < 1 || size > kMaxSize {
        return 0;
    }

    data = d;
    dataLen = size;

    /* Set up the contents of the dictionary.  The size of the dictionary is
       intentionally selected to be of unusual size.  To help cover more corner
       cases, the size of the dictionary is read from the input data.  */
    dictionaryLen = *data as c_uint;
    if dictionaryLen as usize > dataLen {
        dictionaryLen = dataLen as c_uint;
    }

    test_dict_deflate(&mut compr);
    test_dict_inflate(&mut compr);

    /* This function must return 0. */
    0
}

#[cfg(not(feature = "lib_fuzzing_engine"))]
fn main() {
    standalone_fuzz_target_runner::main();
}
