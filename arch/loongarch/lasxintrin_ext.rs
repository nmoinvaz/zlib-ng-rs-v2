/* lasxintrin_ext.rs
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* The intrinsics of core::arch::loongarch64 are not stable yet, so these give the text for asm!.
 * They take the numbers of the vector registers and can change every register but the inputs. */

macro_rules! lasx_zextsi128_si256 {
    ($out:literal, $in:literal) => {
        concat!("xvldi $xr", $out, ", 0\n", "xvpermi.q $xr", $out, ", $xr", $in, ", 0x20")
    };
}
pub(crate) use lasx_zextsi128_si256;

/* Unlike the others this leaves its result in the register of $inhi. */
macro_rules! lasx_set_si128 {
    ($inhi:literal, $inlo:literal) => {
        concat!("xvpermi.q $xr", $inhi, ", $xr", $inlo, ", 0x20")
    };
}
pub(crate) use lasx_set_si128;

macro_rules! lasx_broadcastsi128_si256 {
    ($in:literal) => {
        lasx_set_si128!($in, $in)
    };
}
pub(crate) use lasx_broadcastsi128_si256;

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
