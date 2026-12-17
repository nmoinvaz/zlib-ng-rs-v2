/* test_data_p.rs -- shared input data generators for tests and benchmarks
 * Copyright (C) 2025 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use std::ffi::{c_int, c_void};
use std::ptr::{copy_nonoverlapping, null_mut};
pub use test_data_type::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

#[inline]
unsafe fn append_raw(dest: *mut u8, size: usize, src: *const u8, mut len: usize) -> usize {
    if len > size {
        len = size;
    }
    if len == 0 {
        return 0;
    }
    copy_nonoverlapping(src, dest, len);
    len
}
#[inline]
unsafe fn append_str(dest: *mut u8, size: usize, src: &[u8]) -> usize {
    append_raw(dest, size, src.as_ptr(), src.len())
}
#[inline]
unsafe fn append_uint8_t(dest: *mut u8, size: usize, src: u8) -> usize {
    append_raw(dest, size, &src, 1)
}

const TEST_DATA_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/test/data");

/* Utility function to load file data from files in /test/data/
 * and loop the data over a bufsize buffer */
#[inline]
pub unsafe fn get_data_file(filename: &str, bufsize: usize) -> *mut u8 {
    /* Read file */
    let Ok(src) = std::fs::read(format!("{TEST_DATA_DIR}/{filename}")) else {
        return null_mut();
    };
    if src.is_empty() {
        return null_mut();
    }

    /* Buffer alloc */
    let buf = malloc(bufsize) as *mut u8;
    if buf.is_null() {
        return null_mut();
    }

    /* Loop until the buffer is filled */
    let mut total: usize = 0;
    while total < bufsize {
        let remaining_space: usize = bufsize - total;
        total += append_raw(buf.add(total), remaining_space, src.as_ptr(), src.len());
    }
    buf
}

/* English-like text: words drawn Zipf-style from a small vocabulary, with
   occasional novel words mutated from vocabulary ones. Repeated words become
   short-to-medium matches at text-like distances; novel words and word boundaries
   leave scattered literals. */
pub unsafe fn gen_text_data(bufsize: usize) -> *mut u8 {
    static letters: &[u8] = b"etaoinshrdlucmfwypvbgk";
    let mut vocab: [[u8; 12]; 128] = [[0; 12]; 128];
    let mut vlen: [u8; 128] = [0; 128];
    let mut rng: u32 = 0x7e47da7a;
    let buf = malloc(bufsize) as *mut u8;
    if buf.is_null() {
        return null_mut();
    }

    for w in 0..128 {
        rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
        vlen[w] = (3 + ((rng >> 16) % 8)) as u8;
        for c in 0..vlen[w] as usize {
            rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
            vocab[w][c] = letters[(rng >> 16) as usize % letters.len()];
        }
    }

    let mut pos: usize = 0;
    let mut words: u32 = 0;
    while pos < bufsize {
        /* AND of two 7-bit draws biases toward low ranks (Zipf-like) */
        rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
        let w = (((rng >> 16) & 127) & ((rng >> 22) & 127)) as usize;
        let mut word: [u8; 12];
        let len = vlen[w] as usize;
        word = vocab[w];
        rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
        if ((rng >> 16) % 6) == 0 {
            /* Novel word: mutate the tail into fresh literals */
            for c in if len > 4 { len - 4 } else { 1 }..len {
                rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
                word[c] = letters[(rng >> 16) as usize % letters.len()];
            }
        }
        pos += append_raw(buf.add(pos), bufsize - pos, word.as_ptr(), len);
        rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
        words += 1;
        if (words % 12) == 0 {
            pos += append_str(buf.add(pos), bufsize - pos, b".\n");
        } else if ((rng >> 16) % 16) == 0 {
            pos += append_str(buf.add(pos), bufsize - pos, b", ");
        } else {
            pos += append_uint8_t(buf.add(pos), bufsize - pos, b' ');
        }
    }
    if bufsize > 0 {
        *buf.add(bufsize - 1) = 0;
    }
    buf
}

/* A rotating pool of eight 3..8-byte random patterns emitted in random order.
   Re-emitted patterns become short back-references at small distances that
   frequently chain match-to-match; pool refreshes and separator bytes leave short
   literal runs; ~1/16 of iterations emit a dist=1 RLE run. */
