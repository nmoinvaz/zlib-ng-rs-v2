/* riscv_features.rs -- check for riscv features.
 *
 * Copyright (C) 2023 SiFive, Inc. All rights reserved.
 * Contributed by Alex Chiang <alex.chiang@sifive.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::arch::asm;
use core::ffi::{c_char, c_int, c_ulong};
use core::mem::zeroed;

#[repr(C)]
struct utsname {
    sysname: [c_char; 65],
    nodename: [c_char; 65],
    release: [c_char; 65],
    version: [c_char; 65],
    machine: [c_char; 65],
    domainname: [c_char; 65],
}

unsafe extern "C" {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    fn getauxval(r#type: c_ulong) -> c_ulong;
    fn uname(buf: *mut utsname) -> c_int;
    fn sscanf(s: *const c_char, format: *const c_char, ...) -> c_int;
}
#[cfg(any(target_os = "linux", target_os = "android"))]
const AT_HWCAP: c_ulong = 16;

const ISA_V_HWCAP: c_ulong = 1 << (b'v' - b'a');
const ISA_ZBC_HWCAP: c_ulong = 1 << 29;

pub struct riscv_cpu_features {
    pub has_rvv: c_int,
    pub has_zbc: c_int,
}

pub unsafe fn is_kernel_version_greater_or_equal_to_6_5() -> c_int {
    let mut buffer: utsname = zeroed();
    if uname(&mut buffer) == -1 {
        // uname failed
        return 0;
    }

    let (mut major, mut minor): (c_int, c_int) = (0, 0);
    if sscanf(buffer.release.as_ptr(), c"%d.%d".as_ptr(), &raw mut major, &raw mut minor) != 2 {
        // Something bad with uname()
        return 0;
    }

    if major > 6 || (major == 6 && minor >= 5) {
        return 1;
    }
    0
}

pub unsafe fn riscv_check_features_compile_time(features: *mut riscv_cpu_features) {
    (*features).has_rvv = cfg!(all(feature = "riscv_rvv", any(target_os = "linux", target_os = "android"))) as c_int;

    (*features).has_zbc = cfg!(all(target_feature = "zbc", any(target_os = "linux", target_os = "android"))) as c_int;
}

pub unsafe fn riscv_check_features_runtime(features: *mut riscv_cpu_features) {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    let hw_cap: c_ulong = getauxval(AT_HWCAP);
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    let hw_cap: c_ulong = 0;
    (*features).has_rvv = (hw_cap & ISA_V_HWCAP) as c_int;
    (*features).has_zbc = (hw_cap & ISA_ZBC_HWCAP) as c_int;
}

pub unsafe fn riscv_check_features(features: *mut riscv_cpu_features) {
    if is_kernel_version_greater_or_equal_to_6_5() != 0 {
        riscv_check_features_runtime(features);
    } else {
        riscv_check_features_compile_time(features);
    }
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
