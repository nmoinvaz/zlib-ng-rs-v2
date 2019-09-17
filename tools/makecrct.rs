/* crc32.rs -- output crc32.h header file
 * Copyright (C) 1995-2006, 2010, 2011, 2012, 2016, 2018 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
*/

use core::ffi::c_uchar;
use std::io::Write;
use z::ZSWAP32;

const GF2_DIM: usize = 32; /* dimension of GF(2) vectors (length of CRC) */

/* ========================================================================= */
unsafe fn gf2_matrix_times(mut mat: *const u32, mut vec: u32) -> u32 {
    let mut sum: u32 = 0;
    while vec != 0 {
        if vec & 1 != 0 {
            sum ^= *mat;
        }
        vec >>= 1;
        mat = mat.add(1);
    }
    sum
}


pub static mut crc_table_empty: bool = true;
static mut crc_table: [[u32; 256]; 8] = [[0; 256]; 8];
static mut crc_comb: [[u32; GF2_DIM]; GF2_DIM] = [[0; GF2_DIM]; GF2_DIM];

/* ========================================================================= */
unsafe fn gf2_matrix_square(square: *mut u32, mat: *const u32) {
    for n in 0..GF2_DIM {
        *square.add(n) = gf2_matrix_times(mat, *mat.add(n));
    }
}

/*
  Generate tables for a byte-wise 32-bit CRC calculation on the polynomial:
  x^32+x^26+x^23+x^22+x^16+x^12+x^11+x^10+x^8+x^7+x^5+x^4+x^2+x+1.

  Polynomials over GF(2) are represented in binary, one bit per coefficient,
  with the lowest powers in the most significant bit.  Then adding polynomials
  is just exclusive-or, and multiplying a polynomial by x is a right shift by
  one.  If we call the above polynomial p, and represent a byte as the
  polynomial q, also with the lowest power in the most significant bit (so the
  byte 0xb1 is the polynomial x^7+x^3+x+1), then the CRC is (q*x^32) mod p,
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
pub unsafe fn make_crc_table() {
    let mut c: u32;
    let mut poly: u32; /* polynomial exclusive-or pattern */
    /* terms of polynomial defining this crc (except x^32): */
    static mut first: bool = true; /* flag to limit concurrent making */
    static p: [c_uchar; 14] = [0, 1, 2, 4, 5, 7, 8, 10, 11, 12, 16, 22, 23, 26];

    /* See if another task is already doing this (not thread-safe, but better
       than nothing -- significantly reduces duration of vulnerability in
       case the advice about DYNAMIC_CRC_TABLE is ignored) */
    if (&raw const first).read_volatile() {
        (&raw mut first).write_volatile(false);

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

        /* mark tables as complete, in case someone else is waiting */
        (&raw mut crc_table_empty).write_volatile(false);
    } else { /* not first */
        /* wait for the other guy to finish (not efficient, but rare) */
        while (&raw const crc_table_empty).read_volatile() {}
    }

        {
        let Ok(mut out) = std::fs::File::create("crc32.h") else {
            return;
        };

        /* write out CRC table to crc32.h */
        write!(out, "/* crc32.rs -- tables for rapid CRC calculation\n").unwrap();
        write!(out, " * Generated automatically by crc32.rs\n */\n\n").unwrap();
        write!(out, "static crc_table: [[u32; 256]; 8] = [\n  [\n").unwrap();
        write_table(&mut out, &*(&raw const crc_table[0]));
        for k in 1..8 {
            write!(out, "  ],\n  [\n").unwrap();
            write_table(&mut out, &*(&raw const crc_table[k]));
        }
        write!(out, "  ]\n];\n").unwrap();

        /* write out zero operator table to crc32.h */
        write!(out, "\nstatic crc_comb: [[u32; GF2_DIM]; GF2_DIM] = [\n  [\n").unwrap();
        write_table(&mut out, &*(&raw const crc_comb[0]));
        for k in 1..GF2_DIM {
            write!(out, "  ],\n  [\n").unwrap();
            write_table(&mut out, &*(&raw const crc_comb[k]));
        }
        write!(out, "  ]\n];\n").unwrap();
    }
}

fn write_table(out: &mut std::fs::File, table: &[u32]) {
    let k = table.len();
    for n in 0..k {
        write!(out, "{}0x{:08x}{}", if n % 5 != 0 { "" } else { "    " }, table[n],
               if n == k - 1 { "\n" } else if n % 5 == 4 { ",\n" } else { ", " }).unwrap();
    }
}

fn main() {
    unsafe { make_crc_table() };
}
