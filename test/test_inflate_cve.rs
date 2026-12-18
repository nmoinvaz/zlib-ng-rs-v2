/* test_inflate_cve.rs - Test inflate() rejects the malformed gzip streams from past CVEs */

use std::ffi::{CStr, c_int, c_ulong, c_void};
use std::mem::zeroed;
use std::ptr::{copy_nonoverlapping, null_mut};
use std::slice::from_raw_parts;
use z::zconf::MAX_WBITS;
use z::zlib::*;

unsafe extern "C" {
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
    fn malloc(size: usize) -> *mut c_void;
}

/* CVE-2002-0059 - inflateEnd to release memory more than once */
static cve_2002_0059_head: [u8; 29] = [
    0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0xed, 0xd0, 0x21, 0x01, 0x00, 0x00,
    0x00, 0x10, 0xa0, 0xee, 0x1b, 0xff, 0x9f, 0x73, 0x84, 0x15, 0x26, 0xd0, 0x62,
];
/* The body of the stream is the same 9 bytes repeated */
static cve_2002_0059_body: [u8; 9] = [
    0xc0, 0x80, 0x01, 0x03, 0x06, 0x0c, 0x18, 0x30, 0x60,
];
const CVE_2002_0059_BODY_COUNT: usize = 507;
static cve_2002_0059_tail: [u8; 18] = [
    0xc0, 0x80, 0x01, 0x03, 0x06, 0x0c, 0x18, 0xf8, 0x06, 0x32, 0xfb, 0xd0, 0xb3, 0x1b, 0x01, 0x00,
    0x10, 0x00,
];

/* CVE-2004-0797 - Error handling in inflate and inflateBack causes crash */
static cve_2004_0797: [u8; 52] = [
    0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0xed, 0xd0, 0x21, 0x01, 0x00, 0x06,
    0x0c, 0x18, 0x30, 0x60, 0xc0, 0x80, 0x01, 0x03, 0x08, 0x0c, 0x18, 0x30, 0x60, 0xc0, 0xbb, 0xbb,
    0xbb, 0xbb, 0x43, 0x18, 0x30, 0x60, 0xc0, 0x80, 0x01, 0x03, 0x06, 0x0c, 0x18, 0x30, 0x60, 0xc0,
    0xc0, 0x80, 0x01, 0x03,
];

/* CVE-2005-1849 - inftrees.h bug causes crash */
static cve_2005_1849: [u8; 52] = [
    0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0xed, 0xd4, 0x21, 0x01, 0x00, 0x06,
    0x0c, 0x18, 0x30, 0x60, 0xc0, 0x80, 0x01, 0x03, 0x08, 0x0c, 0x18, 0x30, 0x60, 0xc0, 0x80, 0x01,
    0x03, 0x06, 0x0c, 0x18, 0x30, 0x60, 0xc0, 0x80, 0x01, 0x03, 0x06, 0x0c, 0x18, 0x30, 0x60, 0xc0,
    0xc0, 0x80, 0x01, 0x03,
];

/* CVE-2005-2096 - Buffer overflow when incomplete code description */
static cve_2005_2096: [u8; 52] = [
    0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0xed, 0xd0, 0x21, 0x01, 0xc0, 0x80,
    0x01, 0x03, 0x06, 0x73, 0xde, 0xb9, 0xc0, 0x80, 0x01, 0x03, 0x80, 0x0c, 0x18, 0x30, 0x60, 0xc0,
    0x80, 0x06, 0x0c, 0x18, 0x30, 0x60, 0xc0, 0x80, 0x01, 0x03, 0x06, 0x0c, 0x18, 0x30, 0x60, 0xc0,
    0x80, 0x01, 0x03, 0x06,
];

/* Inflate a malformed gzip stream and expect a data error instead of a crash */
unsafe fn inflate_malformed(compr: *const u8, compr_len: u32) {
    let mut strm: z_stream = zeroed();
    let mut uncompr: [u8; 1024] = [0; 1024];
    let mut err: c_int;

    err = inflateInit2(&mut strm, MAX_WBITS + 16);
    assert_eq!(err, Z_OK);

    strm.next_in = compr;
    strm.avail_in = compr_len;

    loop {
        strm.next_out = uncompr.as_mut_ptr();
        strm.avail_out = size_of_val(&uncompr) as u32;
        err = inflate(&mut strm, Z_NO_FLUSH);
        if err != Z_OK {
            break;
        }
    }
    assert_eq!(err, Z_DATA_ERROR);

    err = inflateEnd(&mut strm);
    assert_eq!(err, Z_OK);
}

