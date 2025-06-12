/* lsxintrin_ext.rs
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* The intrinsics of core::arch::loongarch64 are not stable yet, so these give the text for asm!.
 * They take the numbers of the vector registers and can change every register but the inputs. */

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
