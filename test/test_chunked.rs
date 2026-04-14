/* test_chunked.rs - Test deflate() and inflate() with various buffer sizes */

use crate::compressible_data_p::gen_compressible_data;
use std::ffi::{c_int, c_void};
use std::mem::zeroed;
use std::slice::from_raw_parts;
use z::MIN;
use z::zlib::*;

unsafe extern "C" {
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

struct chunked_params {
    compr_size: usize,
    uncompr_size: usize,
    avail_out: usize,
}

unsafe fn roundtrip(p: &chunked_params) {
    let (mut c_stream, mut d_stream): (z_stream, z_stream) = (zeroed(), zeroed());
    let mut err: c_int;

    let compr = calloc(1, p.compr_size) as *mut u8;
    assert!(!compr.is_null());
    let decompressed = calloc(1, p.uncompr_size) as *mut u8;
    assert!(!decompressed.is_null());

    let uncompr = gen_compressible_data(p.uncompr_size);
    assert!(!uncompr.is_null());

    err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
    assert_eq!(err, Z_OK);

    c_stream.next_in = uncompr;
    c_stream.avail_in = p.uncompr_size as u32;
    c_stream.next_out = compr;
    c_stream.avail_out = p.avail_out as u32;

    /* Consume all input with Z_NO_FLUSH, refilling avail_out as it drains. */
    while c_stream.avail_in > 0 {
        err = deflate(&mut c_stream, Z_NO_FLUSH);
        assert_eq!(err, Z_OK);
        if c_stream.avail_out == 0 {
            let remaining: usize = p.compr_size - c_stream.total_out as usize;
            assert_ne!(remaining, 0, "compr buffer too small");
            c_stream.avail_out = MIN!(p.avail_out, remaining) as u32;
        }
    }

    /* Finish the stream, still chunking the output. */
    loop {
        err = deflate(&mut c_stream, Z_FINISH);
        if err == Z_STREAM_END {
            break;
        }
        assert_eq!(err, Z_OK);
        assert_eq!(c_stream.avail_out, 0, "Z_FINISH returned Z_OK with space remaining");
        let remaining: usize = p.compr_size - c_stream.total_out as usize;
        assert_ne!(remaining, 0, "compr buffer too small");
        c_stream.avail_out = MIN!(p.avail_out, remaining) as u32;
    }

    err = deflateEnd(&mut c_stream);
    assert_eq!(err, Z_OK);

    err = inflateInit(&mut d_stream);
    assert_eq!(err, Z_OK);

    d_stream.next_in = compr;
    d_stream.avail_in = c_stream.total_out as u32;
    d_stream.next_out = decompressed;
    d_stream.avail_out = p.avail_out as u32;

    loop {
        err = inflate(&mut d_stream, Z_NO_FLUSH);
        if err == Z_STREAM_END {
            break;
        }
        assert_eq!(err, Z_OK);
        if d_stream.avail_out == 0 {
            let remaining: usize = p.uncompr_size - d_stream.total_out as usize;
            assert_ne!(remaining, 0, "decompressed buffer full before inflate done");
            d_stream.avail_out = MIN!(p.avail_out, remaining) as u32;
        }
    }

    err = inflateEnd(&mut d_stream);
    assert_eq!(err, Z_OK);

    assert_eq!(d_stream.total_out as usize, p.uncompr_size);
    assert!(from_raw_parts(decompressed, p.uncompr_size) == from_raw_parts(uncompr, p.uncompr_size));

    free(compr as *mut c_void);
    free(uncompr as *mut c_void);
    free(decompressed as *mut c_void);
}

/* chunked_params fields:
 *   compr_size   - size of the compressed buffer allocation
 *   uncompr_size - size of the uncompressed input and the decompressed output buffers
 *   avail_out    - per-chunk output size used for both deflate and inflate; the output is
 *                  drained and refilled in chunks of this size
 */
macro_rules! TEST_CHUNKED {
    ($name:ident, $compr_size:expr, $uncompr_size:expr, $avail_out:expr) => {
        #[test]
        fn $name() {
            unsafe { roundtrip(&chunked_params { compr_size: $compr_size, uncompr_size: $uncompr_size, avail_out: $avail_out }) };
        }
    };
}

TEST_CHUNKED!(small_buffers, 128, 128, 1);
TEST_CHUNKED!(large_buffers, 48 * 1024, 32 * 1024, 32 * 1024);
/* test inflate_fast() safe mode MATCH state bailout at various avail_out */
TEST_CHUNKED!(avail_out_3, 48 * 1024, 32 * 1024, 3);
TEST_CHUNKED!(avail_out_64, 48 * 1024, 32 * 1024, 64);
TEST_CHUNKED!(avail_out_128, 48 * 1024, 32 * 1024, 128);
TEST_CHUNKED!(avail_out_256, 48 * 1024, 32 * 1024, 256);
TEST_CHUNKED!(avail_out_259, 48 * 1024, 32 * 1024, 259);
