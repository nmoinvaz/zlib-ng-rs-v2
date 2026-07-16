/* maketrees.rs -- output static huffman trees
 * Copyright (C) 1995-2017 Jean-loup Gailly
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::ffi::{c_int, c_uchar};
use z::Assert;
use z::deflate::*;
use z::deflate_p::*;
use z::trees::*;
use z::zutil::*;

static mut static_ltree: [ct_data; L_CODES + 2] = [ct(0, 0); L_CODES + 2];
/* The static literal tree. Since the bit lengths are imposed, there is no
 * need for the L_CODES extra codes used during heap construction. However
 * The codes 286 and 287 are needed to build a canonical tree (see zng_tr_init).
 */

static mut static_dtree: [ct_data; D_CODES] = [ct(0, 0); D_CODES];
/* The static distance tree. (Actually a trivial tree since all codes use 5 bits.)
 */

static mut dist_code: [c_uchar; DIST_CODE_LEN] = [0; DIST_CODE_LEN];
/* Distance codes. The first 256 values correspond to the distances 3 .. 258,
 * the last 256 values correspond to the top 8 bits of the 15 bit distances.
 */

static mut length_code: [c_uchar; (STD_MAX_MATCH - STD_MIN_MATCH + 1) as usize] = [0; (STD_MAX_MATCH - STD_MIN_MATCH + 1) as usize];
/* length code for each normalized match length (0 == STD_MIN_MATCH) */

static mut base_length: [c_int; LENGTH_CODES] = [0; LENGTH_CODES];
/* First normalized length for each code (0 = STD_MIN_MATCH) */

static mut base_dist: [c_int; D_CODES] = [0; D_CODES];
/* First normalized distance for each code (0 = distance of 1) */


unsafe fn tr_static_init() {
    let mut n: c_int;      /* iterates over tree elements */
    let mut length: usize; /* length value */
    let mut code: usize;   /* code value */
    let mut dist: usize;   /* distance index */
    let mut bl_count: [u16; MAX_BITS + 1] = [0; MAX_BITS + 1];
    /* number of codes at each bit length for an optimal tree */

    /* Initialize the mapping length (0..255) -> length code (0..28) */
    length = 0;
    code = 0;
    while code < LENGTH_CODES - 1 {
        base_length[code] = length as c_int;
        for _ in 0..1 << extra_lbits[code] {
            length_code[length] = code as c_uchar;
            length += 1;
        }
        code += 1;
    }
    Assert!(length == 256, c"tr_static_init: length != 256");
    /* Note that the length 255 (match length 258) can be represented in two different
     * ways: code 284 + 5 bits or code 285, so we overwrite length_code[255] to use the best encoding:
     */
    length_code[length - 1] = code as c_uchar;

    /* Initialize the mapping dist (0..32K) -> dist code (0..29) */
    dist = 0;
    code = 0;
    while code < 16 {
        base_dist[code] = dist as c_int;
        for _ in 0..1 << extra_dbits[code] {
            dist_code[dist] = code as c_uchar;
            dist += 1;
        }
        code += 1;
    }
    Assert!(dist == 256, c"tr_static_init: dist != 256");
    dist >>= 7; /* from now on, all distances are divided by 128 */
    while code < D_CODES {
        base_dist[code] = (dist << 7) as c_int;
        for _ in 0..1 << (extra_dbits[code] - 7) {
            dist_code[256 + dist] = code as c_uchar;
            dist += 1;
        }
        code += 1;
    }
    Assert!(dist == 256, c"tr_static_init: 256+dist != 512");

    /* Construct the codes of the static literal tree */
    for bits in 0..=MAX_BITS {
        bl_count[bits] = 0;
    }
    n = 0;
    while n <= 143 {
        static_ltree[n as usize].dl.len = 8;
        n += 1;
        bl_count[8] += 1;
    }
    while n <= 255 {
        static_ltree[n as usize].dl.len = 9;
        n += 1;
        bl_count[9] += 1;
    }
    while n <= 279 {
        static_ltree[n as usize].dl.len = 7;
        n += 1;
        bl_count[7] += 1;
    }
    while n <= 287 {
        static_ltree[n as usize].dl.len = 8;
        n += 1;
        bl_count[8] += 1;
    }
    /* Codes 286 and 287 do not exist, but we must include them in the tree construction
     * to get a canonical Huffman tree (longest code all ones)
     */
    gen_codes(&raw mut static_ltree as *mut ct_data, L_CODES as c_int + 1, bl_count.as_mut_ptr());

    /* The static distance tree is trivial: */
    for n in 0..D_CODES {
        static_dtree[n].dl.len = 5;
        static_dtree[n].fc.code = bi_reverse(n as u16, 5);
    }
}

