/* test_deflate_prime.rs - Test deflatePrime() wrapping gzip around deflate stream */

use crate::test_shared_ng::*;
use std::ffi::{CStr, c_int};
use std::mem::zeroed;
use std::slice::from_raw_parts;
use z::zbuild::z_size_t;
use z::zlib::*;

#[test]
fn deflate_prime() {
    unsafe {
        let (mut c_stream, mut d_stream): (z_stream, z_stream) = (zeroed(), zeroed());
        let (mut compr, mut uncompr): ([u8; 128], [u8; 128]) = ([0; 128], [0; 128]);
        let (compr_len, uncompr_len): (z_size_t, z_size_t) = (size_of_val(&compr) as _, size_of_val(&uncompr) as _);
        let crc: u32;
        let mut err: c_int;

        /* Raw deflate windowBits is -15 */
        err = deflateInit2(&mut c_stream, Z_DEFAULT_COMPRESSION, Z_DEFLATED, -MAX_WBITS, 8, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        /* Gzip magic number */
        err = deflatePrime(&mut c_stream, 16, 0x8b1f);
        assert_eq!(err, Z_OK);
        /* Gzip compression method (deflate) */
        err = deflatePrime(&mut c_stream, 8, 0x08);
        assert_eq!(err, Z_OK);
        /* Gzip flags (one byte, using two odd bit calls) */
        err = deflatePrime(&mut c_stream, 3, 0x0);
        assert_eq!(err, Z_OK);
        err = deflatePrime(&mut c_stream, 5, 0x0);
        assert_eq!(err, Z_OK);
        /* Gzip modified time */
        err = deflate_prime_32(&mut c_stream, 0x0);
        assert_eq!(err, Z_OK);
        /* Gzip extra flags */
        err = deflatePrime(&mut c_stream, 8, 0x0);
        assert_eq!(err, Z_OK);
        /* Gzip operating system */
        err = deflatePrime(&mut c_stream, 8, 255);
        assert_eq!(err, Z_OK);

        c_stream.next_in = hello as _;
        c_stream.avail_in = hello_len as _;
        c_stream.next_out = compr.as_mut_ptr();
        c_stream.avail_out = compr_len as _;

        err = deflate(&mut c_stream, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);

        /* Gzip uncompressed data crc32 */
        crc = crc32_z(0, hello as *const u8, hello_len as _) as u32;
        err = deflate_prime_32(&mut c_stream, crc);
        assert_eq!(err, Z_OK);
        /* Gzip uncompressed data length */
        err = deflate_prime_32(&mut c_stream, hello_len as u32);
        assert_eq!(err, Z_OK);

        err = deflateEnd(&mut c_stream);
        assert_eq!(err, Z_OK);

        d_stream.next_in = compr.as_ptr();
        d_stream.avail_in = c_stream.total_out as _;
        d_stream.next_out = uncompr.as_mut_ptr();
        d_stream.avail_out = uncompr_len as _;
        d_stream.total_in = 0;
        d_stream.total_out = 0;

        /* Inflate with gzip header */
        err = inflateInit2(&mut d_stream, MAX_WBITS + 32);
        assert_eq!(err, Z_OK);

        err = inflate(&mut d_stream, Z_FINISH);
        assert_eq!(err, Z_BUF_ERROR);

        err = inflateEnd(&mut d_stream);
        assert_eq!(err, Z_OK);

        assert_eq!(CStr::from_ptr(uncompr.as_mut_ptr() as _), CStr::from_ptr(hello));
    }
}

/* Finish a raw deflate stream of hello after the primed bits. The primed bytes must
   come out first, followed by an intact deflate stream. */
unsafe fn deflate_after_prime(c_stream: &mut z_stream, primed: *const u8, primed_len: u32) {
    let mut d_stream: z_stream = zeroed();
    let (mut compr, mut uncompr): ([u8; 2048], [u8; 128]) = ([0; 2048], [0; 128]);
    let mut err: c_int;

    c_stream.next_in = hello as _;
    c_stream.avail_in = hello_len as _;
    c_stream.next_out = compr.as_mut_ptr();
    c_stream.avail_out = size_of_val(&compr) as u32;
    err = deflate(c_stream, Z_FINISH);
    assert_eq!(err, Z_STREAM_END);
    err = deflateEnd(c_stream);
    assert_eq!(err, Z_OK);

    assert!(c_stream.total_out > primed_len as _);
    assert_eq!(&compr[..primed_len as usize], from_raw_parts(primed, primed_len as usize), "primed byte differs");

    err = inflateInit2(&mut d_stream, -MAX_WBITS);
    assert_eq!(err, Z_OK);

    d_stream.next_in = compr.as_ptr().add(primed_len as usize);
    d_stream.avail_in = c_stream.total_out as u32 - primed_len;
    d_stream.next_out = uncompr.as_mut_ptr();
    d_stream.avail_out = size_of_val(&uncompr) as u32;
    err = inflate(&mut d_stream, Z_FINISH);
    assert_eq!(err, Z_STREAM_END);

    err = inflateEnd(&mut d_stream);
    assert_eq!(err, Z_OK);

    assert_eq!(CStr::from_ptr(uncompr.as_ptr() as _), CStr::from_ptr(hello));
}

/* Repeated calls with no deflate() in between must stop with Z_BUF_ERROR once the
   pending buffer is full instead of writing past it */
#[test]
fn deflate_prime_pending_full() {
    unsafe {
        let mut c_stream: z_stream = zeroed();
        let mut primed: [u8; 1024] = [0; 1024];
        let mut pending: u32 = 0;
        let mut bits: i32 = 0;
        let mut calls: c_int;
        let mut err: c_int;

        /* memLevel 1 gives the smallest pending buffer */
        err = deflateInit2(&mut c_stream, Z_DEFAULT_COMPRESSION, Z_DEFLATED, -MAX_WBITS, 1, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        calls = 0;
        while calls < primed.len() as c_int / 2 {
            err = deflatePrime(&mut c_stream, 16, calls);
            if err != Z_OK {
                break;
            }
            primed[calls as usize * 2] = calls as u8;
            primed[calls as usize * 2 + 1] = (calls >> 8) as u8;
            calls += 1;
        }
        assert_eq!(err, Z_BUF_ERROR, "after {} calls", calls);

        /* The call that did not fit inserted nothing */
        err = deflatePending(&mut c_stream, &mut pending, &mut bits);
        assert_eq!(err, Z_OK);
        assert_eq!(pending, calls as u32 * 2);
        assert_eq!(bits, 0);

        deflate_after_prime(&mut c_stream, primed.as_ptr(), pending);
    }
}

/* Only the requested low bits of value are inserted, also into an empty bit buffer */
#[test]
fn deflate_prime_value_bits() {
    unsafe {
        static primed: [u8; 2] = [0x05, 0xff];
        let mut c_stream: z_stream = zeroed();
        let mut err: c_int;

        err = deflateInit2(&mut c_stream, Z_DEFAULT_COMPRESSION, Z_DEFLATED, -MAX_WBITS, 8, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        /* Zero bits insert nothing */
        err = deflatePrime(&mut c_stream, 0, 0x7d);
        assert_eq!(err, Z_OK);
        /* 101 and 00000 make the byte 0x05 */
        err = deflatePrime(&mut c_stream, 3, 0x7d);
        assert_eq!(err, Z_OK);
        err = deflatePrime(&mut c_stream, 5, 0x60);
        assert_eq!(err, Z_OK);
        /* A full byte from a negative value */
        err = deflatePrime(&mut c_stream, 8, -1);
        assert_eq!(err, Z_OK);

        deflate_after_prime(&mut c_stream, primed.as_ptr(), size_of_val(&primed) as u32);
    }
}

#[cfg(not(feature = "test_stock_zlib"))]
/* Up to BIT_BUF_SIZE bits can be inserted in one call, with the bit buffer empty or not */
#[test]
fn deflate_prime_64() {
    unsafe {
        static primed: [u8; 21] = [
            /* 64 bits of 0x12345678 */
            0x78, 0x56, 0x34, 0x12, 0x00, 0x00, 0x00, 0x00,
            /* 5 bits of 0x15, 64 bits of -2, 33 bits of -1 and 2 zero bits */
            0xd5, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x3f,
        ];
        let mut c_stream: z_stream = zeroed();
        let mut err: c_int;

        err = deflateInit2(&mut c_stream, Z_DEFAULT_COMPRESSION, Z_DEFLATED, -MAX_WBITS, 8, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        err = deflatePrime(&mut c_stream, 65, 0);
        assert_eq!(err, Z_BUF_ERROR);

        err = deflatePrime(&mut c_stream, 64, 0x12345678);
        assert_eq!(err, Z_OK);
        err = deflatePrime(&mut c_stream, 5, 0x15);
        assert_eq!(err, Z_OK);
        err = deflatePrime(&mut c_stream, 64, -2);
        assert_eq!(err, Z_OK);
        err = deflatePrime(&mut c_stream, 33, -1);
        assert_eq!(err, Z_OK);
        err = deflatePrime(&mut c_stream, 2, 0);
        assert_eq!(err, Z_OK);

        deflate_after_prime(&mut c_stream, primed.as_ptr(), size_of_val(&primed) as u32);
    }
}
