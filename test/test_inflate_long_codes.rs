/* test_inflate_long_codes.rs - Test inflate_fast() refills with the longest codes deflate allows */

use std::ffi::c_int;
use std::mem::zeroed;
use z::zlib::*;
use z::zutil::{MAX_BITS, MAX_DIST_EXTRA_BITS, MAX_LEN_ROOT_BITS, MAX_WBITS};

const LITLEN_COUNT: usize = 286;
const DIST_COUNT: usize = 30;
const CODELEN_COUNT: usize = 19;
const END_BLOCK: usize = 256;

/* Literals grouped by code length, the long ones need a second level table lookup */
const LIT_SHORT: usize = b'A' as usize; /* 1 to MAX_LEN_ROOT_BITS - 2 bits, one literal for each length */
const LIT_ROOT: usize = b'a' as usize;  /* MAX_LEN_ROOT_BITS bits */
const LIT_LONG: usize = 0x80;           /* MAX_BITS bits */

const ROOT_BITS: usize = MAX_LEN_ROOT_BITS as usize;
const SHORT_COUNT: usize = ROOT_BITS - 2;
const ROOT_COUNT: usize = 3;
const LONG_COUNT: usize = (1 << (MAX_BITS - ROOT_BITS)) - 4;

const WINDOW_SIZE: usize = 1 << MAX_WBITS;

/* Length or distance symbol with its base value and number of extra bits */
struct extra_sym {
    sym: usize,
    base: u32,
    extra_bits: u32,
}

static len_3: extra_sym = extra_sym { sym: 257, base: 3, extra_bits: 0 };
static len_195: extra_sym = extra_sym { sym: 283, base: 195, extra_bits: 5 };
static len_258: extra_sym = extra_sym { sym: 285, base: 258, extra_bits: 0 };
static dist_1: extra_sym = extra_sym { sym: 0, base: 1, extra_bits: 0 };
static dist_24577: extra_sym = extra_sym { sym: 29, base: 24577, extra_bits: MAX_DIST_EXTRA_BITS as u32 };

/* Writes a dynamic block along with the output that is expected from it */
#[derive(Clone)]
struct long_code_stream {
    compr: Vec<u8>,
    plain: Vec<u8>,
    litlen_lens: [u8; LITLEN_COUNT],
    dist_lens: [u8; DIST_COUNT],
    codelen_lens: [u8; CODELEN_COUNT],
    litlen_codes: [u32; LITLEN_COUNT],
    dist_codes: [u32; DIST_COUNT],
    codelen_codes: [u32; CODELEN_COUNT],
    hold: u64,
    bits: u32,
}

impl long_code_stream {
    fn new() -> long_code_stream {
        let mut s = long_code_stream {
            compr: Vec::new(),
            plain: Vec::new(),
            litlen_lens: [0; LITLEN_COUNT],
            dist_lens: [0; DIST_COUNT],
            codelen_lens: [0; CODELEN_COUNT],
            litlen_codes: [0; LITLEN_COUNT],
            dist_codes: [0; DIST_COUNT],
            codelen_codes: [0; CODELEN_COUNT],
            hold: 0,
            bits: 0,
        };

        /* Code lengths 1 to MAX_LEN_ROOT_BITS - 2 leave four codes of MAX_LEN_ROOT_BITS */
        for i in 0..SHORT_COUNT {
            s.litlen_lens[LIT_SHORT + i] = (i + 1) as u8;
        }
        /* Three of them are literals and the long codes share the last one as their prefix */
        for i in 0..ROOT_COUNT {
            s.litlen_lens[LIT_ROOT + i] = ROOT_BITS as u8;
        }
        for i in 0..LONG_COUNT {
            s.litlen_lens[LIT_LONG + i] = MAX_BITS as u8;
        }
        s.litlen_lens[END_BLOCK] = MAX_BITS as u8;
        s.litlen_lens[len_3.sym] = MAX_BITS as u8;
        s.litlen_lens[len_195.sym] = MAX_BITS as u8;
        s.litlen_lens[len_258.sym] = MAX_BITS as u8;

        /* Code lengths 1 to MAX_BITS - 1 leave two distance codes of MAX_BITS */
        for i in 0..MAX_BITS - 1 {
            s.dist_lens[i] = (i + 1) as u8;
        }
        s.dist_lens[dist_24577.sym - 1] = MAX_BITS as u8;
        s.dist_lens[dist_24577.sym] = MAX_BITS as u8;

        /* Code lengths 0 to 15 get a 4-bit code each, so repeat codes are not needed */
        for i in 0..=MAX_BITS {
            s.codelen_lens[i] = 4;
        }

        make_codes(&s.litlen_lens, &mut s.litlen_codes);
        make_codes(&s.dist_lens, &mut s.dist_codes);
        make_codes(&s.codelen_lens, &mut s.codelen_codes);

        s.put_header();
        s
    }

