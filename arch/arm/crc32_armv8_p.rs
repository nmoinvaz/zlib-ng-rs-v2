/* crc32_armv8_p.rs -- Private shared inline ARMv8 CRC32 functions
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::acle_intrins::*;
use core::ptr::copy_nonoverlapping;

#[inline]
#[cfg_attr(target_arch = "aarch64", target_feature(enable = "crc"))]
pub unsafe fn crc32_armv8_align<const COPY: bool>(mut crc: u32, dst: &mut *mut u8, buf: &mut *const u8, len: &mut usize, align_diff: usize) -> u32 {
    if *len != 0 && (align_diff & 1) != 0 {
        let val: u8 = **buf;
        if COPY {
            **dst = val;
            *dst = (*dst).add(1);
        }
        crc = __crc32b(crc, val);
        *buf = (*buf).add(1);
        *len -= 1;
    }

    if *len >= 2 && (align_diff & 2) != 0 {
        let val: u16 = *(*buf as *const u16);
        if COPY {
            copy_nonoverlapping(&raw const val as *const u8, *dst, 2);
            *dst = (*dst).add(2);
        }
        crc = __crc32h(crc, val);
        *buf = (*buf).add(2);
        *len -= 2;
    }

    if *len >= 4 && (align_diff & 4) != 0 {
        let val: u32 = *(*buf as *const u32);
        if COPY {
            copy_nonoverlapping(&raw const val as *const u8, *dst, 4);
            *dst = (*dst).add(4);
        }
        crc = __crc32w(crc, val);
        *buf = (*buf).add(4);
        *len -= 4;
    }

    if *len >= 8 && (align_diff & 8) != 0 {
        let val: u64 = *(*buf as *const u64);
        if COPY {
            copy_nonoverlapping(&raw const val as *const u8, *dst, 8);
            *dst = (*dst).add(8);
        }
        crc = __crc32d(crc, val);
        *buf = (*buf).add(8);
        *len -= 8;
    }

    crc
}

#[inline]
#[cfg_attr(target_arch = "aarch64", target_feature(enable = "crc"))]
pub unsafe fn crc32_armv8_tail<const COPY: bool>(mut crc: u32, mut dst: *mut u8, mut buf: *const u8, mut len: usize) -> u32 {
    while len >= 8 {
        let val: u64 = *(buf as *const u64);
        if COPY {
            copy_nonoverlapping(&raw const val as *const u8, dst, 8);
            dst = dst.add(8);
        }
        crc = __crc32d(crc, val);
        buf = buf.add(8);
        len -= 8;
    }

    if len & 4 != 0 {
        let val: u32 = *(buf as *const u32);
        if COPY {
            copy_nonoverlapping(&raw const val as *const u8, dst, 4);
            dst = dst.add(4);
        }
        crc = __crc32w(crc, val);
        buf = buf.add(4);
    }

    if len & 2 != 0 {
        let val: u16 = *(buf as *const u16);
        if COPY {
            copy_nonoverlapping(&raw const val as *const u8, dst, 2);
            dst = dst.add(2);
        }
        crc = __crc32h(crc, val);
        buf = buf.add(2);
    }

    if len & 1 != 0 {
        let val: u8 = *buf;
        if COPY {
            *dst = val;
        }
        crc = __crc32b(crc, val);
    }

    !crc
}
