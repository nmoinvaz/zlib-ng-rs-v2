/* crc32_armv8_pmull_eor3.rs -- ARMv8 CRC32 using PMULL + EOR3 (SHA3 extension)
 * Copyright (C) 2025 Peter Cawley
 *   https://github.com/corsix/fast-crc32
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * This uses EOR3 (3-way XOR) from ARMv8.2-A SHA3 extension to save instructions.
 * Uses 3-way parallel scalar CRC + 9 PMULL vector lanes, processing 192 bytes/iter.
 */

use crate::acle_intrins::{__crc32b, __crc32d, __crc32h, __crc32w};
use crate::neon_intrins::*;
use crate::zbuild::UNLIKELY;
use core::ptr::copy_nonoverlapping;

#[repr(C, align(16))]
struct aligned16<T>(T);

/* Carryless multiply low 64 bits: a[0] * b[0] */
#[inline]
#[target_feature(enable = "crc,aes,sha3")]
unsafe fn clmul_lo(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t {
    vreinterpretq_u64_p128(vmull_p64(
        vget_lane_p64::<0>(vreinterpret_p64_u64(vget_low_u64(a))),
        vget_lane_p64::<0>(vreinterpret_p64_u64(vget_low_u64(b)))))
}

/* Carryless multiply high 64 bits: a[1] * b[1] */
#[inline]
#[target_feature(enable = "crc,aes,sha3")]
unsafe fn clmul_hi(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t {
    vreinterpretq_u64_p128(vmull_high_p64(vreinterpretq_p64_u64(a), vreinterpretq_p64_u64(b)))
}

/* Carryless multiply of two 32-bit scalars: a * b (returns 64-bit result in 128-bit vector) */
#[inline]
#[target_feature(enable = "crc,aes,sha3")]
unsafe fn clmul_scalar(a: u32, b: u32) -> uint64x2_t {
    vreinterpretq_u64_p128(vmull_p64(a as u64, b as u64))
}

/* Compute x^n mod P (CRC-32 polynomial) in log(n) time, where P = 0x104c11db7 */
#[target_feature(enable = "crc,aes,sha3")]
unsafe fn xnmodp(mut n: u64) -> u32 {
    let mut stack: u64 = !1;
    let mut acc: u32;
    let mut low: u32;
    while n > 191 {
        stack = (stack << 1) + (n & 1);
        n = (n >> 1) - 16;
    }
    stack = !stack;
    acc = 0x80000000_u32 >> (n & 31);
    n >>= 5;
    while n != 0 {
        acc = __crc32w(acc, 0);
        n -= 1;
    }
    loop {
        low = (stack & 1) as u32;
        stack >>= 1;
        if stack == 0 {
            break;
        }
        let x: poly8x8_t = vreinterpret_p8_u64(vmov_n_u64(acc as u64));
        let y: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_p16(vmull_p8(x, x)));
        acc = __crc32d(0, y << low);
    }
    acc
}

/* Shift CRC forward by nbytes: equivalent to appending nbytes of zeros to the data stream */
#[inline]
#[target_feature(enable = "crc,aes,sha3")]
unsafe fn crc_shift(crc: u32, nbytes: usize) -> uint64x2_t {
    Assert!(nbytes >= 5, c"crc_shift requires nbytes >= 5");
    clmul_scalar(crc, xnmodp(nbytes as u64 * 8 - 33))
}

#[target_feature(enable = "crc,aes,sha3")]
pub unsafe fn crc32_armv8_pmull_eor3(crc: u32, mut buf: *const u8, mut len: usize) -> u32 {
    let mut crc0: u32 = !crc;

    if UNLIKELY(len == 1) {
        crc0 = __crc32b(crc0, *buf);
        return !crc0;
    }

    /* Align to 16-byte boundary for vector path */
    if buf as usize & 15 != 0 {
        if len != 0 && (buf as usize & 1) != 0 {
            crc0 = __crc32b(crc0, *buf);
            buf = buf.add(1);
            len -= 1;
        }

        if len >= size_of::<u16>() && (buf as usize & (size_of::<u32>() - 1)) != 0 {
            crc0 = __crc32h(crc0, *(buf as *const u16));
            buf = buf.add(size_of::<u16>());
            len -= size_of::<u16>();
        }

        if len >= size_of::<u32>() && (buf as usize & (size_of::<u64>() - 1)) != 0 {
            crc0 = __crc32w(crc0, *(buf as *const u32));
            buf = buf.add(size_of::<u32>());
            len -= size_of::<u32>();
        }

        if len >= size_of::<u64>() && (buf as usize & size_of::<u64>()) != 0 {
            crc0 = __crc32d(crc0, *(buf as *const u64));
            buf = buf.add(size_of::<u64>());
            len -= size_of::<u64>();
        }
    }

    /* 3-way scalar CRC + 9-way PMULL folding (192 bytes/iter) */
    if len >= 192 {
        let end: *const u8 = buf.add(len);
        let blk: usize = len / 192; /* Number of 192-byte blocks */
        let klen: usize = blk * 16; /* Scalar stride per CRC lane */
        let mut buf2: *const u8 = buf.add(klen * 3); /* Vector data starts after scalar lanes */
        let mut crc1: u32 = 0;
        let mut crc2: u32 = 0;
        let vc0: uint64x2_t;
        let vc1: uint64x2_t;
        let vc2: uint64x2_t;
        let vc: u64;

        /* Load first 9 vector chunks (144 bytes) */
        let mut x0: uint64x2_t = vld1q_u64(buf2 as *const u64);
        let mut y0: uint64x2_t;
        let mut x1: uint64x2_t = vld1q_u64(buf2.add(16) as *const u64);
        let mut y1: uint64x2_t;
        let mut x2: uint64x2_t = vld1q_u64(buf2.add(32) as *const u64);
        let mut y2: uint64x2_t;
        let mut x3: uint64x2_t = vld1q_u64(buf2.add(48) as *const u64);
        let mut y3: uint64x2_t;
        let mut x4: uint64x2_t = vld1q_u64(buf2.add(64) as *const u64);
        let mut y4: uint64x2_t;
        let mut x5: uint64x2_t = vld1q_u64(buf2.add(80) as *const u64);
        let mut y5: uint64x2_t;
        let mut x6: uint64x2_t = vld1q_u64(buf2.add(96) as *const u64);
        let mut y6: uint64x2_t;
        let mut x7: uint64x2_t = vld1q_u64(buf2.add(112) as *const u64);
        let mut y7: uint64x2_t;
        let mut x8: uint64x2_t = vld1q_u64(buf2.add(128) as *const u64);
        let mut y8: uint64x2_t;
        let mut k: uint64x2_t;
        /* k = {x^144 mod P, x^144+64 mod P} for 144-byte fold */
        {
            static k_: aligned16<[u64; 2]> = aligned16([0x26b70c3d, 0x3f41287a]);
            k = vld1q_u64(k_.0.as_ptr());
        }
        buf2 = buf2.add(144);

        /* Fold 9 vectors + 3-way parallel scalar CRC */
        if blk > 1 {
            /* Only form a limit pointer when we have at least 2 blocks. */
            let limit: *const u8 = buf.add(klen - 32);
            while buf <= limit {
                /* Fold all 9 vector lanes using PMULL */
                y0 = clmul_lo(x0, k);
                x0 = clmul_hi(x0, k);
                y1 = clmul_lo(x1, k);
                x1 = clmul_hi(x1, k);
                y2 = clmul_lo(x2, k);
                x2 = clmul_hi(x2, k);
                y3 = clmul_lo(x3, k);
                x3 = clmul_hi(x3, k);
                y4 = clmul_lo(x4, k);
                x4 = clmul_hi(x4, k);
                y5 = clmul_lo(x5, k);
                x5 = clmul_hi(x5, k);
                y6 = clmul_lo(x6, k);
                x6 = clmul_hi(x6, k);
                y7 = clmul_lo(x7, k);
                x7 = clmul_hi(x7, k);
                y8 = clmul_lo(x8, k);
                x8 = clmul_hi(x8, k);

                /* EOR3: combine hi*k, lo*k, and new data in one instruction */
                x0 = veor3q_u64(x0, y0, vld1q_u64(buf2 as *const u64));
                x1 = veor3q_u64(x1, y1, vld1q_u64(buf2.add(16) as *const u64));
                x2 = veor3q_u64(x2, y2, vld1q_u64(buf2.add(32) as *const u64));
                x3 = veor3q_u64(x3, y3, vld1q_u64(buf2.add(48) as *const u64));
                x4 = veor3q_u64(x4, y4, vld1q_u64(buf2.add(64) as *const u64));
                x5 = veor3q_u64(x5, y5, vld1q_u64(buf2.add(80) as *const u64));
                x6 = veor3q_u64(x6, y6, vld1q_u64(buf2.add(96) as *const u64));
                x7 = veor3q_u64(x7, y7, vld1q_u64(buf2.add(112) as *const u64));
                x8 = veor3q_u64(x8, y8, vld1q_u64(buf2.add(128) as *const u64));

                /* 3-way parallel scalar CRC (16 bytes each) */
                crc0 = __crc32d(crc0, *(buf as *const u64));
                crc1 = __crc32d(crc1, *(buf.add(klen) as *const u64));
                crc2 = __crc32d(crc2, *(buf.add(klen * 2) as *const u64));
                crc0 = __crc32d(crc0, *(buf.add(8) as *const u64));
                crc1 = __crc32d(crc1, *(buf.add(klen + 8) as *const u64));
                crc2 = __crc32d(crc2, *(buf.add(klen * 2 + 8) as *const u64));
                buf = buf.add(16);
                buf2 = buf2.add(144);
            }
        }

        /* Reduce 9 vectors to 1 using tree reduction */
        /* Step 1: x0 = fold(x0, x1), shift x2..x8 down */
        {
            static k_: aligned16<[u64; 2]> = aligned16([0xae689191, 0xccaa009e]);
            k = vld1q_u64(k_.0.as_ptr());
        }
        y0 = clmul_lo(x0, k);
        x0 = clmul_hi(x0, k);
        x0 = veor3q_u64(x0, y0, x1);
        x1 = x2;
        x2 = x3;
        x3 = x4;
        x4 = x5;
        x5 = x6;
        x6 = x7;
        x7 = x8;

        /* Step 2: fold pairs (x0,x1), (x2,x3), (x4,x5), (x6,x7) */
        y0 = clmul_lo(x0, k);
        x0 = clmul_hi(x0, k);
        y2 = clmul_lo(x2, k);
        x2 = clmul_hi(x2, k);
        y4 = clmul_lo(x4, k);
        x4 = clmul_hi(x4, k);
        y6 = clmul_lo(x6, k);
        x6 = clmul_hi(x6, k);
        x0 = veor3q_u64(x0, y0, x1);
        x2 = veor3q_u64(x2, y2, x3);
        x4 = veor3q_u64(x4, y4, x5);
        x6 = veor3q_u64(x6, y6, x7);

        /* Step 3: fold pairs (x0,x2), (x4,x6) */
        {
            static k_: aligned16<[u64; 2]> = aligned16([0xf1da05aa, 0x81256527]);
            k = vld1q_u64(k_.0.as_ptr());
        }
        y0 = clmul_lo(x0, k);
        x0 = clmul_hi(x0, k);
        y4 = clmul_lo(x4, k);
        x4 = clmul_hi(x4, k);
        x0 = veor3q_u64(x0, y0, x2);
        x4 = veor3q_u64(x4, y4, x6);

        /* Step 4: final fold (x0, x4) -> x0 */
        {
            static k_: aligned16<[u64; 2]> = aligned16([0x8f352d95, 0x1d9513d7]);
            k = vld1q_u64(k_.0.as_ptr());
        }
        y0 = clmul_lo(x0, k);
        x0 = clmul_hi(x0, k);
        x0 = veor3q_u64(x0, y0, x4);

        /* Process final scalar chunk */
        crc0 = __crc32d(crc0, *(buf as *const u64));
        crc1 = __crc32d(crc1, *(buf.add(klen) as *const u64));
        crc2 = __crc32d(crc2, *(buf.add(klen * 2) as *const u64));
        crc0 = __crc32d(crc0, *(buf.add(8) as *const u64));
        crc1 = __crc32d(crc1, *(buf.add(klen + 8) as *const u64));
        crc2 = __crc32d(crc2, *(buf.add(klen * 2 + 8) as *const u64));

        /* Shift and combine 3 scalar CRCs */
        vc0 = crc_shift(crc0, klen * 2 + blk * 144);
        vc1 = crc_shift(crc1, klen + blk * 144);
        vc2 = crc_shift(crc2, blk * 144);
        vc = vgetq_lane_u64::<0>(veor3q_u64(vc0, vc1, vc2));

        /* Final reduction: 128-bit vector + scalar CRCs -> 32-bit */
        crc0 = __crc32d(0, vgetq_lane_u64::<0>(x0));
        crc0 = __crc32d(crc0, vc ^ vgetq_lane_u64::<1>(x0));
        buf = buf2;
        len = end.offset_from(buf) as usize;
    }

    /* 3-way scalar CRC (24 bytes/iter) */
    if len >= 80 {
        let klen: usize = ((len - 8) / 24) * 8; /* Stride for 3-way parallel */
        let mut crc1: u32 = 0;
        let mut crc2: u32 = 0;
        let vc0: uint64x2_t;
        let vc1: uint64x2_t;
        let vc: u64;

        /* 3-way parallel scalar CRC */
        loop {
            crc0 = __crc32d(crc0, *(buf as *const u64));
            crc1 = __crc32d(crc1, *(buf.add(klen) as *const u64));
            crc2 = __crc32d(crc2, *(buf.add(klen * 2) as *const u64));
            buf = buf.add(8);
            len -= 24;
            if len < 32 {
                break;
            }
        }

        /* Combine the 3 CRCs */
        vc0 = crc_shift(crc0, klen * 2 + 8);
        vc1 = crc_shift(crc1, klen + 8);
        vc = vgetq_lane_u64::<0>(veorq_u64(vc0, vc1));

        /* Process final 8 bytes with combined CRC */
        buf = buf.add(klen * 2);
        crc0 = crc2;
        crc0 = __crc32d(crc0, *(buf as *const u64) ^ vc);
        buf = buf.add(8);
        len -= 8;
    }

    /* Process remaining bytes */
    while len >= size_of::<u64>() {
        crc0 = __crc32d(crc0, *(buf as *const u64));
        buf = buf.add(size_of::<u64>());
        len -= size_of::<u64>();
    }

    if len & size_of::<u32>() != 0 {
        crc0 = __crc32w(crc0, *(buf as *const u32));
        buf = buf.add(size_of::<u32>());
    }

    if len & size_of::<u16>() != 0 {
        crc0 = __crc32h(crc0, *(buf as *const u16));
        buf = buf.add(size_of::<u16>());
    }

    if len & size_of::<u8>() != 0 {
        crc0 = __crc32b(crc0, *buf);
    }

    !crc0
}

#[target_feature(enable = "crc,aes,sha3")]
pub unsafe fn crc32_copy_armv8_pmull_eor3(mut crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    crc = crc32_armv8_pmull_eor3(crc, src, len);
    copy_nonoverlapping(src, dst, len);
    crc
}