    fn literal(&mut self, sym: usize) {
        self.put_bits(self.litlen_codes[sym], self.litlen_lens[sym] as u32);
        self.plain.push(sym as u8);
    }

    /* Extra bits are either all set or all clear */
    fn r#match(&mut self, len: &extra_sym, dist: &extra_sym, extra_set: bool) {
        let len_extra: u32 = if extra_set { (1 << len.extra_bits) - 1 } else { 0 };
        let dist_extra: u32 = if extra_set { (1 << dist.extra_bits) - 1 } else { 0 };

        self.put_bits(self.litlen_codes[len.sym], self.litlen_lens[len.sym] as u32);
        self.put_bits(len_extra, len.extra_bits);
        self.put_bits(self.dist_codes[dist.sym], self.dist_lens[dist.sym] as u32);
        self.put_bits(dist_extra, dist.extra_bits);

        let from: usize = self.plain.len() - (dist.base + dist_extra) as usize;
        for i in 0..(len.base + len_extra) as usize {
            let value: u8 = self.plain[from + i];
            self.plain.push(value);
        }
    }

    /* Bit offset of the next symbol within its byte */
    fn phase(&self) -> u32 {
        self.bits
    }

    fn finish(&mut self) {
        self.put_bits(self.litlen_codes[END_BLOCK], self.litlen_lens[END_BLOCK] as u32);
        if self.bits > 0 {
            self.compr.push(self.hold as u8);
        }
    }

    fn put_bits(&mut self, value: u32, count: u32) {
        self.hold |= (value as u64) << self.bits;
        self.bits += count;
        while self.bits >= 8 {
            self.compr.push(self.hold as u8);
            self.hold >>= 8;
            self.bits -= 8;
        }
    }

    fn put_header(&mut self) {
        static order: [usize; CODELEN_COUNT] = [
            16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15
        ];

        self.put_bits(1, 1);    /* Last block */
        self.put_bits(2, 2);    /* Dynamic codes */
        self.put_bits(LITLEN_COUNT as u32 - 257, 5);
        self.put_bits(DIST_COUNT as u32 - 1, 5);
        self.put_bits(CODELEN_COUNT as u32 - 4, 4);
        for i in 0..CODELEN_COUNT {
            self.put_bits(self.codelen_lens[order[i]] as u32, 3);
        }
        for i in 0..LITLEN_COUNT {
            let len = self.litlen_lens[i] as usize;
            self.put_bits(self.codelen_codes[len], self.codelen_lens[len] as u32);
        }
        for i in 0..DIST_COUNT {
            let len = self.dist_lens[i] as usize;
            self.put_bits(self.codelen_codes[len], self.codelen_lens[len] as u32);
        }
    }
}

/* Assign canonical codes, bit reversed since codes are sent starting from their top bit */
fn make_codes(lens: &[u8], codes: &mut [u32]) {
    let mut next_code: [u32; MAX_BITS + 1] = [0; MAX_BITS + 1];
    let mut code: u32 = 0;

    for len in 1..=MAX_BITS {
        next_code[len] = code;
        for i in 0..lens.len() {
            code += (lens[i] as usize == len) as u32;
        }
        code <<= 1;
    }
    for i in 0..lens.len() {
        codes[i] = 0;
        if lens[i] == 0 {
            continue;
        }
        code = next_code[lens[i] as usize];
        next_code[lens[i] as usize] += 1;
        for bit in 0..lens[i] {
            codes[i] |= ((code >> bit) & 1) << (lens[i] - 1 - bit);
        }
    }
}

