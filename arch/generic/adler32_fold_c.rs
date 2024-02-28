/* adler32_fold.rs -- adler32 folding interface
 * Copyright (C) 2022 Adam Stylinski
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::functable::FUNCTABLE_CALL;
use core::ptr::copy_nonoverlapping;

pub unsafe fn adler32_fold_copy_c(mut adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    adler = FUNCTABLE_CALL!(adler32)(adler, src, len);
    copy_nonoverlapping(src, dst, len);
    adler
}