#[test]
fn inflate_cve_2002_0059() {
    unsafe {
        let mut compr = [0u8; cve_2002_0059_head.len() + cve_2002_0059_body.len() * CVE_2002_0059_BODY_COUNT + cve_2002_0059_tail.len()];
        let mut next: *mut u8 = compr.as_mut_ptr();

        copy_nonoverlapping(cve_2002_0059_head.as_ptr(), next, size_of_val(&cve_2002_0059_head));
        next = next.add(size_of_val(&cve_2002_0059_head));
        for _ in 0..CVE_2002_0059_BODY_COUNT as c_int {
            copy_nonoverlapping(cve_2002_0059_body.as_ptr(), next, size_of_val(&cve_2002_0059_body));
            next = next.add(size_of_val(&cve_2002_0059_body));
        }
        copy_nonoverlapping(cve_2002_0059_tail.as_ptr(), next, size_of_val(&cve_2002_0059_tail));

        inflate_malformed(compr.as_ptr(), size_of_val(&compr) as u32);
    }
}

#[test]
fn inflate_cve_2004_0797() {
    unsafe {
        inflate_malformed(cve_2004_0797.as_ptr(), size_of_val(&cve_2004_0797) as u32);
    }
}

#[test]
fn inflate_cve_2005_1849() {
    unsafe {
        inflate_malformed(cve_2005_1849.as_ptr(), size_of_val(&cve_2005_1849) as u32);
    }
}

#[test]
fn inflate_cve_2005_2096() {
    unsafe {
        inflate_malformed(cve_2005_2096.as_ptr(), size_of_val(&cve_2005_2096) as u32);
    }
}


/* CINFO 8..15 used to be stored in wbits before it was rejected. inflateReset()
 * keeps wbits, and the next stream then copied past the 32K window. */
#[test]
fn inflate_invalid_cinfo_does_not_stick() {
    unsafe {
        let n: usize = 128 * 1024;
        let (mut strm, mut comp): (z_stream, z_stream) = (zeroed(), zeroed());
        let hdr: [u8; 2];
        let (src, dst, compressed): (*mut u8, *mut u8, *mut u8);
        let mut dictlen: u32;
        let mut bound: c_ulong;
        let mut produced: usize;
        let mut err: c_int;

        src = calloc(1, n) as *mut u8;
        dst = malloc(n) as *mut u8;
        assert!(!src.is_null() && !dst.is_null(), "out of memory");

        err = deflateInit(&mut comp, 1);
        assert_eq!(err, Z_OK);
        bound = deflateBound(&mut comp, n as c_ulong);
        compressed = malloc(bound as usize) as *mut u8;
        assert!(!compressed.is_null(), "out of memory");
        comp.next_in = src;
        comp.avail_in = n as u32;
        comp.next_out = compressed;
        comp.avail_out = bound as u32;
        err = deflate(&mut comp, Z_FINISH);
        bound = comp.total_out as c_ulong;
        deflateEnd(&mut comp);
        assert_eq!(err, Z_STREAM_END);

        err = inflateInit2(&mut strm, 0);
        assert_eq!(err, Z_OK);

        /* CMF CINFO 15, CM 8. 0xF800 is divisible by 31, so FLG is 0. */
        hdr = [0xf8, 0x00];
        strm.next_in = hdr.as_ptr();
        strm.avail_in = size_of_val(&hdr) as u32;
        strm.next_out = dst;
        strm.avail_out = 64;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_DATA_ERROR);

        err = inflateReset(&mut strm);
        assert_eq!(err, Z_OK);
        strm.next_in = compressed;
        strm.avail_in = bound as u32;
        produced = 0;
        loop {
            strm.next_out = dst.add(produced);
            strm.avail_out = z::MIN!(n - produced, 64 * 1024) as u32;
            err = inflate(&mut strm, Z_NO_FLUSH);
            produced = strm.total_out as usize;
            assert!(produced <= n, "inflate wrote {} bytes into {}", produced, n);
            if err != Z_OK {
                break;
            }
        }

        assert_eq!(err, Z_STREAM_END);
        assert_eq!(produced, n);
        assert!(from_raw_parts(src, n) == from_raw_parts(dst, n));
        dictlen = 0;
        /* NULL dictionary: only the length is written, and it stays within the 32K window. */
        assert_eq!(inflateGetDictionary(&mut strm, null_mut(), &mut dictlen), Z_OK);
        assert!(dictlen <= 32768);

        assert_eq!(inflateEnd(&mut strm), Z_OK);
        free(compressed as *mut c_void);
        free(dst as *mut c_void);
        free(src as *mut c_void);
    }
}

