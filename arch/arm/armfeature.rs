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

#[cfg(all(target_os = "freebsd", target_arch = "aarch64"))]
const ID_AA64ISAR0_CRC32_BASE: u64 = 1 << 16;
#[cfg(all(target_os = "freebsd", target_arch = "aarch64"))]
fn ID_AA64ISAR0_CRC32_VAL(x: u64) -> u64 {
    x & (0xf << 16)
}

unsafe fn arm_has_crc32() -> c_int {
    #[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "arm"))]
    return (getauxval(AT_HWCAP2) & HWCAP2_CRC32 != 0) as c_int;
    #[cfg(all(target_os = "freebsd", target_arch = "aarch64"))]
    {
        let id_aa64isar0_el1: u64;
        core::arch::asm!("mrs {}, id_aa64isar0_el1", out(reg) id_aa64isar0_el1);
        return (std::env::var_os("QEMU_EMULATING").is_none() &&
            ID_AA64ISAR0_CRC32_VAL(id_aa64isar0_el1) >= ID_AA64ISAR0_CRC32_BASE) as c_int;
    }
    #[cfg(not(any(all(any(target_os = "linux", target_os = "android"), target_arch = "arm"), all(target_os = "freebsd", target_arch = "aarch64"))))]
    return cfg!(feature = "arm_nocheck_acle") as c_int;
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
