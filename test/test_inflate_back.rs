/* test_inflate_back.rs - Test inflateBack() with safe mode match bailout
 * Verifies that inflateBack() correctly handles the MATCH state when
 * inflate_fast() bails out due to insufficient output space.
 */

use std::ffi::{c_int, c_void};
use std::mem::zeroed;
use std::ptr::{copy_nonoverlapping, write_bytes};
use std::slice::from_raw_parts;
use z::zbuild::z_uintmax_t;
use z::zconf::{MAX_MEM_LEVEL, MAX_WBITS};
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

/* Callback to provide all input at once */
unsafe extern "C" fn pull_all(desc: *mut c_void, buf: *mut *const u8) -> u32 {
    let strm = desc as *mut z_stream;
    if (*strm).avail_in == 0 {
        return 0;
    }
    *buf = (*strm).next_in;
    let avail: u32 = (*strm).avail_in;
    (*strm).avail_in = 0;
    avail
}

struct output_state {
    buf: *mut u8,
    size: usize,
    pos: usize,
}

/* Callback to collect all output */
unsafe extern "C" fn push_all(desc: *mut c_void, buf: *mut u8, len: u32) -> i32 {
    let out = desc as *mut output_state;
    if (*out).pos + len as usize > (*out).size {
        return 1; /* overflow */
    }
    copy_nonoverlapping(buf, (*out).buf.add((*out).pos), len as usize);
    (*out).pos += len as usize;
    0
}

const wbits: c_int = 9;
const wsize: u32 = 1 << wbits;
const data_size: u32 = wsize * 64;

/* Test that inflateBack() handles the MATCH state when inflate_fast() bails
 * out due to insufficient output space. */
