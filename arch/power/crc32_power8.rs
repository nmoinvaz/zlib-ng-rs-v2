/* crc32 for POWER8 using VSX instructions
 * Copyright (C) 2021 IBM Corporation
 *
 * Author: Rogerio Alves <rogealve@br.ibm.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * Calculate the checksum of data that is 16 byte aligned and a multiple of
 * 16 bytes.
 *
 * The first step is to reduce it to 1024 bits. We do this in 8 parallel
 * chunks in order to mask the latency of the vpmsum instructions. If we
 * have more than 32 kB of data to checksum we repeat this step multiple
 * times, passing in the previous 1024 bits.
 *
 * The next step is to reduce the 1024 bits to 64 bits. This step adds
 * 32 bits of 0s to the end - this matches what a CRC does. We just
 * calculate constants that land the data in this 32 bits.
 *
 * We then use fixed point Barrett reduction to compute a mod n over GF(2)
 * for n = CRC using POWER8 instructions. We use x = 32.
 *
 * http://en.wikipedia.org/wiki/Barrett_reduction
 *
 * This code uses gcc vector builtins instead using assembly directly.
 */

use crate::crc32_constants::*;
use crate::crc32_braid_tbl::crc_table;
use crate::power_intrins::*;
use core::arch::asm;
use core::ffi::{c_uchar, c_uint, c_ulong};
use core::ptr::copy_nonoverlapping;

const MAX_SIZE: c_ulong = 32768;
const VMX_ALIGN: c_ulong = 16;
const VMX_ALIGN_MASK: c_ulong = VMX_ALIGN - 1;

unsafe fn crc32_align(mut crc: c_uint, mut p: *const c_uchar, mut len: c_ulong) -> c_uint {
    while len != 0 {
        len -= 1;
        crc = crc_table[((crc ^ *p as c_uint) & 0xff) as usize] ^ (crc >> 8);
        p = p.add(1);
    }
    crc
}

pub unsafe fn crc32_power8(mut crc: u32, mut p: *const c_uchar, _len: usize) -> u32 {
    let prealign: c_uint;
    let tail: c_uint;

    let mut len: c_ulong = _len as c_ulong;

    if p.is_null() {
        return 0;
    }

    crc ^= 0xffffffff;

    'out: {
        if len < VMX_ALIGN + VMX_ALIGN_MASK {
            crc = crc32_align(crc, p, len);
            break 'out;
        }

        if p as c_ulong & VMX_ALIGN_MASK != 0 {
            prealign = (VMX_ALIGN - (p as c_ulong & VMX_ALIGN_MASK)) as c_uint;
            crc = crc32_align(crc, p, prealign as c_ulong);
            len -= prealign as c_ulong;
            p = p.add(prealign as usize);
        }

        crc = __crc32_vpmsum(crc, p, len & !VMX_ALIGN_MASK);

        tail = (len & VMX_ALIGN_MASK) as c_uint;
        if tail != 0 {
            p = p.add((len & !VMX_ALIGN_MASK) as usize);
            crc = crc32_align(crc, p, tail as c_ulong);
        }
    }

    crc ^= 0xffffffff;

    crc
}

pub unsafe fn crc32_copy_power8(mut crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    crc = crc32_power8(crc, src, len);
    copy_nonoverlapping(src, dst, len);
    crc
}

#[cfg(target_endian = "big")]
macro_rules! VEC_PERM {
    ($vr:expr) => { $vr = $vr.swap_bytes() };
}
/* Byte reverse permute constant BE. */
#[cfg(target_endian = "big")]
static vperm_const: vector = 0x0F0E0D0C0B0A09080706050403020100;
#[cfg(target_endian = "little")]
macro_rules! VEC_PERM {
    ($vr:expr) => {};
}

/* Each of the n rounds calculates the CRC for a 128-byte block.
 *
 * When we have a load-store in a single-dispatch group and address overlap
 * such that forward is not allowed (load-hit-store) the group must be flushed.
 * A group ending NOP (ori 2, 2, 0) prevents the flush.
 */
