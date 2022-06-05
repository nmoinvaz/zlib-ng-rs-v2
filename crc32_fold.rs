/* crc32_fold.rs -- crc32 folding interface
 * Copyright (C) 2021 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
use crate::functable::functable;
use crate::zutil::*;
use core::ptr::copy_nonoverlapping;

pub const CRC32_FOLD_BUFFER_SIZE: usize = 16 * 4;
/* size_of::<__m128i>() * (4 folds) */

#[repr(C)]
#[derive(Clone, Copy)]
pub struct crc32_fold {
    pub fold: [u8; CRC32_FOLD_BUFFER_SIZE],
    pub value: u32,
}

/* a field of this type aligns the field after it to 16 bytes */
#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct align16;

pub unsafe fn crc32_fold_reset_c(crc: *mut crc32_fold) -> u32 {
    (*crc).value = CRC32_INITIAL_VALUE;
    (*crc).value
}

pub unsafe fn crc32_fold_copy_c(crc: *mut crc32_fold, mut dst: *mut u8, mut src: *const u8, mut len: u64) {
    (*crc).value = (functable.get().crc32)((*crc).value, src, len);
    while len > usize::MAX as u64 {
        copy_nonoverlapping(src, dst, usize::MAX);
        dst = dst.wrapping_add(usize::MAX);
        src = src.wrapping_add(usize::MAX);
        len -= usize::MAX as u64;
    }
    if len != 0 {
        copy_nonoverlapping(src, dst, len as usize);
    }
}

pub unsafe fn crc32_fold_c(crc: *mut crc32_fold, src: *const u8, len: u64, init_crc: u32) {
    /* Note: while this is basically the same thing as the vanilla CRC function, we still need
     * a functable entry for it so that we can generically dispatch to this function with the
     * same arguments for the versions that _do_ do a folding CRC but we don't want a copy. The
     * init_crc is an unused argument in this context */
    Z_UNUSED!(init_crc);
    (*crc).value = (functable.get().crc32)((*crc).value, src, len);
}

pub unsafe fn crc32_fold_final_c(crc: *mut crc32_fold) -> u32 {
    (*crc).value
}
