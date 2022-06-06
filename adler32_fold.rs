/* adler32_fold.rs -- adler32 folding interface
 * Copyright (C) 2022 Adam Stylinski
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::functable::functable;
use core::ptr::copy_nonoverlapping;

pub unsafe fn adler32_fold_copy_c(mut adler: u32, mut dst: *mut u8, mut src: *const u8, mut len: u64) -> u32 {
    adler = (functable.get().adler32)(adler, src, len);
    while len > usize::MAX as u64 {
        copy_nonoverlapping(src, dst, usize::MAX);
        dst = dst.wrapping_add(usize::MAX);
        src = src.wrapping_add(usize::MAX);
        len -= usize::MAX as u64;
    }
    if len != 0 {
        copy_nonoverlapping(src, dst, len as usize);
    }
    adler
}
