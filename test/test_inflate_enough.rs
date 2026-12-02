/* test_inflate_enough.rs - Test inflate with the largest code tables that a dynamic block can need */

use std::ffi::{c_int, c_ulong};
use std::mem::zeroed;
use z::zlib::*;
use z::zutil::MAX_WBITS;

/* Bit that zlibCompileFlags() sets when the library is built with PKZIP_BUG_WORKAROUND */
const PKZIP_BUG_WORKAROUND_FLAG: c_ulong = 1 << 20;

const CODELEN_COUNT: usize = 19;
const END_BLOCK: usize = 256;

#[derive(Default)]
struct bit_writer {
    bytes: Vec<u8>,
    used: u32,          /* bits used in the last byte */
}

impl bit_writer {
    /* Least significant bit first, for header fields */
    fn put(&mut self, value: u32, count: u32) {
        for i in 0..count {
            if self.used == 0 {
                self.bytes.push(0);
            }
            *self.bytes.last_mut().unwrap() |= (((value >> i) & 1) << self.used) as u8;
            self.used = (self.used + 1) & 7;
        }
    }

    /* Most significant bit first, for Huffman codes */
    fn put_code(&mut self, code: u32, len: u32) {
        for i in (0..len).rev() {
            self.put((code >> i) & 1, 1);
        }
    }
}

fn make_codes(lens: &[u8]) -> Vec<u32> {
    let mut count: [u32; 16] = [0; 16];
    let mut next: [u32; 16] = [0; 16];
    let mut code: u32 = 0;
    let mut codes: Vec<u32> = vec![0; lens.len()];

    for i in 0..lens.len() {
        count[lens[i] as usize] += 1;
    }
    count[0] = 0;
    for bits in 1..=15 {
        code = (code + count[bits - 1]) << 1;
        next[bits] = code;
    }
    for i in 0..lens.len() {
        if lens[i] != 0 {
            codes[i] = next[lens[i] as usize];
            next[lens[i] as usize] += 1;
        }
    }
    codes
}

/* Final dynamic block that holds only an end-of-block code */
fn make_block(litlen_lens: &[u8], dist_lens: &[u8]) -> Vec<u8> {
    static order: [c_int; CODELEN_COUNT] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
    let litlen_codes: Vec<u32> = make_codes(litlen_lens);
    let mut bw = bit_writer::default();

    bw.put(1, 1);       /* last block */
    bw.put(2, 2);       /* dynamic codes */
    bw.put(litlen_lens.len() as u32 - 257, 5);
    bw.put(dist_lens.len() as u32 - 1, 5);
    bw.put(CODELEN_COUNT as u32 - 4, 4);
    /* Code lengths 0 to 15 get a 4-bit code each, so repeat codes are not needed */
    for i in 0..CODELEN_COUNT {
        bw.put(if order[i] < 16 { 4 } else { 0 }, 3);
    }
    for len in litlen_lens {
        bw.put_code(*len as u32, 4);
    }
    for len in dist_lens {
        bw.put_code(*len as u32, 4);
    }
    bw.put_code(litlen_codes[END_BLOCK], litlen_lens[END_BLOCK] as u32);
    bw.bytes
}

fn append(lens: &mut Vec<u8>, count: usize, len: u8) {
    lens.resize(lens.len() + count, len);
}

/* The workaround permits 288 literal/length and 32 distance codes. Without it inflate rejects the
   block for having too many symbols. */
unsafe fn inflate_tables(litlen_lens: &[u8], dist_lens: &[u8]) {
    if cfg!(feature = "s390_dfltcc_inflate") {
        println!("DFLTCC decodes the block in hardware");
        return;
    }
    let compr: Vec<u8> = make_block(litlen_lens, dist_lens);
    let mut out: [u8; 16] = [0; 16];
    let mut strm: z_stream = zeroed();
    let mut err: c_int;

    err = inflateInit2(&mut strm, -MAX_WBITS);
    assert_eq!(err, Z_OK);
    strm.next_in = compr.as_ptr();
    strm.avail_in = compr.len() as u32;
    strm.next_out = out.as_mut_ptr();
    strm.avail_out = size_of_val(&out) as u32;

    err = inflate(&mut strm, Z_FINISH);
    if zlibCompileFlags() & PKZIP_BUG_WORKAROUND_FLAG != 0 {
        assert_eq!(err, Z_STREAM_END);
    } else {
        assert_eq!(err, Z_DATA_ERROR);
    }

    err = inflateEnd(&mut strm);
    assert_eq!(err, Z_OK);
}

/* Worst case for ENOUGH_LENS: "enough 288 11 15" gives 2342 entries. Five short codes leave 1/32 of the
   code space for 283 codes of 12 to 15 bits. */
#[test]
fn inflate_enough_lens() {
    let mut litlen_lens: Vec<u8> = Vec::new();
    let mut dist_lens: Vec<u8> = Vec::new();

    for len in 1..=5 {
        append(&mut litlen_lens, 1, len);
    }
    append(&mut litlen_lens, 3, 12);
    append(&mut litlen_lens, 221, 13);
    append(&mut litlen_lens, 57, 14);
    append(&mut litlen_lens, 2, 15);
    append(&mut dist_lens, 32, 5);
    unsafe { inflate_tables(&litlen_lens, &dist_lens) };
}

/* Worst case for ENOUGH_DISTS: "enough 32 9 15" gives 594 entries. Six short codes leave 1/64 of the
   code space for 26 codes of 10 to 15 bits. */
#[test]
fn inflate_enough_dists() {
    let mut litlen_lens: Vec<u8> = vec![0; 257];
    let mut dist_lens: Vec<u8> = Vec::new();

    litlen_lens[0] = 1;
    litlen_lens[END_BLOCK] = 1;
    for len in 1..=6 {
        append(&mut dist_lens, 1, len);
    }
    append(&mut dist_lens, 11, 10);
    append(&mut dist_lens, 9, 11);
    append(&mut dist_lens, 1, 12);
    append(&mut dist_lens, 1, 13);
    append(&mut dist_lens, 4, 15);
    unsafe { inflate_tables(&litlen_lens, &dist_lens) };
}
