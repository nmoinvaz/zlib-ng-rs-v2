/* crc32_zbc.rs - RISCV Zbc version of crc32
 * Copyright (C) 2025 ByteDance. All rights reserved.
 * Contributed by Yin Tong <yintong.ustc@bytedance.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::crc32_p::crc32_copy_small;
use core::arch::asm;
use core::ptr::{copy_nonoverlapping, null_mut};

const CLMUL_MIN_LEN: usize = 16; // Minimum size of buffer for _crc32_clmul
const CLMUL_CHUNK_LEN: usize = 16; // Length of chunk for clmul

const CONSTANT_R3: u64 = 0x1751997d0;
const CONSTANT_R4: u64 = 0x0ccaa009e;
const CONSTANT_R5: u64 = 0x163cd6124;
const MASK32: u64 = 0xFFFFFFFF;
const CRCPOLY_TRUE_LE_FULL: u64 = 0x1DB710641;
const CONSTANT_RU: u64 = 0x1F7011641;

#[inline]
unsafe fn clmul(a: u64, b: u64) -> u64 {
    let res: u64;
    asm!(".option push", ".option arch, +zbc", "clmul {0}, {1}, {2}", ".option pop", out(reg) res, in(reg) a, in(reg) b, options(nostack));
    res
}

#[inline]
unsafe fn clmulh(a: u64, b: u64) -> u64 {
    let res: u64;
    asm!(".option push", ".option arch, +zbc", "clmulh {0}, {1}, {2}", ".option pop", out(reg) res, in(reg) a, in(reg) b, options(nostack));
    res
}

#[inline(always)]
unsafe fn crc32_clmul_impl(crc: u64, buf: *const u8, mut len: u64) -> u32 {
    let mut buf64: *const u64 = buf as *const u64;
    let mut low: u64 = buf64.read_unaligned() ^ crc;
    let mut high: u64 = buf64.add(1).read_unaligned();
    let (fold_t3, fold_t2, combined, reduced_low, mut barrett, r#final): (u64, u64, u64, u64, u64, u64);

    if len >= 16 {
        len -= 16;
        buf64 = buf64.add(2);

        // process each 16-byte block
        while len >= 16 {
            let t2: u64 = clmul(CONSTANT_R4, high);
            let t3: u64 = clmulh(CONSTANT_R4, high);

            let t0_new: u64 = clmul(CONSTANT_R3, low);
            let t1_new: u64 = clmulh(CONSTANT_R3, low);

            // Combine the results and XOR with new data
            low = t0_new ^ t2;
            high = t1_new ^ t3;
            low ^= buf64.read_unaligned();
            high ^= buf64.add(1).read_unaligned();

            buf64 = buf64.add(2);
            len -= 16;
        }
    }

    // Fold the 128-bit result into 64 bits
    fold_t3 = clmulh(low, CONSTANT_R4);
    fold_t2 = clmul(low, CONSTANT_R4);
    low = high ^ fold_t2;
    high = fold_t3;

    // Combine the low and high parts and perform polynomial reduction
    combined = (low >> 32) | ((high & MASK32) << 32);
    reduced_low = clmul(low & MASK32, CONSTANT_R5) ^ combined;

    // Barrett reduction step
    barrett = clmul(reduced_low & MASK32, CONSTANT_RU) & MASK32;
    barrett = clmul(barrett, CRCPOLY_TRUE_LE_FULL);
    r#final = barrett ^ reduced_low;

    // Return the high 32 bits as the final CRC
    (r#final >> 32) as u32
}

pub unsafe fn crc32_riscv64_zbc(mut crc: u32, mut buf: *const u8, mut len: usize) -> u32 {
    /* At most 15 bytes */
    if len < CLMUL_MIN_LEN {
        return !crc32_copy_small::<{ CLMUL_MIN_LEN - 1 }, false>(!crc, null_mut(), buf, len);
    }

    let unaligned_length: u64 = (len % CLMUL_CHUNK_LEN) as u64;
    if unaligned_length != 0 {
        /* At most 15 bytes */
        crc = !crc32_copy_small::<{ CLMUL_CHUNK_LEN - 1 }, false>(!crc, null_mut(), buf, unaligned_length as usize);
        buf = buf.add(unaligned_length as usize);
        len -= unaligned_length as usize;
    }

    crc = crc32_clmul_impl(!crc as u64, buf, len as u64);
    !crc
}

pub unsafe fn crc32_copy_riscv64_zbc(mut crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    crc = crc32_riscv64_zbc(crc, src, len);
    copy_nonoverlapping(src, dst, len);
    crc
}