#[inline]
unsafe fn main_loop(
    v: &mut [vector; 8],
    va: &mut [vector; 8],
    vdata: &mut [vector; 8],
    vconst2: vector,
    offset: &mut c_uint,
    mut p: *const c_uchar,
    n: c_ulong,
) -> *const c_uchar {
    let offset_end: usize;

    asm!(
        "lvx 0, 0, {v}",
        "lvx 1, {x16}, {v}",
        "lvx 2, {x32}, {v}",
        "lvx 3, {x48}, {v}",
        "lvx 4, {x64}, {v}",
        "lvx 5, {x80}, {v}",
        "lvx 6, {x96}, {v}",
        "lvx 7, {x112}, {v}",
        "lvx 8, 0, {va}",
        "lvx 9, {x16}, {va}",
        "lvx 10, {x32}, {va}",
        "lvx 11, {x48}, {va}",
        "lvx 12, {x64}, {va}",
        "lvx 13, {x80}, {va}",
        "lvx 14, {x96}, {va}",
        "lvx 15, {x112}, {va}",
        "lvx 16, 0, {vdata}",
        "lvx 17, {x16}, {vdata}",
        "lvx 18, {x32}, {vdata}",
        "lvx 19, {x48}, {vdata}",
        "lvx 20, {x64}, {vdata}",
        "lvx 21, {x80}, {vdata}",
        "lvx 22, {x96}, {vdata}",
        "lvx 23, {x112}, {vdata}",
        "lvx 25, 0, {vconst2}",
        #[cfg(target_endian = "big")]
        "lvx 26, 0, {vperm_const}",
        "mtctr {n}",
        "2:",
        "lvx 24, {offset}, {table}",
        "addi {offset}, {offset}, 16",
        "ori 2, 2, 0",

        "vxor 0, 0, 8",
        "vpmsumd 8, 16, 25",
        "lvx 16, 0, {p}",
        #[cfg(target_endian = "big")]
        "vperm 16, 16, 16, 26",
        "ori 2, 2, 0",

        "vxor 1, 1, 9",
        "vpmsumd 9, 17, 25",
        "lvx 17, {x16}, {p}",
        #[cfg(target_endian = "big")]
        "vperm 17, 17, 17, 26",
        "ori 2, 2, 0",

        "vxor 2, 2, 10",
        "vpmsumd 10, 18, 25",
        "lvx 18, {x32}, {p}",
        #[cfg(target_endian = "big")]
        "vperm 18, 18, 18, 26",
        "ori 2, 2, 0",

        "vxor 3, 3, 11",
        "vpmsumd 11, 19, 25",
        "lvx 19, {x48}, {p}",
        #[cfg(target_endian = "big")]
        "vperm 19, 19, 19, 26",

        "lvx 25, {offset}, {table}",
        "ori 2, 2, 0",

        "vxor 4, 4, 12",
        "vpmsumd 12, 20, 24",
        "lvx 20, {x64}, {p}",
        #[cfg(target_endian = "big")]
        "vperm 20, 20, 20, 26",
        "ori 2, 2, 0",

        "vxor 5, 5, 13",
        "vpmsumd 13, 21, 24",
        "lvx 21, {x80}, {p}",
        #[cfg(target_endian = "big")]
        "vperm 21, 21, 21, 26",
        "ori 2, 2, 0",

        "vxor 6, 6, 14",
        "vpmsumd 14, 22, 24",
        "lvx 22, {x96}, {p}",
        #[cfg(target_endian = "big")]
        "vperm 22, 22, 22, 26",
        "ori 2, 2, 0",

        "vxor 7, 7, 15",
        "vpmsumd 15, 23, 24",
        "lvx 23, {x112}, {p}",
        #[cfg(target_endian = "big")]
        "vperm 23, 23, 23, 26",

        "addi {p}, {p}, 128",
        "bdnz 2b",
        "stvx 0, 0, {v}",
        "stvx 1, {x16}, {v}",
        "stvx 2, {x32}, {v}",
        "stvx 3, {x48}, {v}",
        "stvx 4, {x64}, {v}",
        "stvx 5, {x80}, {v}",
        "stvx 6, {x96}, {v}",
        "stvx 7, {x112}, {v}",
        "stvx 8, 0, {va}",
        "stvx 9, {x16}, {va}",
        "stvx 10, {x32}, {va}",
        "stvx 11, {x48}, {va}",
        "stvx 12, {x64}, {va}",
        "stvx 13, {x80}, {va}",
        "stvx 14, {x96}, {va}",
        "stvx 15, {x112}, {va}",
        "stvx 16, 0, {vdata}",
        "stvx 17, {x16}, {vdata}",
        "stvx 18, {x32}, {vdata}",
        "stvx 19, {x48}, {vdata}",
        "stvx 20, {x64}, {vdata}",
        "stvx 21, {x80}, {vdata}",
        "stvx 22, {x96}, {vdata}",
        "stvx 23, {x112}, {vdata}",
        v = in(reg) v.as_mut_ptr(),
        va = in(reg) va.as_mut_ptr(),
        vdata = in(reg) vdata.as_mut_ptr(),
        vconst2 = in(reg) &raw const vconst2,
        #[cfg(target_endian = "big")]
        vperm_const = in(reg) &raw const vperm_const,
        table = in(reg) &raw const vcrc_const,
        offset = inout(reg_nonzero) *offset as usize => offset_end,
        p = inout(reg_nonzero) p,
        n = in(reg) n,
        x16 = in(reg_nonzero) 16usize,
        x32 = in(reg_nonzero) 32usize,
        x48 = in(reg_nonzero) 48usize,
        x64 = in(reg_nonzero) 64usize,
        x80 = in(reg_nonzero) 80usize,
        x96 = in(reg_nonzero) 96usize,
        x112 = in(reg_nonzero) 112usize,
        out("v0") _,
        out("v1") _,
        out("v2") _,
        out("v3") _,
        out("v4") _,
        out("v5") _,
        out("v6") _,
        out("v7") _,
        out("v8") _,
        out("v9") _,
        out("v10") _,
        out("v11") _,
        out("v12") _,
        out("v13") _,
        out("v14") _,
        out("v15") _,
        out("v16") _,
        out("v17") _,
        out("v18") _,
        out("v19") _,
        out("v20") _,
        out("v21") _,
        out("v22") _,
        out("v23") _,
        out("v24") _,
        out("v25") _,
        #[cfg(target_endian = "big")]
        out("v26") _,
        out("ctr") _,
        options(nostack),
    );
    *offset = offset_end as c_uint;
    p
}

