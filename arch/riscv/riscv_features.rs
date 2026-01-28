/* riscv_features.rs -- check for riscv features.
 *
 * Copyright (C) 2023 SiFive, Inc. All rights reserved.
 * Contributed by Alex Chiang <alex.chiang@sifive.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::arch::asm;
use core::ffi::{c_int, c_ulong};
#[cfg(any(target_os = "linux", target_os = "android"))]
use core::ffi::{c_long, c_uint};
#[cfg(any(target_os = "linux", target_os = "android"))]
use core::ptr::null_mut;

#[cfg(any(target_os = "linux", target_os = "android"))]
unsafe extern "C" {
    fn getauxval(r#type: c_ulong) -> c_ulong;
    fn syscall(number: c_long, ...) -> c_long;
}
#[cfg(any(target_os = "linux", target_os = "android"))]
const AT_HWCAP: c_ulong = 16;

#[cfg(any(target_os = "linux", target_os = "android"))]
#[repr(C)]
struct riscv_hwprobe {
    key: i64,
    value: u64,
}
#[cfg(any(target_os = "linux", target_os = "android"))]
const __NR_riscv_hwprobe: c_long = 258;
#[cfg(any(target_os = "linux", target_os = "android"))]
const RISCV_HWPROBE_KEY_IMA_EXT_0: i64 = 4;
#[cfg(any(target_os = "linux", target_os = "android"))]
const RISCV_HWPROBE_IMA_V: u64 = 1 << 2;
#[cfg(any(target_os = "linux", target_os = "android"))]
const RISCV_HWPROBE_EXT_ZBC: u64 = 1 << 7;

const ISA_V_HWCAP: c_ulong = 1 << (b'v' - b'a');
const ISA_ZBC_HWCAP: c_ulong = 1 << 29;

pub struct riscv_cpu_features {
    pub has_rvv: c_int,
    pub has_zbc: c_int,
}

unsafe fn riscv_check_features_runtime_hwprobe(features: *mut riscv_cpu_features) -> c_int {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        let mut probes: [riscv_hwprobe; 1] = [
            riscv_hwprobe { key: RISCV_HWPROBE_KEY_IMA_EXT_0, value: 0 },
        ];
        let ret: c_int;

        ret = syscall(__NR_riscv_hwprobe, probes.as_mut_ptr(), probes.len(), 0 as c_int, null_mut::<c_ulong>(), 0 as c_uint) as c_int;

        if ret != 0 {
            /* Kernel does not support hwprobe */
            return 0;
        }

        for i in 0..probes.len() {
            match probes[i].key {
                RISCV_HWPROBE_KEY_IMA_EXT_0 => {
                    (*features).has_rvv = (probes[i].value & RISCV_HWPROBE_IMA_V != 0) as c_int;
                    (*features).has_zbc = (probes[i].value & RISCV_HWPROBE_EXT_ZBC != 0) as c_int;
                }
                _ => {}
            }
        }

        1
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    0
}

unsafe fn riscv_check_features_runtime_hwcap(features: *mut riscv_cpu_features) -> c_int {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        let hw_cap: c_ulong = getauxval(AT_HWCAP);

        (*features).has_rvv = (hw_cap & ISA_V_HWCAP) as c_int;
        (*features).has_zbc = (hw_cap & ISA_ZBC_HWCAP) as c_int;

        1
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    0
}

unsafe fn riscv_check_features_runtime(features: *mut riscv_cpu_features) {
    if riscv_check_features_runtime_hwprobe(features) != 0 {
        return;
    }

    riscv_check_features_runtime_hwcap(features);
}

pub unsafe fn riscv_check_features(features: *mut riscv_cpu_features) {
    riscv_check_features_runtime(features);
    if (*features).has_rvv != 0 {
        let e8m1_vec_len: usize;
        let vtype_reg_val: isize;
        // Check that a vuint8m1_t vector is at least 16 bytes and that tail
        // agnostic and mask agnostic mode are supported
        //
        asm!(
            ".option push",
            ".option arch, +v",
            "vsetvli {0}, zero, e8, m1, ta, ma",
            "csrr {1}, vtype",
            ".option pop",
            out(reg) e8m1_vec_len,
            out(reg) vtype_reg_val,
            options(nostack),
        );

        // The RVV target is supported if the VILL bit of VTYPE (the MSB bit of
        // VTYPE) is not set and the length of a vuint8m1_t vector is at least 16
        // bytes
        (*features).has_rvv = (vtype_reg_val >= 0 && e8m1_vec_len >= 16) as c_int;
    }
}
