/* crc32.rs -- output crc32 tables
 * Copyright (C) 1995-2006, 2010, 2011, 2012, 2016, 2018 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
*/

use core::ffi::c_uchar;
use std::env::args;
use z::ZSWAP32;
use z::crc32_p::*;

static mut crc_table: [[u32; 256]; 8] = [[0; 256]; 8];
static mut crc_comb: [[u32; GF2_DIM]; GF2_DIM] = [[0; GF2_DIM]; GF2_DIM];

/* ========================================================================= */
unsafe fn gf2_matrix_square(square: *mut u32, mat: *const u32) {
    for n in 0..GF2_DIM {
        *square.add(n) = gf2_matrix_times(mat, *mat.add(n));
    }
}

/* =========================================================================
  Generate tables for a byte-wise 32-bit CRC calculation on the polynomial:
  x^32+x^26+x^23+x^22+x^16+x^12+x^11+x^10+x^8+x^7+x^5+x^4+x^2+x+1.

  Polynomials over GF(2) are represented in binary, one bit per coefficient,
  with the lowest powers in the most significant bit.  Then adding polynomials
  is just exclusive-or, and multiplying a polynomial by x is a right shift by
  one.  If we call the above polynomial p, and represent a byte as the
  polynomial q, also with the lowest power in the most significant bit (so the
  byte 0xb1 is the polynomial x^7+x^3+x^2+1), then the CRC is (q*x^32) mod p,
  where a mod b means the remainder after dividing a by b.

  This calculation is done using the shift-register method of multiplying and
  taking the remainder.  The register is initialized to zero, and for each
  incoming bit, x^32 is added mod p to the register if the bit is a one (where
  x^32 mod p is p+x^32 = x^26+...+1), and the register is multiplied mod p by
  x (which is shifting right by one and adding x^32 mod p if the bit shifted
  out is a one).  We start with the highest power (least significant bit) of
  q and repeat for all eight bits of q.

  The first table is simply the CRC of all possible eight bit values.  This is
  all the information needed to generate CRCs on data a byte at a time for all
  combinations of CRC register values and incoming bytes.  The remaining tables
  allow for word-at-a-time CRC calculation for both big-endian and little-
  endian machines, where a word is four bytes.
*/
unsafe fn make_crc_table() {
    let mut c: u32;
    let mut poly: u32; /* polynomial exclusive-or pattern */
    /* terms of polynomial defining this crc (except x^32): */
    static p: [c_uchar; 14] = [0, 1, 2, 4, 5, 7, 8, 10, 11, 12, 16, 22, 23, 26];

    /* make exclusive-or pattern from polynomial (0xedb88320) */
    poly = 0;
    for n in 0..p.len() {
        poly |= 1 << (31 - p[n]);
    }

    /* generate a crc for every 8-bit value */
    for n in 0..256 {
        c = n as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { poly ^ (c >> 1) } else { c >> 1 };
        }
        crc_table[0][n] = c;
    }

    /* generate crc for each value followed by one, two, and three zeros,
       and then the byte reversal of those as well as the first table */
    for n in 0..256 {
        c = crc_table[0][n];
        crc_table[4][n] = ZSWAP32!(c);
        for k in 1..4 {
            c = crc_table[0][(c & 0xff) as usize] ^ (c >> 8);
            crc_table[k][n] = c;
            crc_table[k + 4][n] = ZSWAP32!(c);
        }
    }
}

unsafe fn make_crc_combine_table() {
    /* generate zero operators table for crc32_combine() */

    /* generate the operator to apply a single zero bit to a CRC -- the
       first row adds the polynomial if the low bit is a 1, and the
       remaining rows shift the CRC right one bit */
    let k: usize = GF2_DIM - 3;
    crc_comb[k][0] = 0xedb88320; /* CRC-32 polynomial */
    let mut row: u32 = 1;
    for n in 1..GF2_DIM {
        crc_comb[k][n] = row;
        row <<= 1;
    }

    /* generate operators that apply 2, 4, and 8 zeros to a CRC, putting
       the last one, the operator for one zero byte, at the 0 position */
    let comb = &raw mut crc_comb as *mut [u32; GF2_DIM];
    gf2_matrix_square(comb.add(k + 1) as *mut u32, comb.add(k) as *const u32);
    gf2_matrix_square(comb.add(k + 2) as *mut u32, comb.add(k + 1) as *const u32);
    gf2_matrix_square(comb as *mut u32, comb.add(k + 2) as *const u32);

    /* generate operators for applying 2^n zero bytes to a CRC, filling out
       the remainder of the table -- the operators repeat after GF2_DIM
       values of n, so the table only needs GF2_DIM entries, regardless of
       the size of the length being processed */
    for n in 1..k {
        gf2_matrix_square(comb.add(n) as *mut u32, comb.add(n - 1) as *const u32);
    }
}

fn write_table(table: &[u32]) {
    let k = table.len();
    for n in 0..k {
        print!("{}0x{:08x}{}", if n % 5 != 0 { "" } else { "    " }, table[n],
               if n == k - 1 { "\n" } else if n % 5 == 4 { ",\n" } else { ", " });
    }
}

unsafe fn print_crc_table() {
    print!("/* crc32_tbl.rs -- tables for rapid CRC calculation\n");
    print!(" * Generated automatically by makecrct.rs\n */\n\n");

    /* print CRC table */
    print!("pub static crc_table: [[u32; 256]; 8] = [\n  [\n");
    write_table(&*(&raw const crc_table[0]));
    for k in 1..8 {
        print!("  ],\n  [\n");
        write_table(&*(&raw const crc_table[k]));
    }
    print!("  ]\n];\n");
}

unsafe fn print_crc_combine_table() {
    print!("/* crc32_comb_tbl.rs -- zero operators table for CRC combine\n");
    print!(" * Generated automatically by makecrct.rs\n */\n\n");

    /* print zero operator table */
    print!("pub static crc_comb: [[u32; {}]; {}] = [\n  [\n", GF2_DIM, GF2_DIM);
    write_table(&*(&raw const crc_comb[0]));
    for k in 1..GF2_DIM {
        print!("  ],\n  [\n");
        write_table(&*(&raw const crc_comb[k]));
    }
    print!("  ]\n];\n");
}

// The output of this application can be piped out to recreate crc32.h
fn main() {
    unsafe {
        if args().nth(1).is_some_and(|arg| arg == "-c") {
            make_crc_combine_table();
            print_crc_combine_table();
        } else {
            make_crc_table();
            print_crc_table();
        }
    }
}
