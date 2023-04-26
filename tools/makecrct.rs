/* makecrct.rs -- output crc32 tables
 * Copyright (C) 1995-2022 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
*/

use std::fmt::LowerHex;
use z::ZSWAP64;
use z::crc32_braid_comb_p::*;
use z::crc32_braid_p::{N, POLY};
use z::zconf::z_off64_t;

/*
    The crc32 table source file contains tables for both 32-bit and 64-bit
    z_word_t's, and so requires a 64-bit type be available. In that case,
    z_word_t must be defined to be 64-bits. This code then also generates
    and writes out the tables for the case that z_word_t is 32 bits.
*/

const W: usize = 8; /* Need a 64-bit integer type in order to generate crc32 tables. */
type z_word_t = u64;

static mut crc_table: [u32; 256] = [0; 256];
static mut crc_big_table: [z_word_t; 256] = [0; 256];

static mut crc_braid_table: [[u32; 256]; W] = [[0; 256]; W];
static mut crc_braid_big_table: [[z_word_t; 256]; W] = [[0; 256]; W];
static mut x2n_table: [u32; 32] = [0; 32];

/* ========================================================================= */
/*
  Generate tables for a byte-wise 32-bit CRC calculation on the polynomial:
  x^32+x^26+x^23+x^22+x^16+x^12+x^11+x^10+x^8+x^7+x^5+x^4+x^2+x+1.

  Polynomials over GF(2) are represented in binary, one bit per coefficient,
  with the lowest powers in the most significant bit. Then adding polynomials
  is just exclusive-or, and multiplying a polynomial by x is a right shift by
  one. If we call the above polynomial p, and represent a byte as the
  polynomial q, also with the lowest power in the most significant bit (so the
  byte 0xb1 is the polynomial x^7+x^3+x^2+1), then the CRC is (q*x^32) mod p,
  where a mod b means the remainder after dividing a by b.

  This calculation is done using the shift-register method of multiplying and
  taking the remainder. The register is initialized to zero, and for each
  incoming bit, x^32 is added mod p to the register if the bit is a one (where
  x^32 mod p is p+x^32 = x^26+...+1), and the register is multiplied mod p by x
  (which is shifting right by one and adding x^32 mod p if the bit shifted out
  is a one). We start with the highest power (least significant bit) of q and
  repeat for all eight bits of q.

  The table is simply the CRC of all possible eight bit values. This is all the
  information needed to generate CRCs on data a byte at a time for all
  combinations of CRC register values and incoming bytes.
*/
unsafe fn make_crc_table() {
    let mut p: u32;

    /* initialize the CRC of bytes tables */
    for i in 0..256 {
        p = i as u32;
        for _ in 0..8 {
            p = if p & 1 != 0 { (p >> 1) ^ POLY } else { p >> 1 };
        }
        crc_table[i] = p;
        crc_big_table[i] = ZSWAP64!(p as z_word_t);
    }

    /* initialize the x^2^n mod p(x) table */
    p = 1 << 30; /* x^1 */
    x2n_table[0] = p;
    for n in 1..32 {
        p = multmodp(p, p);
        x2n_table[n] = p;
    }

    /* initialize the braiding tables -- needs x2n_table[] */
    braid(&mut *(&raw mut crc_braid_table), &mut *(&raw mut crc_braid_big_table), N, W);
}

/*
  Generate the little and big-endian braid tables for the given n and z_word_t
  size w. Each array must have room for w blocks of 256 elements.
 */
unsafe fn braid(ltl: &mut [[u32; 256]], big: &mut [[z_word_t; 256]], n: usize, w: usize) {
    let (mut p, mut q): (u32, u32);
    for k in 0..w {
        p = x2nmodp((n as z_off64_t * w as z_off64_t + 3 - k as z_off64_t) << 3, 0, &*(&raw const x2n_table));
        ltl[k][0] = 0;
        big[w - 1 - k][0] = 0;
        for i in 1..256 {
            q = multmodp((i as u32) << 24, p);
            ltl[k][i] = q;
            big[w - 1 - k][i] = ZSWAP64!(q as z_word_t);
        }
    }
}

/* Write the values in table, per_line on a line and width characters each, in
   hexadecimal separated by commas. */