macro_rules! SEPARATOR {
    ($i:expr, $last:expr, $width:expr) => {
        if $i == $last {
            "\n];\n"
        } else if $i % $width == $width - 1 {
            ",\n"
        } else {
            ", "
        }
    };
}

unsafe fn gen_trees_header() {
    print!("/* header created automatically with maketrees.rs */\n\n");
    print!("use crate::deflate::*;\n");
    print!("use crate::trees::{{DIST_CODE_LEN, ct}};\n");
    print!("use crate::zutil::{{STD_MAX_MATCH, STD_MIN_MATCH}};\n");
    print!("use core::ffi::c_uchar;\n\n");

    print!("pub static static_ltree: [ct_data; L_CODES + 2] = [\n");
    for i in 0..L_CODES + 2 {
        print!("ct({:3}, {}){}", { static_ltree[i].fc.code }, { static_ltree[i].dl.len }, SEPARATOR!(i, L_CODES + 1, 5));
    }

    print!("\npub static static_dtree: [ct_data; D_CODES] = [\n");
    for i in 0..D_CODES {
        print!("ct({:2}, {}){}", { static_dtree[i].fc.code }, { static_dtree[i].dl.len }, SEPARATOR!(i, D_CODES - 1, 5));
    }

    print!("\npub static zng_dist_code: [c_uchar; DIST_CODE_LEN] = [\n");
    for i in 0..DIST_CODE_LEN {
        print!("{:2}{}", { dist_code[i] }, SEPARATOR!(i, DIST_CODE_LEN - 1, 20));
    }

    print!("\npub static zng_length_code: [c_uchar; (STD_MAX_MATCH - STD_MIN_MATCH + 1) as usize] = [\n");
    for i in 0..(STD_MAX_MATCH - STD_MIN_MATCH + 1) as usize {
        print!("{:2}{}", { length_code[i] }, SEPARATOR!(i, (STD_MAX_MATCH - STD_MIN_MATCH) as usize, 20));
    }

    print!("\n/* Combined mask + extra_bits tables for single-lookup optimization.\n");
    print!(" * Length table: bits 0-7 = mask, bits 8-11 = extra_lbits\n");
    print!(" * Distance table: bits 0-15 = mask, bits 16-19 = extra_dbits\n");
    print!(" */\n");
    print!("const fn LMASK_EXTRA(mask: u16, extra: u16) -> u16 {{ extra << 8 | mask }}\n");
    print!("const fn DMASK_EXTRA(mask: u32, extra: u32) -> u32 {{ extra << 16 | mask }}\n\n");

    print!("pub static lmask_extra: [u16; LENGTH_CODES] = [\n");
    for i in 0..LENGTH_CODES {
        let mask: u8 = ((1u32 << extra_lbits[i]) - 1) as u8;
        print!("LMASK_EXTRA({:3}, {}){}", mask, extra_lbits[i], SEPARATOR!(i, LENGTH_CODES - 1, 4));
    }

    print!("\npub static dmask_extra: [u32; D_CODES] = [\n");
    for i in 0..D_CODES {
        let mask: u16 = ((1u32 << extra_dbits[i]) - 1) as u16;
        print!("DMASK_EXTRA({:5}, {:2}){}", mask, extra_dbits[i], SEPARATOR!(i, D_CODES - 1, 4));
    }
}

// The output of this application can be piped out to recreate trees.h
fn main() {
    unsafe {
        tr_static_init();
        gen_trees_header();
    }
}
