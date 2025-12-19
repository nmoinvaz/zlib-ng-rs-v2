/* crc32_la.rs - LoongArch version of crc32
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::zbuild::UNLIKELY;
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

pub unsafe fn crc32_loongarch64(crc: u32, mut buf: *const u8, mut len: usize) -> u32 {
    let mut c: u32;
    let mut buf2: u16;
    let mut buf4: u32;
    let mut buf8: u64;

    c = !crc;

    if UNLIKELY(len == 1) {
        c = __crc_w_b_w(*buf as i8, c);
        c = !c;
        return c;
    }

    if buf as usize & (size_of::<u64>() - 1) != 0 {
        if len != 0 && (buf as usize & 1) != 0 {
            c = __crc_w_b_w(*buf as i8, c);
            buf = buf.add(1);
            len -= 1;
        }

        if len >= size_of::<u16>() && (buf as usize & (size_of::<u32>() - 1)) != 0 {
            buf2 = *(buf as *const u16);
            c = __crc_w_h_w(buf2, c);
            buf = buf.add(size_of::<u16>());
            len -= size_of::<u16>();
        }

        if len >= size_of::<u32>() && (buf as usize & (size_of::<u64>() - 1)) != 0 {
            buf4 = *(buf as *const u32);
            c = __crc_w_w_w(buf4, c);
            buf = buf.add(size_of::<u32>());
            len -= size_of::<u32>();
        }
    }

    while len >= size_of::<u64>() {
        buf8 = *(buf as *const u64);
        c = __crc_w_d_w(buf8, c);
        buf = buf.add(size_of::<u64>());
        len -= size_of::<u64>();
    }

    if len & size_of::<u32>() != 0 {
        buf4 = *(buf as *const u32);
        c = __crc_w_w_w(buf4, c);
        buf = buf.add(size_of::<u32>());
    }

    if len & size_of::<u16>() != 0 {
        buf2 = *(buf as *const u16);
        c = __crc_w_h_w(buf2, c);
        buf = buf.add(size_of::<u16>());
    }

    if len & size_of::<u8>() != 0 {
        c = __crc_w_b_w(*buf as i8, c);
    }

    c = !c;
    c
}

pub unsafe fn crc32_copy_loongarch64(mut crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    crc = crc32_loongarch64(crc, src, len);
    copy_nonoverlapping(src, dst, len);
    crc
}
