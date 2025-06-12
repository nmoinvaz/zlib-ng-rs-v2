/* lasxintrin_ext.rs
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* The intrinsics of core::arch::loongarch64 are not stable yet, so these give the text for asm!.
 * They take the numbers of the vector registers and can change every register but the inputs. */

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
