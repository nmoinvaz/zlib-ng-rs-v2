/* compare256_neon.rs - NEON version of compare256
 * Copyright (C) 2022 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::fallback_builtins::zng_first_diff_byte64;
use crate::match_tpl::*;
#[cfg(any(target_arch = "aarch64", target_arch = "arm64ec"))]
use crate::neon_intrins::*;
use crate::zmemory::*;
use crate::zutil::*;
#[cfg(any(target_arch = "aarch64", target_arch = "arm64ec"))]
use core::arch::asm;
use core::ffi::{c_uchar, c_uint};
#[cfg(target_arch = "arm")]
use neon::*;

/* The intrinsics of core::arch::arm are not stable yet, so these leave the vectors to the compiler. */
#[cfg(target_arch = "arm")]
mod neon {
    use core::mem::transmute;

    pub type uint8x16_t = [u8; 16];
    pub type uint64x2_t = [u64; 2];

    #[inline(always)]
    pub unsafe fn vld1q_u8(ptr: *const u8) -> uint8x16_t {
        *(ptr as *const uint8x16_t)
    }

    #[inline(always)]
    pub fn veorq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
        core::array::from_fn(|i| a[i] ^ b[i])
    }

    #[inline(always)]
    pub fn vreinterpretq_u64_u8(a: uint8x16_t) -> uint64x2_t {
        unsafe { transmute(a) }
    }

    #[inline(always)]
    pub fn vgetq_lane_u64<const LANE: usize>(v: uint64x2_t) -> u64 {
        v[LANE]
    }
}

#[inline(always)]
unsafe fn compare256_neon_static(mut src0: *const u8, mut src1: *const u8) -> u32 {
    let mut len: u32 = 16;
    let mut diff: u64;

    /* Most mismatches occur in the first 16 bytes. Scalar loads avoid the NEON to GPR transfer. */
    diff = zng_memread_8(src0) ^ zng_memread_8(src1);
    if diff != 0 {
        return zng_first_diff_byte64(diff);
    }
    diff = zng_memread_8(src0.add(8)) ^ zng_memread_8(src1.add(8));
    if diff != 0 {
        return 8 + zng_first_diff_byte64(diff);
    }
    src0 = src0.add(16);
    src1 = src1.add(16);

    #[cfg(any(target_arch = "aarch64", target_arch = "arm64ec"))]
    let offset: isize = (src0 as isize).wrapping_sub(src1 as isize);

    loop {
        let (a, b, cmp): (uint8x16_t, uint8x16_t, uint8x16_t);
        let mut lane: u64;

        /* Force post-indexed loads; the inlined longest_match loop otherwise emits a
         * separate add per iteration. */
        #[cfg(any(target_arch = "aarch64", target_arch = "arm64ec"))]
        asm!(
            "ldr {a:q}, [{src1}, {offset}]",
            "ldr {b:q}, [{src1}], #16",
            a = out(vreg) a,
            b = out(vreg) b,
            src1 = inout(reg) src1,
            offset = in(reg) offset,
            options(nostack, preserves_flags, readonly),
        );
        #[cfg(target_arch = "arm")]
        {
            a = vld1q_u8(src0);
            b = vld1q_u8(src1);
            src0 = src0.add(16);
            src1 = src1.add(16);
        }

        cmp = veorq_u8(a, b);

        lane = vgetq_lane_u64::<0>(vreinterpretq_u64_u8(cmp));
        if lane != 0 {
            return len + zng_first_diff_byte64(lane);
        }
        len += 8;
        lane = vgetq_lane_u64::<1>(vreinterpretq_u64_u8(cmp));
        if lane != 0 {
            return len + zng_first_diff_byte64(lane);
        }
        len += 8;
        if len >= 256 {
            break;
        }
    }

    256
}

pub unsafe fn compare256_neon(src0: *const u8, src1: *const u8) -> u32 {
    compare256_neon_static(src0, src1)
}

match_tpl!(longest_match_neon, compare256_neon_static, false, false);
match_tpl!(longest_match_slow_knuth_neon, compare256_neon_static, true, false);
match_tpl!(longest_match_slow_roll_neon, compare256_neon_static, true, true);
