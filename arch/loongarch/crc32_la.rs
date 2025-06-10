/* crc32_la.rs - LoongArch version of crc32
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::crc32::crc32_fold;
use crate::zmemory::*;
use core::arch::asm;
use core::ptr::copy_nonoverlapping;

macro_rules! crc_w {
    ($name:ident, $insn:literal, $t:ty) => {
        #[inline]
        unsafe fn $name(data: $t, crc: u32) -> u32 {
            let res: u32;
            asm!(concat!($insn, " {0}, {1}, {2}"), out(reg) res, in(reg) data, in(reg) crc, options(pure, nomem, nostack));
            res
        }
    };
}
crc_w!(__crc_w_b_w, "crc.w.b.w", i8);
crc_w!(__crc_w_h_w, "crc.w.h.w", u16);
crc_w!(__crc_w_w_w, "crc.w.w.w", u32);
crc_w!(__crc_w_d_w, "crc.w.d.w", u64);

pub unsafe fn crc32_loongarch64(mut crc: u32, mut buf: *const u8, mut len: usize) -> u32 {
    crc = !crc & 0xffffffff;

    while len >= 8 {
        crc = __crc_w_d_w(zng_memread_8(buf), crc);
        buf = buf.add(8);
        len -= 8;
    }
    if len & 4 != 0 {
        crc = __crc_w_w_w(zng_memread_4(buf), crc);
        buf = buf.add(4);
    }
    if len & 2 != 0 {
        crc = __crc_w_h_w(zng_memread_2(buf), crc);
        buf = buf.add(2);
    }
    if len & 1 != 0 {
        crc = __crc_w_b_w(*buf as i8, crc);
    }

    crc ^ 0xffffffff
}

/* Note: Based on generic crc32_fold_* implementation with functable call replaced by direct call. */
pub unsafe fn crc32_fold_copy_loongarch64(crc: *mut crc32_fold, dst: *mut u8, src: *const u8, len: usize) {
    (*crc).value = crc32_loongarch64((*crc).value, src, len);
    copy_nonoverlapping(src, dst, len);
}

pub unsafe fn crc32_fold_loongarch64(crc: *mut crc32_fold, src: *const u8, len: usize, init_crc: u32) {
    Z_UNUSED!(init_crc);
    (*crc).value = crc32_loongarch64((*crc).value, src, len);
}
