/* test_inflate_far_distance.rs - Test inflate of matches near the window limit with small output buffers */

use std::ffi::c_int;
use std::mem::zeroed;
use z::zlib::*;
use z::zutil::MAX_WBITS;

/* zlib-ng's deflate never emits a distance above 32506, so the stream here is a fixed Huffman block built
   by hand. Other encoders, libdeflate among them, emit distances up to 32768. */

const WSIZE: u32 = 32768;

#[derive(Default)]
struct bit_writer {
    out: Vec<u8>,
    buf: u64,
    cnt: u32,
}

impl bit_writer {
    fn bits(&mut self, val: u32, n: u32) {
        self.buf |= (val as u64) << self.cnt;
        self.cnt += n;
        while self.cnt >= 8 {
            self.out.push(self.buf as u8);
            self.buf >>= 8;
            self.cnt -= 8;
        }
    }

    /* Huffman codes go out most significant bit first */
    fn huff(&mut self, code: u32, len: u32) {
        let mut rev: u32 = 0;
        for i in 0..len {
            rev |= ((code >> i) & 1) << (len - 1 - i);
        }
        self.bits(rev, len);
    }

    fn align(&mut self) {
        if self.cnt != 0 {
            self.bits(0, 8 - self.cnt);
        }
    }
}

static len_base: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59,
                              67, 83, 99, 115, 131, 163, 195, 227, 258];
static len_extra: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4,
                              5, 5, 5, 5, 0];
static dist_base: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385,
                               513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
static dist_extra: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10,
                               10, 11, 11, 12, 12, 13, 13];

struct far_stream {
    expected: Vec<u8>,
    bw: bit_writer,
    seed: u32,
}

impl far_stream {
    fn new() -> far_stream {
        far_stream { expected: Vec::new(), bw: bit_writer::default(), seed: 1 }
    }

    fn next_byte(&mut self) -> u8 {
        self.seed = self.seed.wrapping_mul(1103515245).wrapping_add(12345);
        (self.seed >> 16) as u8
    }

    fn literal(&mut self, c: u8) {
        if c < 144 {
            self.bw.huff(0x30 + c as u32, 8);
        } else {
            self.bw.huff(0x190 + c as u32 - 144, 9);
        }
        self.expected.push(c);
    }

    fn r#match(&mut self, len: u32, dist: u32) {
        let mut lc: usize = 28;
        while len_base[lc] as u32 > len {
            lc -= 1;
        }
        let sym: u32 = 257 + lc as u32;
        if sym < 280 {
            self.bw.huff(sym - 256, 7);
        } else {
            self.bw.huff(0xc0 + sym - 280, 8);
        }
        self.bw.bits(len - len_base[lc] as u32, len_extra[lc] as u32);

        let mut dc: usize = 29;
        while dist_base[dc] as u32 > dist {
            dc -= 1;
        }
        self.bw.huff(dc as u32, 5);
        self.bw.bits(dist - dist_base[dc] as u32, dist_extra[dc] as u32);

        /* Byte at a time, the reference semantics for an overlapped copy */
        for _ in 0..len {
            self.expected.push(self.expected[self.expected.len() - dist as usize]);
        }
    }

    fn end_block(&mut self) {
        self.bw.huff(0, 7);
        self.bw.align();
    }
}

/* A stored block fills the window with incompressible bytes. A fixed block then follows each short match,
   whose tail stores may run past its end, with a match that reaches back to the far edge of the window. */
fn build_stream() -> (Vec<u8>, Vec<u8>) {
    static short_len: [u32; 5] = [3, 9, 17, 4, 40];
    static short_dist: [u32; 5] = [2, 3, 5, 20, 7];
    let mut fs = far_stream::new();

    fs.bw.bits(0, 1);
    fs.bw.bits(0, 2);
    fs.bw.align();
    fs.bw.bits(WSIZE & 0xffff, 16);
    fs.bw.bits(!WSIZE & 0xffff, 16);
    for _ in 0..WSIZE {
        let c: u8 = fs.next_byte();
        fs.bw.bits(c as u32, 8);
        fs.expected.push(c);
    }

    fs.bw.bits(1, 1);
    fs.bw.bits(1, 2);
    for dist in WSIZE - 96..=WSIZE {
        for s in 0..short_len.len() {
            let c: u8 = fs.next_byte();
            fs.literal(c);
            fs.r#match(short_len[s], short_dist[s]);
            fs.r#match(if (dist + s as u32) % 4 == 0 { 258 } else { 3 + (dist + s as u32) % 61 }, dist);
        }
    }
    fs.end_block();

    (fs.bw.out, fs.expected)
}

unsafe fn chunked_output(param: usize) {
    let (compr, expected) = build_stream();

    let chunk: usize = if param != 0 { param } else { expected.len() };
    let mut out: Vec<u8> = vec![0; expected.len() + chunk];

    let mut strm: z_stream = zeroed();
    assert_eq!(inflateInit2(&mut strm, -MAX_WBITS), Z_OK);
    strm.next_in = compr.as_ptr();
    strm.avail_in = compr.len() as u32;

    let mut err: c_int = Z_OK;
    let mut produced: usize = 0;
    while err == Z_OK {
        strm.next_out = out.as_mut_ptr().add(produced);
        strm.avail_out = chunk as u32;
        err = inflate(&mut strm, Z_NO_FLUSH);
        produced = strm.total_out as usize;
        assert!(produced <= expected.len());
    }
    assert_eq!(err, Z_STREAM_END);
    assert_eq!(inflateEnd(&mut strm), Z_OK);
    assert_eq!(produced, expected.len());

    let mut first: usize = 0;
    while first < produced && out[first] == expected[first] {
        first += 1;
    }
    assert_eq!(first, produced, "first mismatch at byte {} of {} with {}-byte output buffers", first, produced, chunk);
}

/* 0 decodes into one buffer. Smaller buffers leave the history in the window, so far matches take
   the window copies of inflate_fast and of the slow path. */
#[test]
fn inflate_far_distance_chunked_output() {
    for param in [0, 1, 7, 64, 300, 1000, 4096, 16384, 32767] {
        unsafe { chunked_output(param) };
    }
}
