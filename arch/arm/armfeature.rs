use core::ffi::c_int;
#[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "arm"))]
use core::ffi::c_ulong;

#[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "arm"))]
unsafe extern "C" {
    fn getauxval(r#type: c_ulong) -> c_ulong;
}
#[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "arm"))]
const AT_HWCAP: c_ulong = 16;
#[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "arm"))]
const AT_HWCAP2: c_ulong = 26;
#[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "arm"))]
const HWCAP_NEON: c_ulong = 1 << 12;
#[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "arm"))]
const HWCAP2_CRC32: c_ulong = 1 << 4;

unsafe fn arm_has_crc32() -> c_int {
    #[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "arm"))]
    return (getauxval(AT_HWCAP2) & HWCAP2_CRC32 != 0) as c_int;
    #[cfg(all(not(all(any(target_os = "linux", target_os = "android"), target_arch = "arm")), feature = "arm_nocheck_acle"))]
    return 1;
    #[cfg(all(not(all(any(target_os = "linux", target_os = "android"), target_arch = "arm")), not(feature = "arm_nocheck_acle")))]
    return 0;
}

/* AArch64 has neon. */
#[cfg(not(target_arch = "aarch64"))]
#[inline]
unsafe fn arm_has_neon() -> c_int {
    #[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "arm"))]
    return (getauxval(AT_HWCAP) & HWCAP_NEON != 0) as c_int;
    #[cfg(all(target_os = "windows", target_vendor = "uwp", target_arch = "arm"))]
    return 1; /* Always supported */
    #[cfg(not(all(any(target_os = "linux", target_os = "android", all(target_os = "windows", target_vendor = "uwp")), target_arch = "arm")))]
    return cfg!(feature = "arm_nocheck_neon") as c_int;
}

pub static mut arm_cpu_has_neon: c_int = 0;
pub static mut arm_cpu_has_crc32: c_int = 0;

pub unsafe fn arm_check_features() {
    #[cfg(target_arch = "aarch64")]
    {
        arm_cpu_has_neon = 1; /* always available */
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        arm_cpu_has_neon = arm_has_neon();
    }
    arm_cpu_has_crc32 = arm_has_crc32();
}
