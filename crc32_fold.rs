/* crc32_fold.rs -- crc32 folding interface
 * Copyright (C) 2021 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
use crate::functable::functable;
use crate::zutil::*;
use core::ptr::copy_nonoverlapping;

#[cfg_attr(target_pointer_width = "64", repr(C, align(16)))]
#[cfg_attr(not(target_pointer_width = "64"), repr(C))]
#[derive(Clone, Copy)]
pub struct crc32_fold {
    pub fold: [u32; 4 * 5],
    pub value: u32,
}

pub unsafe fn crc32_fold_reset_c(crc: *mut crc32_fold) -> u32 {
    (*crc).value = CRC32_INITIAL_VALUE;
    (*crc).value
}

pub unsafe fn crc32_fold_copy_c(crc: *mut crc32_fold, dst: *mut u8, src: *const u8, len: usize) {
    (*crc).value = (functable.get().crc32)((*crc).value, src, len as u64);
    copy_nonoverlapping(src, dst, len);
}

pub unsafe fn crc32_fold_final_c(crc: *mut crc32_fold) -> u32 {
    (*crc).value
}
