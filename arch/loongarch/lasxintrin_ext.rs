/* lasxintrin_ext.rs
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* The intrinsics of core::arch::loongarch64 are not stable yet, so these give the text for asm!.
 * They take the numbers of the vector registers and can change every register but the inputs. */

macro_rules! lasx_zext_128 {
    ($dest:literal, $src:literal) => {
        concat!("xvldi $xr", $dest, ", 0\n", "xvpermi.q $xr", $dest, ", $xr", $src, ", 0x30")
    };
}
pub(crate) use lasx_zext_128;

/* Unlike the others this leaves its result in the register of $lo. */
macro_rules! __lasx_concat_128 {
    ($lo:literal, $hi:literal) => {
        concat!("xvpermi.q $xr", $lo, ", $xr", $hi, ", 0x02")
    };
}
pub(crate) use __lasx_concat_128;

macro_rules! lasx_broadcast_128 {
    ($in:literal) => {
        __lasx_concat_128!($in, $in)
    };
}
pub(crate) use lasx_broadcast_128;

macro_rules! lasx_sad_bu {
    ($dst:literal, $a:literal, $b:literal) => {
        concat!(
            "xvabsd.bu $xr", $dst, ", $xr", $a, ", $xr", $b, "\n",
            "xvhaddw.hu.bu $xr", $dst, ", $xr", $dst, ", $xr", $dst, "\n",
            "xvhaddw.wu.hu $xr", $dst, ", $xr", $dst, ", $xr", $dst, "\n",
            "xvhaddw.du.wu $xr", $dst, ", $xr", $dst, ", $xr", $dst,
        )
    };
}
pub(crate) use lasx_sad_bu;

/* Uses the register $t for a part of the result. */
macro_rules! lasx_maddubs_w_h {
    ($dst:literal, $a:literal, $b:literal, $t:literal) => {
        concat!(
            "xvmulwod.h.bu.b $xr", $dst, ", $xr", $a, ", $xr", $b, "\n",
            "xvmulwev.h.bu.b $xr", $t, ", $xr", $a, ", $xr", $b, "\n",
            "xvsadd.h $xr", $dst, ", $xr", $dst, ", $xr", $t,
        )
    };
}
pub(crate) use lasx_maddubs_w_h;

macro_rules! lasx_madd_w_h {
    ($dst:literal, $a:literal, $b:literal) => {
        concat!(
            "xvmulwev.w.h $xr", $dst, ", $xr", $a, ", $xr", $b, "\n",
            "xvmaddwod.w.h $xr", $dst, ", $xr", $a, ", $xr", $b,
        )
    };
}
pub(crate) use lasx_madd_w_h;

macro_rules! lasx_movemask_b {
    ($res:literal, $v:literal, $t:literal, $tmp:literal) => {
        concat!(
            "xvmskltz.b $xr", $t, ", $xr", $v, "\n",
            "xvpickve2gr.w ", $res, ", $xr", $t, ", 0\n",
            "xvpickve2gr.w ", $tmp, ", $xr", $t, ", 4\n",
            "slli.w ", $tmp, ", ", $tmp, ", 16\n",
            "or ", $res, ", ", $res, ", ", $tmp,
        )
    };
}
#[allow(unused_imports)]
pub(crate) use lasx_movemask_b;

/* See: lsx_shuffle_b */
macro_rules! lasx_shuffle_b {
    ($dst:literal, $a:literal, $b:literal, $msb_mask:literal, $t:literal) => {
        concat!(
            "xvslti.b $xr", $msb_mask, ", $xr", $b, ", 0\n",
            "xvandi.b $xr", $t, ", $xr", $b, ", 0xF\n",
            "xvshuf.b $xr", $dst, ", $xr", $a, ", $xr", $a, ", $xr", $t, "\n",
            "xvandn.v $xr", $dst, ", $xr", $msb_mask, ", $xr", $dst,
        )
    };
}
pub(crate) use lasx_shuffle_b;
