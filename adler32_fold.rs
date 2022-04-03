/* adler32_fold.rs -- adler32 folding interface
 * Copyright (C) 2022 Adam Stylinski
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
/* crc32_fold.rs -- adler32 folding interface
 * Copyright (C) 2022 Adam Stylinski
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::functable::functable;
use core::ptr::copy_nonoverlapping;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct adler32_fold {
    pub adler: [u8; 64], // First half of component sums
    pub sum2: [u8; 64], // Second half of component sums
    pub leftover: [u8; 16], // A buffer for sub 16 sized carry over, sized for full loads and alignment
    pub nsums: u32, // The number of scalar sums leftover
    pub bytes_leftover: u32, // The number of leftover bytes from the previous sum
}

/* a field of this type aligns the field after it to 64 bytes */
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub struct align64;

pub unsafe fn adler32_fold_reset_c(adler: *mut adler32_fold, init_adler: u32) {
    /* So, for the "C" version, we'll just stash the value into nsums.
     * This is mostly a compatibility shim, these functions in the functable
     * will have more optimal versions that make use of adler and sum2. In order
     * to make each implementation bisectable, each new implementation will be a
     * new commit */
    (*adler).nsums = init_adler;
}

pub unsafe fn adler32_fold_copy_c(adler: *mut adler32_fold, dst: *mut u8, src: *const u8, len: usize) {
    (*adler).nsums = (functable.get().adler32)((*adler).nsums, src, len);
    copy_nonoverlapping(src, dst, len);
}

pub unsafe fn adler32_fold_c(adler: *mut adler32_fold, src: *const u8, len: usize) {
    (*adler).nsums = (functable.get().adler32)((*adler).nsums, src, len);
}

pub unsafe fn adler32_fold_final_c(adler: *mut adler32_fold) -> u32 {
    (*adler).nsums
}
