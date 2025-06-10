/* loongarch_features.rs -- check for LoongArch features.
 *
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::arch::asm;
use core::ffi::{c_int, c_uint};

pub struct loongarch_cpu_features {
    pub has_crc: c_int,
    pub has_lsx: c_int,
    pub has_lasx: c_int,
}

#[inline]
unsafe fn __cpucfg(word: c_uint) -> c_uint {
    let res: c_uint;
    asm!("cpucfg {0}, {1}", out(reg) res, in(reg) word, options(pure, nomem, nostack));
    res
}

/*
 * https://loongson.github.io/LoongArch-Documentation/LoongArch-Vol1-EN.html
 *
 * Word number Bit number  Annotation  Implication
 * 0x1         25          CRC         1 indicates support for CRC instruction
 * 0x1         6           LSX         1 indicates support for 128-bit vector extension
 * 0x1         7           LASX        1 indicates support for 256-bit vector expansion
 */

pub unsafe fn loongarch_check_features(features: *mut loongarch_cpu_features) {
    let w1: c_uint = __cpucfg(0x1);
    (*features).has_crc = (w1 & 0x2000000) as c_int;
    (*features).has_lsx = (w1 & 0x40) as c_int;
    (*features).has_lasx = (w1 & 0x80) as c_int;
}