/* windowBits 0 still takes a valid size from the zlib header. */
#[test]
fn inflate_window_size_from_header() {
    unsafe {
        let (mut strm, mut comp): (z_stream, z_stream) = (zeroed(), zeroed());
        let (mut src, mut dst, mut compressed): ([u8; 64], [u8; 64], [u8; 128]) = ([0; 64], [0; 64], [0; 128]);
        let bound: c_ulong;

        for i in 0..src.len() {
            src[i] = (i * 3 + 1) as u8;
        }

        assert_eq!(deflateInit(&mut comp, Z_DEFAULT_COMPRESSION), Z_OK);
        comp.next_in = src.as_ptr();
        comp.avail_in = size_of_val(&src) as u32;
        comp.next_out = compressed.as_mut_ptr();
        comp.avail_out = size_of_val(&compressed) as u32;
        assert_eq!(deflate(&mut comp, Z_FINISH), Z_STREAM_END);
        bound = comp.total_out as c_ulong;
        deflateEnd(&mut comp);

        assert_eq!(inflateInit2(&mut strm, 0), Z_OK);
        strm.next_in = compressed.as_ptr();
        strm.avail_in = bound as u32;
        strm.next_out = dst.as_mut_ptr();
        strm.avail_out = size_of_val(&dst) as u32;
        assert_eq!(inflate(&mut strm, Z_FINISH), Z_STREAM_END);
        assert_eq!(src, dst);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* A header window larger than the one the caller asked for stays an error. */
#[test]
fn inflate_header_window_exceeds_request() {
    unsafe {
        let (mut strm, mut comp): (z_stream, z_stream) = (zeroed(), zeroed());
        let (src, mut dst, mut compressed): ([u8; 32], [u8; 32], [u8; 64]) = ([0x11; 32], [0; 32], [0; 64]);

        assert_eq!(deflateInit(&mut comp, Z_DEFAULT_COMPRESSION), Z_OK);
        comp.next_in = src.as_ptr();
        comp.avail_in = size_of_val(&src) as u32;
        comp.next_out = compressed.as_mut_ptr();
        comp.avail_out = size_of_val(&compressed) as u32;
        assert_eq!(deflate(&mut comp, Z_FINISH), Z_STREAM_END);
        let bound: c_ulong = comp.total_out as c_ulong;
        deflateEnd(&mut comp);

        assert_eq!(inflateInit2(&mut strm, 10), Z_OK);
        strm.next_in = compressed.as_ptr();
        strm.avail_in = bound as u32;
        strm.next_out = dst.as_mut_ptr();
        strm.avail_out = size_of_val(&dst) as u32;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_DATA_ERROR);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflateSync() before any header leaves no window size. Decoding must use the largest window, not
 * a one-byte window that rejects distances reaching into earlier inflate() output. */
#[test]
fn inflate_sync_without_header_uses_max_window() {
    unsafe {
        let (mut src, mut dst, mut compressed): (Vec<u8>, Vec<u8>, Vec<u8>) =
            (vec![0; 64 * 1024], vec![0; 64 * 1024], vec![0; 96 * 1024]);
        let split: usize = 16 * 1024;
        /* CMF CINFO 7, CM 8, with a wrong FCHECK. */
        let hdr: [u8; 2] = [0x78, 0x00];
        let (mut strm, mut comp): (z_stream, z_stream) = (zeroed(), zeroed());
        let mut seed: u32 = 12345;
        let mut produced: usize = 0;
        let mut err: c_int;

        for i in 0..src.len() {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            src[i] = b'a' + ((seed >> 16) % 10) as u8;
        }

        /* Full flush after split bytes leaves a 00 00 FF FF marker for inflateSync(). */
        assert_eq!(deflateInit(&mut comp, Z_DEFAULT_COMPRESSION), Z_OK);
        comp.next_in = src.as_ptr();
        comp.avail_in = split as u32;
        comp.next_out = compressed.as_mut_ptr();
        comp.avail_out = compressed.len() as u32;
        assert_eq!(deflate(&mut comp, Z_FULL_FLUSH), Z_OK);
        comp.avail_in = (src.len() - split) as u32;
        assert_eq!(deflate(&mut comp, Z_FINISH), Z_STREAM_END);
        let comp_len: c_ulong = comp.total_out as c_ulong;
        deflateEnd(&mut comp);

        assert_eq!(inflateInit2(&mut strm, 0), Z_OK);
        strm.next_in = hdr.as_ptr();
        strm.avail_in = size_of_val(&hdr) as u32;
        strm.next_out = dst.as_mut_ptr();
        strm.avail_out = dst.len() as u32;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_DATA_ERROR);

        strm.next_in = compressed.as_ptr();
        strm.avail_in = comp_len as u32;
        assert_eq!(inflateSync(&mut strm), Z_OK);

        /* Small output pieces make later matches reach into output from earlier calls. */
        loop {
            strm.next_out = dst.as_mut_ptr().add(produced);
            strm.avail_out = z::MIN!(dst.len() - produced, 4096) as u32;
            err = inflate(&mut strm, Z_NO_FLUSH);
            produced = strm.next_out.offset_from(dst.as_ptr()) as usize;
            if !(err == Z_OK && produced < dst.len()) {
                break;
            }
        }

        assert_eq!(err, Z_STREAM_END);
        assert_eq!(produced, src.len() - split);
        assert!(dst[..src.len() - split] == src[split..]);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

unsafe fn compress_window(src: *const u8, len: usize, window_bits: c_int, out: *mut u8, out_size: usize) -> c_ulong {
    let mut comp: z_stream = zeroed();
    if deflateInit2(&mut comp, Z_DEFAULT_COMPRESSION, Z_DEFLATED, window_bits, 8, Z_DEFAULT_STRATEGY) != Z_OK {
        return 0;
    }
    comp.next_in = src;
    comp.avail_in = len as u32;
    comp.next_out = out;
    comp.avail_out = out_size as u32;
    let err: c_int = deflate(&mut comp, Z_FINISH);
    let comp_len: c_ulong = comp.total_out as c_ulong;
    deflateEnd(&mut comp);
    if err == Z_STREAM_END { comp_len } else { 0 }
}

/* inflateReset() restores a requested windowBits of 0, so a reused stream takes the window size
 * from each header instead of keeping the first one. */
#[test]
fn inflate_reset_restores_requested_window() {
    unsafe {
        let mut strm: z_stream = zeroed();
        let (mut src, mut dst): ([u8; 64], [u8; 64]) = ([0; 64], [0; 64]);
        let (mut small_window, mut max_window): ([u8; 128], [u8; 128]) = ([0; 128], [0; 128]);
        let (small_len, max_len): (c_ulong, c_ulong);

        for i in 0..src.len() {
            src[i] = (i * 7 + 3) as u8;
        }
        small_len = compress_window(src.as_ptr(), src.len(), 9, small_window.as_mut_ptr(), small_window.len());
        max_len = compress_window(src.as_ptr(), src.len(), MAX_WBITS, max_window.as_mut_ptr(), max_window.len());
        assert_ne!(small_len, 0);
        assert_ne!(max_len, 0);
        /* CINFO is the high nibble of CMF. */
        assert!(small_window[0] >> 4 < max_window[0] >> 4);

        assert_eq!(inflateInit2(&mut strm, 0), Z_OK);
        strm.next_in = small_window.as_ptr();
        strm.avail_in = small_len as u32;
        strm.next_out = dst.as_mut_ptr();
        strm.avail_out = size_of_val(&dst) as u32;
        assert_eq!(inflate(&mut strm, Z_FINISH), Z_STREAM_END);
        assert_eq!(src, dst);

        assert_eq!(inflateReset(&mut strm), Z_OK);
        dst.fill(0);
        strm.next_in = max_window.as_ptr();
        strm.avail_in = max_len as u32;
        strm.next_out = dst.as_mut_ptr();
        strm.avail_out = size_of_val(&dst) as u32;
        assert_eq!(inflate(&mut strm, Z_FINISH), Z_STREAM_END);
        assert_eq!(src, dst);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflateSync() drops check value verification, or the header entirely if none was seen, for the
 * rest of the stream. inflateReset() must restore the requested wrap, so a reused stream verifies
 * the trailer of the next zlib stream and still accepts its header. */
#[test]
fn inflate_reset_restores_requested_wrap() {
    unsafe {
        let mut strm: z_stream = zeroed();
        let (mut src, mut dst, mut compressed): ([u8; 64], [u8; 64], [u8; 128]) = ([0; 64], [0; 64], [0; 128]);
        /* Full flush marker followed by an empty final fixed block. */
        let synced: [u8; 6] = [0x00, 0x00, 0xff, 0xff, 0x03, 0x00];
        let hdr: [u8; 2] = [0x78, 0x9c];
        let comp_len: c_ulong;

        for i in 0..src.len() {
            src[i] = (i * 7 + 3) as u8;
        }
        comp_len = compress_window(src.as_ptr(), src.len(), MAX_WBITS, compressed.as_mut_ptr(), compressed.len());
        assert!(comp_len > 4);
        /* Corrupt the Adler-32 trailer. */
        compressed[comp_len as usize - 1] ^= 1;

        /* Sync after the zlib header was read, which turns off check value verification. */
        assert_eq!(inflateInit(&mut strm), Z_OK);
        strm.next_in = hdr.as_ptr();
        strm.avail_in = size_of_val(&hdr) as u32;
        strm.next_out = dst.as_mut_ptr();
        strm.avail_out = size_of_val(&dst) as u32;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_OK);
        strm.next_in = synced.as_ptr();
        strm.avail_in = size_of_val(&synced) as u32;
        assert_eq!(inflateSync(&mut strm), Z_OK);

        assert_eq!(inflateReset(&mut strm), Z_OK);
        strm.next_in = compressed.as_ptr();
        strm.avail_in = comp_len as u32;
        strm.next_out = dst.as_mut_ptr();
        strm.avail_out = size_of_val(&dst) as u32;
        assert_eq!(inflate(&mut strm, Z_FINISH), Z_DATA_ERROR);
        assert_eq!(CStr::from_ptr(strm.msg), c"incorrect data check");

        /* Sync before any header was read, which treats the rest of the stream as raw. */
        compressed[comp_len as usize - 1] ^= 1;
        assert_eq!(inflateReset(&mut strm), Z_OK);
        strm.next_in = synced.as_ptr();
        strm.avail_in = size_of_val(&synced) as u32;
        assert_eq!(inflateSync(&mut strm), Z_OK);

        assert_eq!(inflateReset(&mut strm), Z_OK);
        dst.fill(0);
        strm.next_in = compressed.as_ptr();
        strm.avail_in = comp_len as u32;
        strm.next_out = dst.as_mut_ptr();
        strm.avail_out = size_of_val(&dst) as u32;
        assert_eq!(inflate(&mut strm, Z_FINISH), Z_STREAM_END);
        assert_eq!(src, dst);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflateValidate() keeps its setting across inflateReset(). */
#[test]
fn inflate_reset_keeps_validate() {
    unsafe {
        let mut strm: z_stream = zeroed();
        let (mut src, mut dst, mut compressed): ([u8; 64], [u8; 64], [u8; 128]) = ([0; 64], [0; 64], [0; 128]);
        let comp_len: c_ulong;

        for i in 0..src.len() {
            src[i] = (i * 7 + 3) as u8;
        }
        comp_len = compress_window(src.as_ptr(), src.len(), MAX_WBITS, compressed.as_mut_ptr(), compressed.len());
        assert!(comp_len > 4);
        /* Corrupt the Adler-32 trailer. */
        compressed[comp_len as usize - 1] ^= 1;

        assert_eq!(inflateInit(&mut strm), Z_OK);
        assert_eq!(inflateValidate(&mut strm, 0), Z_OK);
        assert_eq!(inflateReset(&mut strm), Z_OK);
        strm.next_in = compressed.as_ptr();
        strm.avail_in = comp_len as u32;
        strm.next_out = dst.as_mut_ptr();
        strm.avail_out = size_of_val(&dst) as u32;
        assert_eq!(inflate(&mut strm, Z_FINISH), Z_STREAM_END);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* Bits from inflatePrime() did not come from next_in, so inflate_fast() must not hand them back
 * as input bytes. Otherwise next_in ends up before the start of the input buffer. */
#[test]
fn inflate_primed_bits_fast_path() {
    unsafe {
        let mut strm: z_stream = zeroed();
        /* Guard bytes before the input catch a next_in that moved back. */
        let (mut buf, mut dst): ([u8; 8 + 16], [u8; 1024]) = ([0; 8 + 16], [0; 1024]);
        buf[..8].fill(0xff);
        let input: *const u8 = buf.as_ptr().add(8);

        assert_eq!(inflateInit2(&mut strm, -MAX_WBITS), Z_OK);
        /* Fixed block with only an end-of-block code, then a last fixed block with only an
         * end-of-block code, in 20 of the 32 primed bits. */
        assert_eq!(inflatePrime(&mut strm, 16, 0x0c02), Z_OK);
        assert_eq!(inflatePrime(&mut strm, 16, 0), Z_OK);
        strm.next_in = input;
        strm.avail_in = 16;
        strm.next_out = dst.as_mut_ptr();
        strm.avail_out = size_of_val(&dst) as u32;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_STREAM_END);
        assert!(strm.next_in >= input);
        assert_eq!(strm.next_in.add(strm.avail_in as usize), input.add(16));
        assert_eq!(strm.total_out, 0);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}