unsafe fn gen_short_match_data(bufsize: usize) -> *mut u8 {
    let buf = malloc(bufsize) as *mut u8;
    if buf.is_null() {
        return null_mut();
    }

    let mut rng: u32 = 0xc001cafe;
    let mut i: usize = 0;
    let mut pool: [[u8; 8]; 8] = [[0; 8]; 8];
    let mut plens: [u8; 8] = [0; 8];

    for s in 0..8 {
        rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
        plens[s] = (3 + ((rng >> 16) % 6)) as u8;
        for j in 0..plens[s] as usize {
            rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
            pool[s][j] = (rng >> 24) as u8;
        }
    }

    while i < bufsize {
        rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
        let r: u32 = (rng >> 16) & 0xF;
        let slot = ((rng >> 20) & 7) as usize;
        if r == 0 {
            /* RLE run: one byte repeated, matched at dist=1 */
            rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
            let b = (rng >> 24) as u8;
            let run = 6 + ((rng >> 16) % 18) as usize;
            let mut j: usize = 0;
            while j < run && i < bufsize {
                *buf.add(i) = b;
                i += 1;
                j += 1;
            }
        } else if r <= 2 {
            /* Refresh a pool slot with a fresh pattern and emit it: literals */
            rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
            plens[slot] = (3 + ((rng >> 16) % 6)) as u8;
            for j in 0..plens[slot] as usize {
                rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
                pool[slot][j] = (rng >> 24) as u8;
                if i < bufsize {
                    *buf.add(i) = pool[slot][j];
                    i += 1;
                }
            }
        } else if r == 3 {
            /* Separator literal */
            rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
            *buf.add(i) = (rng >> 24) as u8;
            i += 1;
        } else {
            /* Re-emit a pool pattern: a short match, often chaining */
            let mut j: usize = 0;
            while j < plens[slot] as usize && i < bufsize {
                *buf.add(i) = pool[slot][j];
                i += 1;
                j += 1;
            }
        }
    }
    buf
}

/* Random bytes over a 4-symbol (DNA base) alphabet. Nearly every 3-byte prefix
   collides, so hash chains grow very long while matches stay short. Stresses the
   longest_match short-match path with deep chain walks. */
unsafe fn gen_dna_data(bufsize: usize) -> *mut u8 {
    static bases: [u8; 4] = [b'A', b'C', b'G', b'T'];
    let buf = malloc(bufsize) as *mut u8;
    if buf.is_null() {
        return null_mut();
    }
    let mut rng: u32 = 0x01234567;
    for i in 0..bufsize {
        rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
        *buf.add(i) = bases[((rng >> 24) & 3) as usize];
    }
    buf
}

#[inline]
fn clamp_uint8_t(v: c_int) -> u8 {
    (if v < 0 { 0 } else if v > 0xFF { 0xFF } else { v }) as u8
}

/* Pseudorandom incompressible bytes. Forces deflate into stored blocks, exercising
   the inflate literal-byte path with no chunk copies. */
pub unsafe fn gen_random_data(bufsize: usize) -> *mut u8 {
    let buf = malloc(bufsize) as *mut u8;
    if buf.is_null() {
        return null_mut();
    }
    let mut rng: u32 = 0xdeadbeef;
    for i in 0..bufsize {
        rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
        *buf.add(i) = (rng >> 24) as u8;
    }
    buf
}

/* High-entropy literals from mostly the AND of two uniform bytes (~6.5 bits per
   byte). Deflate emits coded blocks (ratio ~1.1) with few matches. */
unsafe fn gen_literals_data(bufsize: usize) -> *mut u8 {
    let buf = malloc(bufsize) as *mut u8;
    if buf.is_null() {
        return null_mut();
    }
    let mut rng: u32 = 0x600dd1ce;
    for i in 0..bufsize {
        rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
        let a = (rng >> 24) as u8;
        rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
        /* 1/4 of bytes stay fully random to break up 3-byte repeats that
           deflate would otherwise turn into incidental matches at level 9 */
        *buf.add(i) = if (rng >> 8) & 3 != 0 { a & (rng >> 24) as u8 } else { a };
    }
    buf
}

/* Object-archive-like binary interleaving machine-code-like flat literals,
   24-byte records that match at stride distances, and zero padding. Deflate emits
   coded blocks at ratio ~2.7 where ~80% of the symbols are literals. */
