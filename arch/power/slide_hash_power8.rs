/* Optimized slide_hash for POWER processors
 * Copyright (C) 2019-2020 IBM Corporation
 * Author: Matheus Castanho <msc@linux.ibm.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use core::arch::asm;
use core::ffi::c_uint;

#[inline]
unsafe fn slide_hash_power8_loop(s: *mut deflate_state, n_elems: c_uint, table_end: *mut Pos) {
    let vw: [Pos; 8];
    let chunks: c_uint;

    /* Each vector register (chunk) corresponds to 128 bits == 8 Posf,
     * so instead of processing each of the n_elems in the hash table
     * individually, we can do it in chunks of 8 with vector instructions.
     *
     * This function is only called from slide_hash_power8(), and both calls
     * pass n_elems as a power of 2 higher than 2^7, as defined by
     * deflateInit2_(), so n_elems will always be a multiple of 8. */
    chunks = n_elems >> 3;
    Assert!(n_elems % 8 == 0, c"Weird hash table size!");

    /* This type casting is safe since s->w_size is always <= 64KB
     * as defined by deflateInit2_() and Posf == unsigned short */
    vw = [(*s).w_size as Pos; 8];

    asm!(
        "lxvd2x 33, 0, {vw}",
        "mtctr {chunks}",
        "2:",
        /* Processing 8 elements at a time */
        "addi {vp}, {vp}, -16",
        "lxvd2x 32, 0, {vp}",
        /* This is equivalent to: m >= w_size ? m - w_size : 0
         * Since we are using a saturated unsigned subtraction, any
         * values that are > w_size will be set to 0, while the others
         * will be subtracted by w_size. */
        "vsubuhs 0, 0, 1",
        "stxvd2x 32, 0, {vp}",
        "bdnz 2b",
        vw = in(reg) vw.as_ptr(),
        chunks = in(reg) chunks as usize,
        vp = inout(reg_nonzero) table_end => _,
        out("v0") _,
        out("v1") _,
        out("ctr") _,
        options(nostack),
    );
}

pub unsafe fn slide_hash_power8(s: *mut deflate_state) {
    let mut n: c_uint;
    let mut p: *mut Pos;

    n = (*s).hash_size;
    p = (*s).head.add(n as usize);
    slide_hash_power8_loop(s, n, p);

    n = (*s).w_size;
    p = (*s).prev.add(n as usize);
    slide_hash_power8_loop(s, n, p);
}
