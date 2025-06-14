/* adler32_lasx.rs -- compute the Adler-32 checksum of a data stream, based on Intel AVX2 implementation
 * Copyright (C) 1995-2011 Mark Adler
 * Copyright (C) 2022 Adam Stylinski
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * Authors:
 *   Brian Bockelman <bockelman@gmail.com>
 *   Adam Stylinski <kungfujesus06@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_p::*;
use crate::arch_functions::{adler32_fold_copy_lsx, adler32_lsx};
use crate::lasxintrin_ext::*;
use core::arch::asm;
use core::ptr::null_mut;

/* 32 bit horizontal sum */
macro_rules! hsum256 {
    ($res:literal, $x:literal, $sum2:literal, $t:literal) => {
        concat!(
            "xvbsrl.v $xr", $t, ", $xr", $x, ", 8\n",
            "xvadd.w $xr", $sum2, ", $xr", $x, ", $xr", $t, "\n",
            "xvpermi.d $xr", $t, ", $xr", $sum2, ", 0x2\n",
            "xvadd.w $xr", $sum2, ", $xr", $sum2, ", $xr", $t, "\n",
            "xvbsrl.v $xr", $t, ", $xr", $sum2, ", 4\n",
            "xvadd.w $xr", $sum2, ", $xr", $sum2, ", $xr", $t, "\n",
            "xvpickve2gr.wu ", $res, ", $xr", $sum2, ", 0",
        )
    };
}

macro_rules! partial_hsum256 {
    ($res:literal, $x:literal, $sum2:literal, $t:literal) => {
        concat!(
            "xvbsrl.v $xr", $t, ", $xr", $x, ", 8\n",
            "xvadd.w $xr", $sum2, ", $xr", $x, ", $xr", $t, "\n",
            "xvpermi.d $xr", $t, ", $xr", $sum2, ", 0x2\n",
            "xvadd.w $xr", $sum2, ", $xr", $sum2, ", $xr", $t, "\n",
            "xvpickve2gr.wu ", $res, ", $xr", $sum2, ", 0",
        )
    };
}

static dot2v: [i8; 32] = [32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17, 16, 15,
                          14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1];

#[inline]
#[target_feature(enable = "lasx")]
unsafe fn adler32_fold_copy_impl<const COPY: bool>(mut adler: u32, mut dst: *mut u8, mut src: *const u8, mut len: usize) -> u32 {
    if src.is_null() {
        return 1;
    }
    if len == 0 {
        return adler;
    }

    let (mut adler0, mut adler1): (u32, u32);
    adler1 = (adler >> 16) & 0xffff;
    adler0 = adler & 0xffff;

    loop {
        if len < 16 {
            if COPY {
                return adler32_copy_len_16(adler0, src, dst, len, adler1);
            } else {
                return adler32_len_16(adler0, src, len, adler1);
            }
        } else if len < 32 {
            if COPY {
                return adler32_fold_copy_lsx(adler, dst, src, len);
            } else {
                return adler32_lsx(adler, src, len);
            }
        }

        while len >= 32 {
            let mut k: usize = MIN!(len, NMAX as usize);
            k -= k % 32;
            len -= k;

            /*
               vs1 = adler + sum(c[i])
               vs2 = sum2 + 32 vs1 + sum( (32-i+1) c[i] )
            */
            /* x0 is zero, x1 is dot2v, x3 is dot3v, x4 is vs1, x5 is vs2, x6 is vs3, x8 is vs1_0 and x9 is vbuf */
            asm!(
                "xvldi $xr0, 0",
                "xvld $xr1, {dot2v}, 0",
                "xvrepli.h $xr3, 1",
                "xvori.b $xr4, $xr0, 0",
                "xvinsgr2vr.w $xr4, {adler0}, 0",
                "xvori.b $xr5, $xr0, 0",
                "xvinsgr2vr.w $xr5, {adler1}, 0",
                "xvori.b $xr8, $xr4, 0",
                "xvldi $xr6, 0",
                "2:",
                "xvld $xr9, {src}, 0",
                "addi.d {src}, {src}, 32",
                "addi.d {k}, {k}, -32",
                lasx_sad_bu!(11, 9, 0), // Sum of abs diff, resulting in 2 x int32's
                ".if {COPY}",
                "xvst $xr9, {dst}, 0",
                "addi.d {dst}, {dst}, 32",
                ".endif",
                "xvadd.w $xr4, $xr4, $xr11",
                "xvadd.w $xr6, $xr6, $xr8",
                "xvmulwod.h.bu.b $xr12, $xr9, $xr1",
                "xvmulwev.h.bu.b $xr13, $xr9, $xr1",
                "xvsadd.h $xr12, $xr12, $xr13", // sum 32 uint8s to 16 shorts
                "xvmulwev.w.h $xr13, $xr12, $xr3",
                "xvmaddwod.w.h $xr13, $xr12, $xr3", // sum 16 shorts to 8 uint32s
                "xvadd.w $xr5, $xr13, $xr5",
                "xvori.b $xr8, $xr4, 0",
                "bgeu {k}, {t}, 2b",

                /* Defer the multiplication with 32 to outside of the loop */
                "xvslli.w $xr6, $xr6, 5",
                "xvadd.w $xr5, $xr5, $xr6",
                partial_hsum256!("{adler0}", 4, 11, 12),
                hsum256!("{adler1}", 5, 11, 12),
                COPY = const COPY as i32,
                dot2v = in(reg) &dot2v,
                adler0 = inout(reg) adler0,
                adler1 = inout(reg) adler1,
                src = inout(reg) src,
                dst = inout(reg) dst,
                k = inout(reg) k => _,
                t = in(reg) 32usize,
                out("$xr0") _, out("$xr1") _, out("$xr3") _, out("$xr4") _, out("$xr5") _, out("$xr6") _, out("$xr8") _,
                out("$xr9") _, out("$xr11") _, out("$xr12") _, out("$xr13") _,
                options(nostack),
            );

            adler0 %= BASE;
            adler1 %= BASE;
        }

        adler = adler0 | (adler1 << 16);

        if len == 0 {
            break;
        }
    }

    adler
}

#[target_feature(enable = "lasx")]
pub unsafe fn adler32_lasx(adler: u32, src: *const u8, len: usize) -> u32 {
    adler32_fold_copy_impl::<false>(adler, null_mut(), src, len)
}

#[target_feature(enable = "lasx")]
pub unsafe fn adler32_fold_copy_lasx(adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    adler32_fold_copy_impl::<true>(adler, dst, src, len)
}