fn write_values<T: LowerHex>(table: &[T], per_line: usize, width: usize) {
    let k = table.len();

    for n in 0..k {
        print!("{}{:#0width$x}{}", if n == 0 || n % per_line != 0 { "" } else { "    " },
               table[n],
               if n == k - 1 { "" } else if n % per_line == per_line - 1 { ",\n" } else { ", " });
    }
}

/*
   Write the 32-bit values in table[0..k-1] to out, five per line in
   hexadecimal separated by commas.
 */
fn write_table(table: &[u32]) {
    write_values(table, 5, 10);
}

/*
   Write the high 32-bits of each value in table[0..k-1] to out, five per line
   in hexadecimal separated by commas.
 */
fn write_table32hi(table: &[z_word_t]) {
    write_values(&table.iter().map(|&value| (value >> 32) as u32).collect::<Vec<_>>(), 5, 10);
}

/*
  Write the 64-bit values in table[0..k-1] to out, three per line in
  hexadecimal separated by commas.
 */
fn write_table64(table: &[z_word_t]) {
    write_values(table, 3, 18);
}

unsafe fn print_crc_table() {
    let mut ltl: [[u32; 256]; 8] = [[0; 256]; 8];
    let mut big: [[z_word_t; 256]; 8] = [[0; 256]; 8];

    print!("/* crc32_braid_tbl.rs -- tables for braided CRC calculation\n");
    print!(" * Generated automatically by makecrct.rs\n */\n\n");

    /* print little-endian CRC table */
    print!("pub static crc_table: [u32; 256] = [\n");
    print!("    ");
    write_table(&*(&raw const crc_table));
    print!("];\n\n");

    /* print big-endian CRC table for 64-bit z_word_t */
    print!("pub mod w8 {{\n\n");
    print!("pub static crc_big_table: [u64; 256] = [\n");
    print!("    ");
    write_table64(&*(&raw const crc_big_table));
    print!("];\n\n");

    /* print big-endian CRC table for 32-bit z_word_t */
    print!("}}\npub mod w4 {{\n\n");
    print!("pub static crc_big_table: [u32; 256] = [\n");
    print!("    ");
    write_table32hi(&*(&raw const crc_big_table));
    print!("];\n\n");
    print!("}}\n\n");

    /* write out braid tables for each value of N */
    for n in 1..=6 {
        /* compute braid tables for this N and 64-bit word_t */
        braid(&mut ltl, &mut big, n, 8);

        /* write out braid tables for 64-bit z_word_t */
        print!("pub mod n{}w8 {{\n\n", n);
        print!("pub static crc_braid_table: [[u32; 256]; 8] = [\n");
        for k in 0..8 {
            print!("   [");
            write_table(&ltl[k]);
            print!("]{}", if k < 7 { ",\n" } else { "" });
        }
        print!("];\n\n");
        print!("pub static crc_braid_big_table: [[u64; 256]; 8] = [\n");
        for k in 0..8 {
            print!("   [");
            write_table64(&big[k]);
            print!("]{}", if k < 7 { ",\n" } else { "" });
        }
        print!("];\n\n}}\n");

        /* compute braid tables for this N and 32-bit word_t */
        braid(&mut ltl, &mut big, n, 4);

        /* write out braid tables for 32-bit z_word_t */
        print!("pub mod n{}w4 {{\n\n", n);
        print!("pub static crc_braid_table: [[u32; 256]; 4] = [\n");
        for k in 0..4 {
            print!("   [");
            write_table(&ltl[k]);
            print!("]{}", if k < 3 { ",\n" } else { "" });
        }
        print!("];\n\n");
        print!("pub static crc_braid_big_table: [[u32; 256]; 4] = [\n");
        for k in 0..4 {
            print!("   [");
            write_table32hi(&big[k]);
            print!("]{}", if k < 3 { ",\n" } else { "" });
        }
        print!("];\n\n}}\n");
    }
    print!("\n");

    /* write out zeros operator table */
    print!("pub static x2n_table: [u32; 32] = [\n");
    print!("    ");
    write_table(&*(&raw const x2n_table));
    print!("];\n");
}

// The output of this application can be piped out to recreate crc32 tables
fn main() {
    unsafe {
        make_crc_table();
        print_crc_table();
    }
}