/* Literal whose code has the given number of bits */
fn literal_sym(bits: usize) -> usize {
    if bits == MAX_BITS {
        return LIT_LONG;
    }
    if bits == ROOT_BITS {
        return LIT_ROOT;
    }
    LIT_SHORT + bits - 1
}

/* Every literal code length that the block has */
fn literal_bits() -> Vec<usize> {
    let mut bits: Vec<usize> = Vec::new();

    for i in 1..=SHORT_COUNT {
        bits.push(i);
    }
    bits.push(ROOT_BITS);
    bits.push(MAX_BITS);
    bits
}

unsafe fn inflate_check(stream: &long_code_stream, slack: usize, trace: &str) {
    let mut uncompr: Vec<u8> = vec![0; stream.plain.len() + slack];
    let mut strm: z_stream = zeroed();
    let mut err: c_int;

    err = inflateInit2(&mut strm, -MAX_WBITS);
    assert_eq!(err, Z_OK, "{trace}, slack: {slack}");

    strm.next_in = stream.compr.as_ptr();
    strm.avail_in = stream.compr.len() as u32;
    strm.next_out = uncompr.as_mut_ptr();
    strm.avail_out = uncompr.len() as u32;

    err = inflate(&mut strm, Z_NO_FLUSH);
    assert_eq!(err, Z_STREAM_END, "{trace}, slack: {slack}");
    assert_eq!(strm.total_out as usize, stream.plain.len(), "{trace}, slack: {slack}");

    err = inflateEnd(&mut strm);
    assert_eq!(err, Z_OK, "{trace}, slack: {slack}");

    assert!(uncompr[..stream.plain.len()] == stream.plain[..], "{trace}, slack: {slack}");
}

/* Parameters are the code lengths of the two literals in front of the match */
unsafe fn r#match(window: &long_code_stream, first_bits: usize, second_bits: usize) {
    let first: usize = literal_sym(first_bits);
    let second: usize = literal_sym(second_bits);

    for phase in 0..8 {
        let trace = format!("first{first_bits}_second{second_bits}, phase: {phase}");
        let mut stream: long_code_stream = window.clone();

        /* Shift where the refills fall relative to the symbols that follow */
        while stream.phase() != phase {
            stream.literal(LIT_SHORT);
        }
        /* A match ends a loop iteration in inflate_fast(), so the next symbol starts one */
        stream.r#match(&len_3, &dist_1, false);

        stream.literal(first);
        stream.literal(second);
        /* Longest length and distance codes with the most extra bits, all of them set */
        stream.r#match(&len_195, &dist_24577, true);
        /* Its code starts with all ones, which a table lookup that is short on bits misreads */
        stream.literal(LIT_LONG);

        /* Leave enough input for inflate_fast() to decode the symbols above */
        for i in 0..16 {
            stream.literal(LIT_ROOT + i % ROOT_COUNT);
        }
        stream.finish();

        /* The remaining output is too small for inflate_fast(), so inflate_fast_safe() runs */
        inflate_check(&stream, 0, &trace);
        inflate_check(&stream, 1024, &trace);
    }
}

#[test]
fn inflate_long_codes_match() {
    let mut window = long_code_stream::new();

    /* Fill the window with runs of different bytes, so a wrong distance copies other data */
    let mut i: usize = 0;
    while window.plain.len() < WINDOW_SIZE {
        window.literal(LIT_SHORT + i % SHORT_COUNT);
        window.r#match(&len_258, &dist_1, false);
        i += 1;
    }

    for first in literal_bits() {          /* first literal */
        for second in literal_bits() {     /* second literal */
            unsafe { r#match(&window, first, second) };
        }
    }
}