#[test]
fn match_state() {
    unsafe {
        let mut err: c_int;

        let window = malloc(wsize as usize) as *mut u8;
        let decompressed = malloc(data_size as usize) as *mut u8;
        let original = malloc(data_size as usize) as *mut u8;
        assert!(!window.is_null());
        assert!(!decompressed.is_null());
        assert!(!original.is_null());

        /* Generate data that triggers MATCH bailout */
        /* 5-byte repeating pattern -> len=258 dist=5 tokens */
        for i in 0..data_size as usize {
            *original.add(i) = (i % 5) as u8;
        }

        /* Compress with raw deflate (no zlib/gzip header) */
        let mut c_strm: z_stream = zeroed();
        err = deflateInit2(&mut c_strm, Z_BEST_COMPRESSION, Z_DEFLATED,
                           -wbits, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        let comp_bound: z_uintmax_t = deflateBound(&mut c_strm, data_size as _) as z_uintmax_t;
        let compressed = malloc(comp_bound as usize) as *mut u8;
        assert!(!compressed.is_null());

        c_strm.next_in = original;
        c_strm.avail_in = data_size;
        c_strm.next_out = compressed;
        c_strm.avail_out = comp_bound as u32;

        err = deflate(&mut c_strm, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);
        let compressed_size: u32 = c_strm.total_out as u32;
        deflateEnd(&mut c_strm);

        /* Decompress with inflateBack() */
        let mut d_strm: z_stream = zeroed();

        err = inflateBackInit(&mut d_strm, wbits, window);
        assert_eq!(err, Z_OK);

        d_strm.next_in = compressed;
        d_strm.avail_in = compressed_size;

        let mut out_state = output_state { buf: decompressed, size: data_size as usize, pos: 0 };

        let desc = &raw mut d_strm;
        err = inflateBack(desc, Some(pull_all), desc as *mut c_void, Some(push_all), &raw mut out_state as *mut c_void);
        assert_eq!(err, Z_STREAM_END);

        inflateBackEnd(&mut d_strm);

        /* Verify decompressed output matches original */
        assert_eq!(out_state.pos, data_size as usize);
        assert!(from_raw_parts(decompressed, data_size as usize) == from_raw_parts(original, data_size as usize));

        free(compressed as *mut c_void);
        free(original as *mut c_void);
        free(decompressed as *mut c_void);
        free(window as *mut c_void);
    }
}

/* Test that inflateBack() rejects a distance that reaches past its window when
 * inflate_fast() bails out to the MATCH state, instead of copying from before
 * the caller-supplied window. */
#[test]
fn match_state_invalid_distance() {
    unsafe {
        let mut err: c_int;
        /* Prefix length is chosen so the repeat below starts late in a window pass,
         * leaving fewer than 258 bytes of window space and forcing inflate_fast()
         * into its MATCH bailout. */
        let small_wbits: c_int = 8;
        let small_wsize: u32 = 1 << small_wbits;
        let prefix: u32 = small_wsize + 144;
        let src_size: u32 = prefix + 258 + 42;

        let decompressed = malloc(data_size as usize) as *mut u8;
        let original = malloc(data_size as usize) as *mut u8;
        assert!(!decompressed.is_null());
        assert!(!original.is_null());

        /* Unpredictable prefix so the first long-distance match is the one below,
         * then a 258-byte repeat of the start, giving dist > wsize. */
        let mut seed: u32 = 0x12345678;
        for i in 0..src_size as usize {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            *original.add(i) = (seed >> 16) as u8;
        }
        copy_nonoverlapping(original, original.add(prefix as usize), 258);

        /* Compress with a full-size window so the encoder may use the long distance */
        let mut c_strm: z_stream = zeroed();
        err = deflateInit2(&mut c_strm, Z_BEST_COMPRESSION, Z_DEFLATED,
                           -MAX_WBITS, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        let comp_bound: z_uintmax_t = deflateBound(&mut c_strm, src_size as _) as z_uintmax_t;
        let compressed = malloc(comp_bound as usize) as *mut u8;
        assert!(!compressed.is_null());

        c_strm.next_in = original;
        c_strm.avail_in = src_size;
        c_strm.next_out = compressed;
        c_strm.avail_out = comp_bound as u32;

        err = deflate(&mut c_strm, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);
        let compressed_size: u32 = c_strm.total_out as u32;
        deflateEnd(&mut c_strm);

        /* Decompress with a window too small for that distance */
        let mut d_strm: z_stream = zeroed();

        let small_window = malloc(small_wsize as usize) as *mut u8;
        assert!(!small_window.is_null());

        err = inflateBackInit(&mut d_strm, small_wbits, small_window);
        assert_eq!(err, Z_OK);

        d_strm.next_in = compressed;
        d_strm.avail_in = compressed_size;

        let mut out_state = output_state { buf: decompressed, size: data_size as usize, pos: 0 };

        let desc = &raw mut d_strm;
        err = inflateBack(desc, Some(pull_all), desc as *mut c_void, Some(push_all), &raw mut out_state as *mut c_void);
        assert_eq!(err, Z_DATA_ERROR);

        inflateBackEnd(&mut d_strm);
        free(small_window as *mut c_void);
        free(compressed as *mut c_void);
        free(original as *mut c_void);
        free(decompressed as *mut c_void);
    }
}

/* Raw deflate: a stored 0xA5, then a final fixed block that copies 3 bytes. */
struct raw_bits {
    data: [u8; 32],
    nbit: u32,
}

impl raw_bits {
    fn put(&mut self, mut val: u32, n: u32) {
        for _ in 0..n {
            if val & 1 != 0 {
                self.data[(self.nbit >> 3) as usize] |= 1 << (self.nbit & 7);
            }
            val >>= 1;
            self.nbit += 1;
        }
    }

    /* Huffman codes are packed most-significant bit first. */
    fn huff(&mut self, code: u32, n: u32) {
        for i in (0..n).rev() {
            self.put((code >> i) & 1, 1);
        }
    }

    fn size(&self) -> u32 {
        (self.nbit + 7) >> 3
    }
}

unsafe fn craft_stored_then_match(out: *mut u8, dist: u32) -> u32 {
    let mut b = raw_bits { data: [0; 32], nbit: 0 };

    b.put(0, 1);          /* BFINAL */
    b.put(0, 2);          /* stored */
    while b.nbit & 7 != 0 {
        b.put(0, 1);
    }
    b.put(1, 16);         /* LEN */
    b.put(0xffff ^ 1, 16); /* NLEN */
    b.put(0xa5, 8);

    b.put(1, 1);          /* final */
    b.put(1, 2);          /* fixed */
    b.huff(1, 7);         /* length symbol 257: 3 bytes, code 0000001 */
    b.huff(dist - 1, 5);  /* distance symbol, no extra bits for 1 or 2 */
    b.huff(0, 7);         /* end of block */

    let n: u32 = b.size();
    copy_nonoverlapping(b.data.as_ptr(), out, n as usize);
    n
}

unsafe fn inflate_back_raw(raw: *const u8, n: u32, pad: u32, decoded: *mut u8, produced: &mut u32) -> c_int {
    let window_bits: c_int = 15;
    let window = malloc(1 << window_bits) as *mut u8;
    let mut input: [u8; 96] = [0; 96];
    let mut strm: z_stream = zeroed();
    let mut out: output_state;
    let mut err: c_int;

    if window.is_null() {
        return Z_MEM_ERROR;
    }
    write_bytes(window, 0x5a, 1 << window_bits);
    copy_nonoverlapping(raw, input.as_mut_ptr(), n as usize);
    if pad != 0 {
        write_bytes(input.as_mut_ptr().add(n as usize), 0, pad as usize);
    }

    err = inflateBackInit(&mut strm, window_bits, window);
    if err != Z_OK {
        free(window as *mut c_void);
        return err;
    }
    strm.next_in = input.as_ptr();
    strm.avail_in = n + pad;
    out = output_state { buf: decoded, size: 64, pos: 0 };

    let desc = &raw mut strm;
    err = inflateBack(desc, Some(pull_all), desc as *mut c_void, Some(push_all), &raw mut out as *mut c_void);
    inflateBackEnd(desc);
    free(window as *mut c_void);
    *produced = out.pos as u32;
    err
}

/* One byte exists. A distance of 2 starts before that byte. Enough trailing
 * input is left that inflateBack() takes inflate_fast(), which used to treat
 * the byte already written in this window as history before the window. */
#[test]
fn inflate_back_distance_too_far_before_fast_path() {
    unsafe {
        let (mut raw, mut decoded): ([u8; 32], [u8; 64]) = ([0; 32], [0; 64]);
        let n: u32 = craft_stored_then_match(raw.as_mut_ptr(), 2);
        let mut produced: u32 = 0;

        assert_eq!(inflate_back_raw(raw.as_ptr(), n, 32, decoded.as_mut_ptr(), &mut produced), Z_DATA_ERROR);
    }
}

/* Same stream with too little input for inflate_fast(). 2.3.x only checked
 * this when INFLATE_STRICT was enabled; develop already checks it. */
#[test]
fn inflate_back_distance_too_far_on_slow_path() {
    unsafe {
        let (mut raw, mut decoded): ([u8; 32], [u8; 64]) = ([0; 32], [0; 64]);
        let n: u32 = craft_stored_then_match(raw.as_mut_ptr(), 2);
        let mut produced: u32 = 0;

        assert!(n < 15);
        assert_eq!(inflate_back_raw(raw.as_ptr(), n, 0, decoded.as_mut_ptr(), &mut produced), Z_DATA_ERROR);
    }
}

/* A distance that stays inside the bytes just written is valid on either path. */
#[test]
fn inflate_back_distance_match_inside_output() {
    unsafe {
        let (mut raw, mut decoded): ([u8; 32], [u8; 64]) = ([0; 32], [0; 64]);
        let n: u32 = craft_stored_then_match(raw.as_mut_ptr(), 1);
        let mut produced: u32 = 0;

        assert_eq!(inflate_back_raw(raw.as_ptr(), n, 32, decoded.as_mut_ptr(), &mut produced), Z_STREAM_END);
        assert_eq!(produced, 4);
        assert_eq!(decoded[0], 0xa5);
        assert_eq!(decoded[1], 0xa5);
        assert_eq!(decoded[2], 0xa5);
        assert_eq!(decoded[3], 0xa5);
    }
}
