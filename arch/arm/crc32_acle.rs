/* crc32_acle.rs -- compute the CRC-32 of a data stream
 * Copyright (C) 1995-2006, 2010, 2011, 2012 Mark Adler
 * Copyright (C) 2016 Yang Zhang
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
*/

#[cfg(target_arch = "aarch64")]
pub use core::arch::aarch64::*;
#[cfg(target_arch = "arm")]
use core::arch::asm;
use core::ffi::c_uchar;

/* The intrinsics of core::arch::arm are not stable yet. */
#[cfg(target_arch = "arm")]
macro_rules! crc32 {
    ($name:ident, $insn:literal, $t:ty) => {
        #[inline(always)]
        pub unsafe fn $name(mut crc: u32, data: $t) -> u32 {
            asm!(concat!($insn, " {0}, {0}, {1}"), inout(reg) crc, in(reg) data as u32, options(pure, nomem, nostack));
            crc
        }
    };
}
#[cfg(target_arch = "arm")]
crc32!(__crc32b, "crc32b", u8);
#[cfg(target_arch = "arm")]
crc32!(__crc32h, "crc32h", u16);
#[cfg(target_arch = "arm")]
crc32!(__crc32w, "crc32w", u32);

pub unsafe fn crc32_acle(crc: u32, mut buf: *const c_uchar, mut len: u64) -> u32 {
    let mut c: u32;
    let mut buf2: *const u16;
    let mut buf4: *const u32;

    c = !crc;
    if len != 0 && (buf as isize & 1) != 0 {
        c = __crc32b(c, *buf);
        buf = buf.add(1);
        len -= 1;
    }

    if len > size_of::<u16>() as u64 && (buf as usize & size_of::<u16>()) != 0 {
        buf2 = buf as *const u16;
        c = __crc32h(c, *buf2);
        buf2 = buf2.add(1);
        len -= size_of::<u16>() as u64;
        buf4 = buf2 as *const u32;
    } else {
        buf4 = buf as *const u32;
    }

    #[cfg(target_arch = "aarch64")]
    {
        let mut buf8: *const u64;

        if len > size_of::<u32>() as u64 && (buf as usize & size_of::<u32>()) != 0 {
            c = __crc32w(c, *buf4);
            buf4 = buf4.add(1);
            len -= size_of::<u32>() as u64;
        }

        buf8 = buf4 as *const u64;

        #[cfg(feature = "unroll_more")]
        while len >= size_of::<u32>() as u64 * size_of::<u64>() as u64 {
            c = __crc32d(c, buf8.read_unaligned());
            buf8 = buf8.add(1);
            c = __crc32d(c, buf8.read_unaligned());
            buf8 = buf8.add(1);
            c = __crc32d(c, buf8.read_unaligned());
            buf8 = buf8.add(1);
            c = __crc32d(c, buf8.read_unaligned());
            buf8 = buf8.add(1);
            len -= size_of::<u32>() as u64 * size_of::<u64>() as u64;
        }

        while len >= size_of::<u64>() as u64 {
            c = __crc32d(c, buf8.read_unaligned());
            buf8 = buf8.add(1);
            len -= size_of::<u64>() as u64;
        }

        if len >= size_of::<u32>() as u64 {
            buf4 = buf8 as *const u32;
            c = __crc32w(c, *buf4);
            buf4 = buf4.add(1);
            len -= size_of::<u32>() as u64;
            buf2 = buf4 as *const u16;
        } else {
            buf2 = buf8 as *const u16;
        }

        if len >= size_of::<u16>() as u64 {
            c = __crc32h(c, *buf2);
            buf2 = buf2.add(1);
            len -= size_of::<u16>() as u64;
        }

        buf = buf2 as *const c_uchar;
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        #[cfg(feature = "unroll_more")]
        while len >= size_of::<u64>() as u64 * size_of::<u32>() as u64 {
            c = __crc32w(c, *buf4);
            buf4 = buf4.add(1);
            c = __crc32w(c, *buf4);
            buf4 = buf4.add(1);
            c = __crc32w(c, *buf4);
            buf4 = buf4.add(1);
            c = __crc32w(c, *buf4);
            buf4 = buf4.add(1);
            c = __crc32w(c, *buf4);
            buf4 = buf4.add(1);
            c = __crc32w(c, *buf4);
            buf4 = buf4.add(1);
            c = __crc32w(c, *buf4);
            buf4 = buf4.add(1);
            c = __crc32w(c, *buf4);
            buf4 = buf4.add(1);
            len -= size_of::<u64>() as u64 * size_of::<u32>() as u64;
        }

        while len >= size_of::<u32>() as u64 {
            c = __crc32w(c, *buf4);
            buf4 = buf4.add(1);
            len -= size_of::<u32>() as u64;
        }

        if len >= size_of::<u16>() as u64 {
            buf2 = buf4 as *const u16;
            c = __crc32h(c, *buf2);
            buf2 = buf2.add(1);
            len -= size_of::<u16>() as u64;
            buf = buf2 as *const c_uchar;
        } else {
            buf = buf4 as *const c_uchar;
        }
    }

    if len != 0 {
        c = __crc32b(c, *buf);
    }

    c = !c;
    c
}