unsafe fn __crc32_vpmsum(crc: c_uint, mut p: *const c_uchar, len: c_ulong) -> c_uint {
    let vzero: vector = 0;
    let vones: vector = vector::MAX;

    let vmask_32bit: vector = vec_sld(vzero, vones, 4);

    let vmask_64bit: vector = vec_sld(vzero, vones, 8);

    let vcrc: vector;

    let mut vconst1: vector;
    let mut vconst2: vector;

    /* vdata will contain our data (p). */
    let mut vdata: [vector; 8] = [0; 8];

    /* v will contain our checksums */
    let mut v: [vector; 8] = [0; 8];

    /* Vector auxiliary variables. */
    let mut va: [vector; 8] = [0; 8];

    let short_const: *const c_uchar = &raw const vcrc_short_const as *const c_uchar;
    let mut offset: c_uint; /* Constant table offset. */

    let mut i: c_ulong; /* Counter. */
    let mut chunks: c_ulong;

    let mut block_size: c_ulong;

    /* Align by 128 bits. The last 128 bit block will be processed at end. */
    let mut length: c_ulong = len & !127;

    vcrc = crc as vector;

    /* Short version. */
    if len < 256 {
        /* Calculate where in the constant table we need to start. */
        offset = 256 - len as c_uint;

        vconst1 = vec_ld(offset, short_const);
        vdata[0] = vec_ld(0, p);
        VEC_PERM!(vdata[0]);

        /* xor initial value */
        vdata[0] ^= vcrc;

        vdata[0] = __builtin_crypto_vpmsumw(vdata[0], vconst1);
        v[0] ^= vdata[0];

        i = 16;
        while i < len {
            vconst1 = vec_ld(offset + i as c_uint, short_const);
            vdata[0] = vec_ld(i as c_uint, p);
            VEC_PERM!(vdata[0]);
            vdata[0] = __builtin_crypto_vpmsumw(vdata[0], vconst1);
            v[0] ^= vdata[0];
            i += 16;
        }
    } else {
        /* Load initial values. */
        for k in 0..8 {
            vdata[k] = vec_ld(16 * k as c_uint, p);
            VEC_PERM!(vdata[k]);
        }

        /* xor in initial value */
        vdata[0] ^= vcrc;

        p = p.add(128);

        loop {
            /* Checksum in blocks of MAX_SIZE. */
            block_size = length;
            if block_size > MAX_SIZE {
                block_size = MAX_SIZE;
            }

            length = length - block_size;

            /*
             * Work out the offset into the constants table to start at. Each
             * constant is 16 bytes, and it is used against 128 bytes of input
             * data - 128 / 16 = 8
             */
            offset = (MAX_SIZE / 8 - block_size / 8) as c_uint;
            /* We reduce our final 128 bytes in a separate step */
            chunks = block_size / 128 - 1;

            vconst1 = vec_ld(offset, &raw const vcrc_const as *const c_uchar);

            for k in 0..8 {
                va[k] = __builtin_crypto_vpmsumd(vdata[k], vconst1);
            }

            if chunks > 1 {
                offset += 16;
                vconst2 = vec_ld(offset, &raw const vcrc_const as *const c_uchar);

                for k in 0..8 {
                    vdata[k] = vec_ld(16 * k as c_uint, p);
                    VEC_PERM!(vdata[k]);
                }

                p = p.add(128);

                /*
                 * main loop. Each iteration calculates the CRC for a 128-byte
                 * block.
                 */
                if chunks > 2 {
                    p = main_loop(&mut v, &mut va, &mut vdata, vconst2, &mut offset, p, chunks - 2);
                }

                /* First cool down */
                vconst1 = vec_ld(offset, &raw const vcrc_const as *const c_uchar);
                offset += 16;

                for k in 0..8 {
                    v[k] ^= va[k];
                    va[k] = __builtin_crypto_vpmsumd(vdata[k], vconst1);
                }
            } /* else */

            /* Second cool down. */
            for k in 0..8 {
                v[k] ^= va[k];
            }

            /*
             * vpmsumd produces a 96 bit result in the least significant bits
             * of the register. Since we are bit reflected we have to shift it
             * left 32 bits so it occupies the least significant bits in the
             * bit reflected domain.
             */
            for k in 0..8 {
                v[k] = vec_sld(v[k], vzero, 4);
            }

            /* xor with the last 1024 bits. */
            for k in 0..8 {
                va[k] = vec_ld(16 * k as c_uint, p);
                VEC_PERM!(va[k]);
            }

            p = p.add(128);

            for k in 0..8 {
                vdata[k] = v[k] ^ va[k];
            }

            /* Check if we have more blocks to process */
            if length == 0 {
                break;
            }

            /* zero v */
            v = [0; 8];
            length = length + 128;
        }

        /* Calculate how many bytes we have left. */
        length = len & 127;

        /* Calculate where in (short) constant table we need to start. */
        offset = 128 - length as c_uint;

        for k in 0..8 {
            v[k] = vec_ld(offset + 16 * k as c_uint, short_const);
        }

        offset += 128;

        for k in 0..8 {
            v[k] = __builtin_crypto_vpmsumw(vdata[k], v[k]);
        }

        /* Now reduce the tail (0-112 bytes). */
        i = 0;
        while i < length {
            vdata[0] = vec_ld(i as c_uint, p);
            VEC_PERM!(vdata[0]);
            va[0] = vec_ld(offset + i as c_uint, short_const);
            va[0] = __builtin_crypto_vpmsumw(vdata[0], va[0]);
            v[0] ^= va[0];
            i += 16;
        }

        /* xor all parallel chunks together. */
        v[0] ^= v[1];
        v[2] ^= v[3];
        v[4] ^= v[5];
        v[6] ^= v[7];

        v[0] ^= v[2];
        v[4] ^= v[6];

        v[0] ^= v[4];
    }

    /* Barrett Reduction */
    vconst1 = vec_ld(0, &raw const v_Barrett_const as *const c_uchar);
    vconst2 = vec_ld(16, &raw const v_Barrett_const as *const c_uchar);

    v[1] = vec_sld(v[0], v[0], 8);
    v[0] ^= v[1];

    /* shift left one bit */
    v[0] <<= 1;

    v[0] &= vmask_64bit;

    /*
     * The reflected version of Barrett reduction. Instead of bit
     * reflecting our data (which is expensive to do), we bit reflect our
     * constants and our algorithm, which means the intermediate data in
     * our vector registers goes from 0-63 instead of 63-0. We can reflect
     * the algorithm because we don't carry in mod 2 arithmetic.
     */

    /* bottom 32 bits of a */
    v[1] = v[0] & vmask_32bit;

    /* ma */
    v[1] = __builtin_crypto_vpmsumd(v[1], vconst1);

    /* bottom 32bits of ma */
    v[1] &= vmask_32bit;
    /* qn */
    v[1] = __builtin_crypto_vpmsumd(v[1], vconst2);
    /* a - qn, subtraction is xor in GF(2) */
    v[0] ^= v[1];

    /*
     * Since we are bit reflected, the result (ie the low 32 bits) is in
     * the high 32 bits. We just need to shift it left 4 bytes
     * V0 [ 0 1 X 3 ]
     * V0 [ 0 X 2 3 ]
     */

    /* shift result into top 64 bits of */
    v[0] = vec_sld(v[0], vzero, 4);

    (v[0] >> 64) as c_uint
}
