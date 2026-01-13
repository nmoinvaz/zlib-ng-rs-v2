/* test_deflate_deterministic.rs - Test deterministic output after deflateReset */

use std::ffi::c_int;
use std::mem::zeroed;
use z::zlib::*;

/* Issue: https://github.com/zlib-ng/zlib-ng/issues/2100 */

/* len(data_b) must be greater len(data_a) */
static data_a: [u8; 14] = [0, b'A', b'A', b'A', b'A', 0, b'A', b'A', b'A', b'A', b'A', b'A', b'A', b'A'];
static data_b: [u8; 15] = [b'B', b'B', b'B', b'B', b'B', b'B', b'B', b'B', b'B', b'B', b'B', b'B', b'B', b'B', b'B'];

unsafe fn compress_data(src: &[u8], strm: &mut z_stream) -> Vec<u8> {
    const buffer_size: usize = 1024;
    let mut buffer: [u8; buffer_size] = [0; buffer_size];
    let err: c_int;

    strm.next_in = src.as_ptr();
    strm.avail_in = src.len() as u32;
    strm.next_out = buffer.as_mut_ptr();
    strm.avail_out = buffer_size as u32;
    err = deflate(strm, Z_FINISH);
    assert_eq!(err, Z_STREAM_END);
    buffer[..strm.next_out.offset_from(buffer.as_ptr()) as usize].to_vec()
}

#[test]
fn deflate_deterministic() {
    unsafe {
        const compression_level: c_int = 6;
        const window_bits: c_int = 15;
        let mut err: c_int;

        let mut a_stream: z_stream = zeroed();

        /* Compress a with newly created z_stream. */
        err = deflateInit2(&mut a_stream, compression_level, Z_DEFLATED, window_bits, 8, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        let a_compressed = compress_data(&data_a, &mut a_stream);
        err = deflateEnd(&mut a_stream);
        assert_eq!(err, Z_OK);

        /* Compress b with newly created z_stream. */
        let mut b_stream: z_stream = zeroed();

        err = deflateInit2(&mut b_stream, compression_level, Z_DEFLATED, window_bits, 8, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);
        let _b_compressed = compress_data(&data_b, &mut b_stream);

        /* Reset the stream. */
        err = deflateReset(&mut b_stream);
        assert_eq!(err, Z_OK);

        let a_compressed2 = compress_data(&data_a, &mut b_stream);
        err = deflateEnd(&mut b_stream);
        assert_eq!(err, Z_OK);

        assert_eq!(a_compressed, a_compressed2);
    }
}