unsafe fn gen_mixed_data(bufsize: usize) -> *mut u8 {
    let buf = malloc(bufsize) as *mut u8;
    if buf.is_null() {
        return null_mut();
    }
    let mut rng: u32 = 0xb1a5b1a5;
    let mut pos: usize = 0;
    let mut rec: [u8; 24] = [0; 24];
    for i in 0..24 {
        rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
        rec[i] = (rng >> 16) as u8;
    }
    while pos < bufsize {
        rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
        let kind: u32 = (rng >> 16) % 100;
        if kind < 86 {
            /* Code-like: flat literal run, then sometimes a short self-copy.
               Run lengths roughly follow the run histogram of real machine
               code (head at 1-2 plus a 17-64 tail, mean ~6). */
            rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
            let r: u32 = (rng >> 16) & 15;
            let run: usize = (if r < 4 { 1 + ((rng >> 20) & 1) }
                              else if r < 8 { 3 + ((rng >> 20) & 1) }
                              else if r < 12 { 5 + ((rng >> 20) & 3) }
                              else if r < 14 { 9 + ((rng >> 20) & 7) }
                              else { 17 + ((rng >> 20) % 48) }) as usize;
            let mut j: usize = 0;
            while j < run && pos < bufsize {
                rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
                let a = (rng >> 16) as u8;
                rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
                *buf.add(pos) = a & (rng >> 16) as u8;
                pos += 1;
                j += 1;
            }
            rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
            if pos < 16 || pos >= bufsize || (rng >> 16) & 1 != 0 {
                continue;
            }
            rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
            let length: usize = 4 + ((rng >> 16) % 14) as usize;
            rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
            let maxd: usize = if pos < 4096 { pos } else { 4096 };
            let dist: usize = if maxd > 8 { 8 + ((rng >> 16) as usize % (maxd - 7)) } else { pos };
            let start: usize = pos - dist;
            let mut i: usize = 0;
            while i < length && pos < bufsize {
                *buf.add(pos) = *buf.add(start + i);
                i += 1;
                pos += 1;
            }
        } else if kind < 96 {
            /* Symbol-table-like: 24-byte records, a few varying bytes each */
            rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
            let nrec: usize = 2 + ((rng >> 16) % 4) as usize;
            let mut r2: usize = 0;
            while r2 < nrec && pos + 24 <= bufsize {
                copy_nonoverlapping(rec.as_ptr(), buf.add(pos), 24);
                rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
                let nvary: usize = 3 + ((rng >> 16) & 1) as usize;
                for _ in 0..nvary {
                    rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
                    *buf.add(pos + ((rng >> 16) % 24) as usize) = (rng >> 8) as u8;
                }
                pos += 24;
                r2 += 1;
            }
        } else {
            /* Zero padding, long dist-1 runs */
            rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
            let mut z: usize = 64 + ((rng >> 16) % 384) as usize;
            if z > bufsize - pos {
                z = bufsize - pos;
            }
            buf.add(pos).write_bytes(0, z);
            pos += z;
        }
    }
    buf
}

/* RGB photo-like pixels at a fixed row width: smooth gradients with per-pixel
   noise. Yields short matches at dist=3 (RGB stride) and longer inter-row matches;
   deflate emits scattered literals between them. */
unsafe fn gen_realistic_rgb_data(bufsize: usize) -> *mut u8 {
    let buf = malloc(bufsize) as *mut u8;
    if buf.is_null() {
        return null_mut();
    }

    let pixels: usize = bufsize / 3;
    let width = (if pixels >= 256 { 256 } else { pixels }) as u32;
    let height = (if width > 0 { pixels / width as usize } else { 0 }) as u32;
    if height == 0 {
        buf.write_bytes(0, bufsize);
        return buf;
    }

    let mut seed: u32 = 0x12345678;
    for y in 0..height {
        for x in 0..width {
            let idx: usize = (y as usize * width as usize + x as usize) * 3;
            /* Diagonal gradient as base color */
            let base_r = ((x + y) * 179 / (width + height)) as u8;
            let base_g = ((x * 2 + y) * 131 / (width + height)) as u8;
            let base_b = (y * 241 / height) as u8;
            /* Simple xorshift noise, +/- 15 levels */
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let noise: c_int = (seed & 0x1F) as c_int - 15;
            *buf.add(idx) = clamp_uint8_t(base_r as c_int + noise);
            *buf.add(idx + 1) = clamp_uint8_t(base_g as c_int + (noise >> 1));
            *buf.add(idx + 2) = clamp_uint8_t(base_b as c_int - noise);
        }
    }
    let filled: usize = width as usize * height as usize * 3;
    if filled < bufsize {
        buf.add(filled).write_bytes(0, bufsize - filled);
    }
    buf
}

