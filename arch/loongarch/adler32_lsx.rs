/* adler32_lsx.rs -- compute the Adler-32 checksum of a data stream, based on Intel SSE4.2 implementation
 * Copyright (C) 1995-2011 Mark Adler
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * Authors:
 *   Adam Stylinski <kungfujesus06@gmail.com>
 *   Brian Bockelman <bockelman@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_p::*;
use crate::lsxintrin_ext::*;
use core::arch::asm;
use core::ptr::null_mut;

macro_rules! partial_hsum {
    ($res:literal, $x:literal, $t:literal) => {
        concat!(
            "vbsrl.v $vr", $t, ", $vr", $x, ", 8\n",
            "vadd.w $vr", $t, ", $vr", $x, ", $vr", $t, "\n",
            "vpickve2gr.w ", $res, ", $vr", $t, ", 0",
        )
    };
}

macro_rules! hsum {
    ($res:literal, $x:literal, $sum2:literal, $sum3:literal) => {
        concat!(
            "vilvh.d $vr", $sum2, ", $vr", $x, ", $vr", $x, "\n",
            "vadd.w $vr", $sum2, ", $vr", $x, ", $vr", $sum2, "\n",
            "vshuf4i.w $vr", $sum3, ", $vr", $sum2, ", 0x01\n",
            "vadd.w $vr", $sum3, ", $vr", $sum2, ", $vr", $sum3, "\n",
            "vpickve2gr.w ", $res, ", $vr", $sum3, ", 0",
        )
    };
}

/* Multiply the unsigned bytes of $a by the signed bytes of $b, then add the products up to 32 bit integers. */
macro_rules! vsum2 {
    ($dst:literal, $a:literal, $b:literal, $dot3v:literal, $t:literal) => {
        concat!(
            "vmulwev.h.bu.b $vr", $dst, ", $vr", $a, ", $vr", $b, "\n",
            "vmulwod.h.bu.b $vr", $t, ", $vr", $a, ", $vr", $b, "\n",
            "vsadd.h $vr", $t, ", $vr", $dst, ", $vr", $t, "\n",
            "vmulwev.w.h $vr", $dst, ", $vr", $t, ", $vr", $dot3v, "\n",
            "vmaddwod.w.h $vr", $dst, ", $vr", $t, ", $vr", $dot3v,
        )
    };
}

static dot2v: [i8; 16] = [32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17];
static dot2v_0: [i8; 16] = [16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1];

#[inline]
#[target_feature(enable = "lsx")]
unsafe fn adler32_fold_copy_impl<const COPY: bool>(adler: u32, mut dst: *mut u8, mut src: *const u8, mut len: usize) -> u32 {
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
        }

        let mut k: usize;

        while len >= 16 {
            k = MIN!(len, NMAX as usize);
            k -= k % 16;
            len -= k;

            /*
               vs1 = adler + sum(c[i])
               vs2 = sum2 + 16 vs1 + sum( (16-i+1) c[i] )
            */
            /* v0 is zero, v1 is dot2v, v2 is dot2v_0, v3 is dot3v, v4 is vs1, v5 is vs2, v6 is vs3, v7 is vs2_0,
             * v8 is vs1_0, v9 is vbuf and v10 is vbuf_0 */
            asm!(
                "vldi $vr0, 0",
                "vld $vr1, {dot2v}, 0",
                "vld $vr2, {dot2v_0}, 0",
                "vrepli.h $vr3, 1",
                "vori.b $vr4, $vr0, 0",
                "vinsgr2vr.w $vr4, {adler0}, 0",
                "vori.b $vr5, $vr0, 0",
                "vinsgr2vr.w $vr5, {adler1}, 0",
                "vldi $vr6, 0",
                "vldi $vr7, 0",
                "vori.b $vr8, $vr4, 0",

                "ori {t}, $zero, 32",
                "bltu {k}, {t}, 3f",
                "2:",
                "vld $vr9, {src}, 0",
                "vld $vr10, {src}, 16",
                "addi.d {src}, {src}, 32",
                "addi.d {k}, {k}, -32",
                lsx_sad_bu!(11, 9, 0),
                lsx_sad_bu!(12, 10, 0),
                ".if {COPY}",
                "vst $vr9, {dst}, 0",
                "vst $vr10, {dst}, 16",
                "addi.d {dst}, {dst}, 32",
                ".endif",
                "vadd.w $vr4, $vr11, $vr4",
                "vadd.w $vr6, $vr8, $vr6",
                vsum2!(13, 9, 1, 3, 15),
                vsum2!(14, 10, 2, 3, 15),
                "vadd.w $vr4, $vr12, $vr4",
                "vadd.w $vr5, $vr13, $vr5",
                "vadd.w $vr7, $vr14, $vr7",
                "vori.b $vr8, $vr4, 0",
                "bgeu {k}, {t}, 2b",
                "3:",

                "vadd.w $vr5, $vr7, $vr5",
                "vslli.w $vr6, $vr6, 5",
                "vadd.w $vr5, $vr6, $vr5",
                "vldi $vr6, 0",

                "ori {t}, $zero, 16",
                "bltu {k}, {t}, 5f",
                "4:",
                "vld $vr9, {src}, 0",
                "addi.d {src}, {src}, 16",
                "addi.d {k}, {k}, -16",
                lsx_sad_bu!(11, 9, 0),
                vsum2!(13, 9, 2, 3, 15),
                "vadd.w $vr4, $vr11, $vr4",
                "vadd.w $vr6, $vr8, $vr6",
                "vadd.w $vr5, $vr13, $vr5",
                "vori.b $vr8, $vr4, 0",
                ".if {COPY}",
                "vst $vr9, {dst}, 0",
                "addi.d {dst}, {dst}, 16",
                ".endif",
                "bgeu {k}, {t}, 4b",
                "5:",

                "vslli.w $vr6, $vr6, 4",
                "vadd.w $vr5, $vr5, $vr6",
                partial_hsum!("{adler0}", 4, 11),
                hsum!("{adler1}", 5, 11, 12),
                COPY = const COPY as i32,
                dot2v = in(reg) &dot2v,
                dot2v_0 = in(reg) &dot2v_0,
                adler0 = inout(reg) adler0,
                adler1 = inout(reg) adler1,
                src = inout(reg) src,
                dst = inout(reg) dst,
                k = inout(reg) k => _,
                t = out(reg) _,
                out("$vr0") _, out("$vr1") _, out("$vr2") _, out("$vr3") _, out("$vr4") _, out("$vr5") _, out("$vr6") _,
                out("$vr7") _, out("$vr8") _, out("$vr9") _, out("$vr10") _, out("$vr11") _, out("$vr12") _,
                out("$vr13") _, out("$vr14") _, out("$vr15") _,
                options(nostack),
            );

            adler0 %= BASE;
            adler1 %= BASE;
        }

        /* If this is true, there's fewer than 16 elements remaining */
        if len == 0 {
            break;
        }
    }

    adler0 | (adler1 << 16)
}

#[target_feature(enable = "lsx")]
pub unsafe fn adler32_lsx(adler: u32, src: *const u8, len: usize) -> u32 {
    adler32_fold_copy_impl::<false>(adler, null_mut(), src, len)
}

#[target_feature(enable = "lsx")]
pub unsafe fn adler32_fold_copy_lsx(adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    adler32_fold_copy_impl::<true>(adler, dst, src, len)
}
