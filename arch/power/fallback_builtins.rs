/* Helper functions to work around issues with clang builtins
 * Copyright (C) 2021 IBM Corporation
 *
 * Authors:
 *   Daniel Black <daniel@linux.vnet.ibm.com>
 *   Rogerio Alves <rogealve@br.ibm.com>
 *   Tulio Magno Quites Machado Filho <tuliom@linux.ibm.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::arch::asm;
use core::ffi::{c_uchar, c_uint};

/*
 * These functions stand in for GCC builtins, since the intrinsics of core::arch::powerpc64 are not
 * stable yet. A vector is the number that its register holds.
 */

pub type vector = u128;

#[inline]
pub unsafe fn __builtin_crypto_vpmsumw(mut a: vector, b: vector) -> vector {
    asm!("lvx 0, 0, {a}", "lvx 1, 0, {b}", "vpmsumw 0, 0, 1", "stvx 0, 0, {a}",
        a = in(reg) &raw mut a, b = in(reg) &raw const b, out("v0") _, out("v1") _, options(nostack));
    a
}

#[inline]
pub unsafe fn __builtin_crypto_vpmsumd(mut a: vector, b: vector) -> vector {
    asm!("lvx 0, 0, {a}", "lvx 1, 0, {b}", "vpmsumd 0, 0, 1", "stvx 0, 0, {a}",
        a = in(reg) &raw mut a, b = in(reg) &raw const b, out("v0") _, out("v1") _, options(nostack));
    a
}

/* Load the 16 bytes at a + b, without the lowest four bits of that address. */
#[inline]
pub unsafe fn vec_ld(a: c_uint, b: *const c_uchar) -> vector {
    let p: *const c_uchar = b.wrapping_add(a as usize);
    *(p.wrapping_sub(p as usize & 15) as *const vector)
}

/* The 16 bytes that start at byte c of a and b together. */
#[inline]
pub fn vec_sld(a: vector, b: vector, c: u32) -> vector {
    a << (8 * c) | b >> (128 - 8 * c)
}