/* RGB pixels arranged as three solid R/G/B stripes. Yields long matches at dist=3
   within each stripe and large back-references across the stripe boundaries. */
unsafe fn gen_striped_rgb_data(bufsize: usize) -> *mut u8 {
    let buf = malloc(bufsize) as *mut u8;
    if buf.is_null() {
        return null_mut();
    }

    let pixels: usize = bufsize / 3;
    let red_stop: usize = pixels / 3;
    let blue_stop: usize = 2 * pixels / 3;

    for i in 0..red_stop {
        let x = 3 * i;
        *buf.add(x) = 255;
        *buf.add(x + 1) = 0;
        *buf.add(x + 2) = 0;
    }
    for i in red_stop..blue_stop {
        let x = 3 * i;
        *buf.add(x) = 0;
        *buf.add(x + 1) = 255;
        *buf.add(x + 2) = 0;
    }
    for i in blue_stop..pixels {
        let x = 3 * i;
        *buf.add(x) = 0;
        *buf.add(x + 1) = 0;
        *buf.add(x + 2) = 255;
    }
    let filled: usize = pixels * 3;
    if filled < bufsize {
        buf.add(filled).write_bytes(0, bufsize - filled);
    }
    buf
}

/* Generate logfile test data by looping dnf5.log over the buffer. */
#[inline]
unsafe fn get_logfile_data(bufsize: usize) -> *mut u8 {
    get_data_file("dnf5.log", bufsize)
}

/* Each variant targets a distinct shape of deflate stream. */
#[allow(dead_code)]
#[derive(Clone, Copy)]
pub enum test_data_type {
    TEST_DATA_TEXT = 0,         /* mixed literals + short/medium matches */
    TEST_DATA_SHORT_MATCH,      /* many short back-references */
    TEST_DATA_DNA,              /* 4-symbol alphabet, dense chains + short matches */
    TEST_DATA_RANDOM,           /* incompressible, deflate uses stored blocks */
    TEST_DATA_LITERALS,         /* high-entropy literals, coded blocks, few matches */
    TEST_DATA_MIXED,            /* binary-like literal runs + medium matches */
    TEST_DATA_REALISTIC_RGB,    /* RGB photo, short matches at dist=3 */
    TEST_DATA_STRIPED_RGB,      /* solid R/G/B stripes, long dist=3 matches */
    TEST_DATA_LOGFILE,          /* Real logfile: dnf5.log */
    TEST_DATA_COUNT,
}

#[allow(dead_code)]
#[inline]
pub fn test_data_type_name(data_type: c_int) -> Option<&'static str> {
    match data_type {
        t if t == TEST_DATA_TEXT as c_int => Some("text"),
        t if t == TEST_DATA_SHORT_MATCH as c_int => Some("short_match"),
        t if t == TEST_DATA_DNA as c_int => Some("dna"),
        t if t == TEST_DATA_RANDOM as c_int => Some("random"),
        t if t == TEST_DATA_LITERALS as c_int => Some("literals"),
        t if t == TEST_DATA_MIXED as c_int => Some("mixed"),
        t if t == TEST_DATA_REALISTIC_RGB as c_int => Some("realistic_rgb"),
        t if t == TEST_DATA_STRIPED_RGB as c_int => Some("striped_rgb"),
        t if t == TEST_DATA_LOGFILE as c_int => Some("logfile"),
        _ => None,
    }
}

pub unsafe fn gen_test_data(data_type: test_data_type, bufsize: usize) -> *mut u8 {
    match data_type {
        TEST_DATA_TEXT => gen_text_data(bufsize),
        TEST_DATA_SHORT_MATCH => gen_short_match_data(bufsize),
        TEST_DATA_DNA => gen_dna_data(bufsize),
        TEST_DATA_RANDOM => gen_random_data(bufsize),
        TEST_DATA_LITERALS => gen_literals_data(bufsize),
        TEST_DATA_MIXED => gen_mixed_data(bufsize),
        TEST_DATA_REALISTIC_RGB => gen_realistic_rgb_data(bufsize),
        TEST_DATA_STRIPED_RGB => gen_striped_rgb_data(bufsize),
        TEST_DATA_LOGFILE => get_logfile_data(bufsize),
        TEST_DATA_COUNT => null_mut(),
    }
}
