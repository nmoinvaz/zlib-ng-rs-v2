/* riscv_features.rs -- check for riscv features.
 *
 * Copyright (C) 2023 SiFive, Inc. All rights reserved.
 * Contributed by Alex Chiang <alex.chiang@sifive.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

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
    fn getauxval(r#type: c_ulong) -> c_ulong;
    fn uname(buf: *mut utsname) -> c_int;
    fn sscanf(s: *const c_char, format: *const c_char, ...) -> c_int;
}
const AT_HWCAP: c_ulong = 16;

const ISA_V_HWCAP: c_ulong = 1 << (b'v' - b'a');

pub struct riscv_cpu_features {
    pub has_rvv: c_int,
}

#[cfg(feature = "riscv_rvv")]
pub use crate::adler32_rvv::adler32_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::adler32_rvv::adler32_fold_copy_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::chunkset_rvv::{chunkmemset_safe_rvv, chunksize_rvv, inflate_fast_rvv};
#[cfg(feature = "riscv_rvv")]
pub use crate::compare256_rvv::compare256_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::compare256_rvv::longest_match_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::compare256_rvv::longest_match_slow_rvv;
#[cfg(feature = "riscv_rvv")]
pub use crate::slide_hash_rvv::slide_hash_rvv;

pub unsafe fn is_kernel_version_greater_or_equal_to_6_5() -> c_int {
    let mut buffer: utsname = zeroed();
    uname(&mut buffer);

    let (mut major, mut minor): (c_int, c_int) = (0, 0);
    if sscanf(buffer.release.as_ptr(), c"%d.%d".as_ptr(), &raw mut major, &raw mut minor) != 2 {
        // Something bad with uname()
        return 0;
    }

    if major > 6 || major == 6 && minor >= 5 {
        return 1;
    }
    0
}

pub unsafe fn riscv_check_features_compile_time(features: *mut riscv_cpu_features) {
    (*features).has_rvv = cfg!(all(feature = "riscv_rvv", any(target_os = "linux", target_os = "android"))) as c_int;
}

pub unsafe fn riscv_check_features_runtime(features: *mut riscv_cpu_features) {
    let hw_cap: c_ulong = getauxval(AT_HWCAP);
    (*features).has_rvv = (hw_cap & ISA_V_HWCAP) as c_int;
}

pub unsafe fn riscv_check_features(features: *mut riscv_cpu_features) {
    if is_kernel_version_greater_or_equal_to_6_5() != 0 {
        riscv_check_features_runtime(features);
    } else {
        riscv_check_features_compile_time(features);
    }
}
