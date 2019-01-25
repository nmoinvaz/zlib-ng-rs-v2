use core::ffi::c_int;
#[cfg(any(target_os = "linux", target_os = "android"))]
use core::ffi::c_ulong;

#[cfg(any(target_os = "linux", target_os = "android"))]
unsafe extern "C" {
    fn getauxval(r#type: c_ulong) -> c_ulong;
}
#[cfg(any(target_os = "linux", target_os = "android"))]
const AT_HWCAP: c_ulong = 16;
#[cfg(any(target_os = "linux", target_os = "android"))]
const HWCAP_CRC32: c_ulong = 1 << 7;

unsafe fn arm_has_crc32() -> c_int {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    return (getauxval(AT_HWCAP) & HWCAP_CRC32 != 0) as c_int;
    #[cfg(all(not(any(target_os = "linux", target_os = "android")), feature = "arm_nocheck_acle"))]
    return 1;
    #[cfg(all(not(any(target_os = "linux", target_os = "android")), not(feature = "arm_nocheck_acle")))]
    return 0;
}

pub static mut arm_cpu_has_neon: c_int = 0;
pub static mut arm_cpu_has_crc32: c_int = 0;

pub unsafe fn arm_check_features() {
    arm_cpu_has_neon = 1; /* always available */
    arm_cpu_has_crc32 = arm_has_crc32();
}
