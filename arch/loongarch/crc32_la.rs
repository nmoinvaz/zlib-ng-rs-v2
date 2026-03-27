/* crc32_la.rs - LoongArch version of crc32
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::crc32_hw_common_tpl::*;
use crate::crc32_hw_copy_impl_tpl::*;
use crate::zbuild::UNLIKELY;
use core::arch::asm;
use core::ptr::{copy_nonoverlapping, null_mut};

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

macro_rules! CRC32B {
    ($crc:expr, $val:expr) => {
        __crc_w_b_w($val as i8, $crc)
    };
}
macro_rules! CRC32H {
    ($crc:expr, $val:expr) => {
        __crc_w_h_w($val, $crc)
    };
}
macro_rules! CRC32W {
    ($crc:expr, $val:expr) => {
        __crc_w_w_w($val, $crc)
    };
}
macro_rules! CRC32D {
    ($crc:expr, $val:expr) => {
        __crc_w_d_w($val, $crc)
    };
}

crc32_hw_common_tpl!();

crc32_hw_copy_impl_tpl!();

pub unsafe fn crc32_loongarch64(crc: u32, buf: *const u8, len: usize) -> u32 {
    crc32_hw_copy_impl::<false>(crc, null_mut(), buf, len)
}

pub unsafe fn crc32_copy_loongarch64(crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    crc32_hw_copy_impl::<true>(crc, dst, src, len)
}
