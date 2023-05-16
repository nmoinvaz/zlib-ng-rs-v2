/* riscv_features.rs -- check for riscv features.
 *
 * Copyright (C) 2023 SiFive, Inc. All rights reserved.
 * Contributed by Alex Chiang <alex.chiang@sifive.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::ffi::c_int;

pub struct riscv_cpu_features {
    pub has_rvv: c_int,
}

/* TODO: detect risc-v cpu info at runtime when the kernel updates hwcap or hwprobe for risc-v */
pub unsafe fn riscv_check_features(features: *mut riscv_cpu_features) {
    (*features).has_rvv = cfg!(all(feature = "riscv_rvv", any(target_os = "linux", target_os = "android"))) as c_int;
}
