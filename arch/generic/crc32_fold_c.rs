/* crc32_fold.rs -- crc32 folding interface
 * Copyright (C) 2021 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
use crate::crc32::crc32_fold;
use crate::functable::FUNCTABLE_CALL;
use crate::zutil::*;
use core::ptr::copy_nonoverlapping;

pub unsafe fn crc32_fold_reset_c(crc: *mut crc32_fold) -> u32 {
    (*crc).value = CRC32_INITIAL_VALUE;
    (*crc).value
}

pub unsafe fn crc32_fold_copy_c(crc: *mut crc32_fold, dst: *mut u8, src: *const u8, len: usize) {
    (*crc).value = FUNCTABLE_CALL!(crc32)((*crc).value, src, len);
    copy_nonoverlapping(src, dst, len);
}

pub unsafe fn crc32_fold_c(crc: *mut crc32_fold, src: *const u8, len: usize, init_crc: u32) {
    /* Note: while this is basically the same thing as the vanilla CRC function, we still need
     * a functable entry for it so that we can generically dispatch to this function with the
     * same arguments for the versions that _do_ do a folding CRC but we don't want a copy. The
     * init_crc is an unused argument in this context */
    Z_UNUSED!(init_crc);
    (*crc).value = FUNCTABLE_CALL!(crc32)((*crc).value, src, len);
}

pub unsafe fn crc32_fold_final_c(crc: *mut crc32_fold) -> u32 {
    (*crc).value
}
