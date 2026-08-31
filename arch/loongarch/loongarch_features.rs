/* loongarch_features.rs -- check for LoongArch features.
 *
 * Copyright (C) 2025 Vladislav Shchapov <vladislav@shchapov.ru>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::ffi::{c_int, c_ulong};

const AT_HWCAP: c_ulong = 16;
const HWCAP_LOONGARCH_LSX: c_ulong = 1 << 4;
const HWCAP_LOONGARCH_LASX: c_ulong = 1 << 5;
const HWCAP_LOONGARCH_CRC32: c_ulong = 1 << 6;

unsafe extern "C" {
    fn getauxval(r#type: c_ulong) -> c_ulong;
}

pub struct loongarch_cpu_features {
    pub has_crc: c_int,
    pub has_lsx: c_int,
    pub has_lasx: c_int,
}

/*
 * Application must obtain CPU features through the getauxval system call provided by the kernel.
 *
 * https://github.com/loongson/la-softdev-convention/blob/master/la-softdev-convention.adoc#91-kernel-development
 */

pub unsafe fn loongarch_check_features(features: *mut loongarch_cpu_features) {
    let hwcap: c_ulong = getauxval(AT_HWCAP);

    (*features).has_crc = (hwcap & HWCAP_LOONGARCH_CRC32 != 0) as c_int;
    (*features).has_lsx = (hwcap & HWCAP_LOONGARCH_LSX != 0) as c_int;
    (*features).has_lasx = (hwcap & HWCAP_LOONGARCH_LASX != 0) as c_int;
}
