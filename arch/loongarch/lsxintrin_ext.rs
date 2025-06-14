/* lsxintrin_ext.rs
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* The intrinsics of core::arch::loongarch64 are not stable yet, so these give the text for asm!.
 * They take the numbers of the vector registers and can change every register but the inputs. */

macro_rules! lsx_sad_bu {
    ($dst:literal, $a:literal, $b:literal) => {
        concat!(
            "vabsd.bu $vr", $dst, ", $vr", $a, ", $vr", $b, "\n",
            "vhaddw.hu.bu $vr", $dst, ", $vr", $dst, ", $vr", $dst, "\n",
            "vhaddw.wu.hu $vr", $dst, ", $vr", $dst, ", $vr", $dst, "\n",
            "vhaddw.du.wu $vr", $dst, ", $vr", $dst, ", $vr", $dst,
        )
    };
}
pub(crate) use lsx_sad_bu;

macro_rules! lsx_movemask_b {
    ($res:literal, $v:literal, $t:literal) => {
        concat!(
            "vmskltz.b $vr", $t, ", $vr", $v, "\n",
            "vpickve2gr.w ", $res, ", $vr", $t, ", 0",
        )
    };
}
#[allow(unused_imports)]
pub(crate) use lsx_movemask_b;

macro_rules! lsx_shuffle_b {
    ($dst:literal, $a:literal, $b:literal, $msb_mask:literal, $t:literal) => {
        concat!(
            /* most significant bit is set - negative 8-bit integer */
            "vslti.b $vr", $msb_mask, ", $vr", $b, ", 0\n",

            /* shuffle, clear msb in indices vector b */
            "vandi.b $vr", $t, ", $vr", $b, ", 0xF\n",
            "vshuf.b $vr", $dst, ", $vr", $a, ", $vr", $a, ", $vr", $t, "\n",

            /* invert and apply mask - clear dst-element if b-msb is set */
            "vandn.v $vr", $dst, ", $vr", $msb_mask, ", $vr", $dst,
        )
    };
}
pub(crate) use lsx_shuffle_b;
