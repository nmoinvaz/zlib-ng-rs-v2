/* arm_features.rs -- check for ARM features.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::ffi::c_int;
#[cfg(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"))]
use core::ffi::c_ulong;
#[cfg(any(target_vendor = "apple", target_os = "freebsd", target_os = "openbsd"))]
use core::ffi::c_void;
#[cfg(target_vendor = "apple")]
use core::ffi::c_char;
#[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "arm"))]
use core::ffi::CStr;
#[cfg(any(target_vendor = "apple", all(target_os = "openbsd", target_arch = "aarch64")))]
use core::ptr::null_mut;

#[cfg(any(target_os = "linux", target_os = "android"))]
unsafe extern "C" {
    fn getauxval(r#type: c_ulong) -> c_ulong;
}
#[cfg(any(target_os = "freebsd", target_os = "openbsd"))]
unsafe extern "C" {
    fn elf_aux_info(aux: c_int, buf: *mut c_void, buflen: c_int) -> c_int;
}
#[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "arm"))]
const AT_PLATFORM: c_ulong = 15;
#[cfg(any(target_os = "linux", target_os = "android"))]
const AT_HWCAP: c_ulong = 16;
#[cfg(any(target_os = "linux", target_os = "android"))]
const AT_HWCAP2: c_ulong = 26;
#[cfg(any(target_os = "freebsd", target_os = "openbsd"))]
const AT_HWCAP: c_int = 25;
#[cfg(any(target_os = "freebsd", target_os = "openbsd"))]
const AT_HWCAP2: c_int = 26;
#[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "aarch64"))]
const HWCAP_PMULL: c_ulong = 1 << 4;
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const HWCAP_CRC32: c_ulong = 1 << 7;
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const HWCAP_CPUID: c_ulong = 1 << 11;
#[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "aarch64"))]
const HWCAP_SHA3: c_ulong = 1 << 17;
#[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "arm"))]
const HWCAP_ARM_NEON: c_ulong = 1 << 12;
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "arm"))]
const HWCAP2_CRC32: c_ulong = 1 << 4;
#[cfg(all(any(target_os = "freebsd", target_os = "openbsd"), target_arch = "arm"))]
const HWCAP_NEON: c_ulong = 1 << 12;

#[cfg(all(target_os = "freebsd", target_arch = "aarch64"))]
const ID_AA64ISAR0_CRC32_BASE: u64 = 1 << 16;
#[cfg(all(target_os = "freebsd", target_arch = "aarch64"))]
fn ID_AA64ISAR0_CRC32_VAL(x: u64) -> u64 {
    x & (0xf << 16)
}
#[cfg(all(target_os = "freebsd", target_arch = "aarch64"))]
const ID_AA64ISAR0_AES_BASE: u64 = 1 << 4;
#[cfg(all(target_os = "freebsd", target_arch = "aarch64"))]
fn ID_AA64ISAR0_AES_VAL(x: u64) -> u64 {
    x & (0xf << 4)
}
#[cfg(all(target_os = "freebsd", target_arch = "aarch64"))]
const ID_AA64ISAR0_SHA3_BASE: u64 = 1 << 32;
#[cfg(all(target_os = "freebsd", target_arch = "aarch64"))]
fn ID_AA64ISAR0_SHA3_VAL(x: u64) -> u64 {
    x & (0xf << 32)
}

#[cfg(all(target_os = "openbsd", target_arch = "aarch64"))]
const CTL_MACHDEP: c_int = 7;
#[cfg(all(target_os = "openbsd", target_arch = "aarch64"))]
const CPU_ID_AA64ISAR0: c_int = 2;
#[cfg(all(target_os = "openbsd", target_arch = "aarch64"))]
const ID_AA64ISAR0_CRC32_BASE: u64 = 1 << 16;
#[cfg(all(target_os = "openbsd", target_arch = "aarch64"))]
fn ID_AA64ISAR0_CRC32(x: u64) -> u64 {
    x & (0xf << 16)
}
#[cfg(all(target_os = "openbsd", target_arch = "aarch64"))]
const ID_AA64ISAR0_AES_BASE: u64 = 1 << 4;
#[cfg(all(target_os = "openbsd", target_arch = "aarch64"))]
fn ID_AA64ISAR0_AES(x: u64) -> u64 {
    x & (0xf << 4)
}
#[cfg(all(target_os = "openbsd", target_arch = "aarch64"))]
const ID_AA64ISAR0_SHA3_IMPL: u64 = 1 << 32;
#[cfg(all(target_os = "openbsd", target_arch = "aarch64"))]
fn ID_AA64ISAR0_SHA3(x: u64) -> u64 {
    x & (0xf << 32)
}
#[cfg(all(target_os = "openbsd", target_arch = "aarch64"))]
unsafe extern "C" {
    fn sysctl(name: *const c_int, namelen: u32, oldp: *mut c_void, oldlenp: *mut usize, newp: *mut c_void, newlen: usize) -> c_int;
}

#[cfg(target_vendor = "apple")]
unsafe extern "C" {
    fn sysctlbyname(name: *const c_char, oldp: *mut c_void, oldlenp: *mut usize, newp: *mut c_void, newlen: usize) -> c_int;
}

#[cfg(windows)]
unsafe extern "system" {
    fn IsProcessorFeaturePresent(ProcessorFeature: u32) -> c_int;
}
#[cfg(windows)]
const PF_ARM_V8_CRYPTO_INSTRUCTIONS_AVAILABLE: u32 = 30;
#[cfg(windows)]
const PF_ARM_V8_CRC32_INSTRUCTIONS_AVAILABLE: u32 = 31;

unsafe fn arm_has_crc32() -> c_int {
    #[cfg(all(any(target_os = "freebsd", target_os = "openbsd"), feature = "arm_auxv_has_crc32", target_arch = "aarch64"))]
    {
        let mut hwcap: c_ulong = 0;
        elf_aux_info(AT_HWCAP, &raw mut hwcap as *mut c_void, size_of_val(&hwcap) as c_int);
        return (hwcap & HWCAP_CRC32 != 0) as c_int;
    }
    #[cfg(all(any(target_os = "freebsd", target_os = "openbsd"), feature = "arm_auxv_has_crc32", target_arch = "arm"))]
    {
        let mut hwcap2: c_ulong = 0;
        elf_aux_info(AT_HWCAP2, &raw mut hwcap2 as *mut c_void, size_of_val(&hwcap2) as c_int);
        return (hwcap2 & HWCAP2_CRC32 != 0) as c_int;
    }
    #[cfg(all(any(target_os = "linux", target_os = "android"), feature = "arm_auxv_has_crc32", target_arch = "aarch64"))]
    return (getauxval(AT_HWCAP) & HWCAP_CRC32 != 0) as c_int;
    #[cfg(all(any(target_os = "linux", target_os = "android"), feature = "arm_auxv_has_crc32", target_arch = "arm"))]
    return (getauxval(AT_HWCAP2) & HWCAP2_CRC32 != 0) as c_int;
    #[cfg(all(target_os = "freebsd", target_arch = "aarch64", not(feature = "arm_auxv_has_crc32")))]
    {
        let id_aa64isar0_el1: u64;
        core::arch::asm!("mrs {}, id_aa64isar0_el1", out(reg) id_aa64isar0_el1);
        return (std::env::var_os("QEMU_EMULATING").is_none() &&
            ID_AA64ISAR0_CRC32_VAL(id_aa64isar0_el1) >= ID_AA64ISAR0_CRC32_BASE) as c_int;
    }
    #[cfg(all(target_os = "openbsd", target_arch = "aarch64", not(feature = "arm_auxv_has_crc32")))]
    {
        let mut hascrc32: c_int = 0;
        let isar0_mib: [c_int; 2] = [CTL_MACHDEP, CPU_ID_AA64ISAR0];
        let mut isar0: u64 = 0;
        let mut len: usize = size_of_val(&isar0);
        if sysctl(isar0_mib.as_ptr(), 2, &raw mut isar0 as *mut c_void, &mut len, null_mut(), 0) != -1 {
            if ID_AA64ISAR0_CRC32(isar0) >= ID_AA64ISAR0_CRC32_BASE {
                hascrc32 = 1;
            }
        }
        return hascrc32;
    }
    #[cfg(target_vendor = "apple")]
    {
        let mut hascrc32: c_int = 0;
        let mut size: usize = size_of_val(&hascrc32);
        return (sysctlbyname(c"hw.optional.armv8_crc32".as_ptr(), &raw mut hascrc32 as *mut c_void, &mut size, null_mut(), 0) == 0 &&
            hascrc32 == 1) as c_int;
    }
    #[cfg(windows)]
    return IsProcessorFeaturePresent(PF_ARM_V8_CRC32_INSTRUCTIONS_AVAILABLE);
    #[cfg(not(any(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), feature = "arm_auxv_has_crc32"), all(target_os = "freebsd", target_arch = "aarch64"), all(target_os = "openbsd", target_arch = "aarch64"), target_vendor = "apple", windows)))]
    return cfg!(feature = "arm_nocheck_crc32") as c_int;
}

unsafe fn arm_has_pmull() -> c_int {
    #[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "aarch64"))]
    return (getauxval(AT_HWCAP) & HWCAP_PMULL != 0) as c_int;
    #[cfg(all(any(target_os = "linux", target_os = "android"), not(target_arch = "aarch64")))]
    return 0;
    #[cfg(all(target_os = "freebsd", target_arch = "aarch64"))]
    {
        /* Check for AES feature as PMULL is part of crypto extension */
        let id_aa64isar0_el1: u64;
        core::arch::asm!("mrs {}, id_aa64isar0_el1", out(reg) id_aa64isar0_el1);
        return (std::env::var_os("QEMU_EMULATING").is_none() &&
            ID_AA64ISAR0_AES_VAL(id_aa64isar0_el1) >= ID_AA64ISAR0_AES_BASE) as c_int;
    }
    #[cfg(all(target_os = "openbsd", target_arch = "aarch64"))]
    {
        let mut haspmull: c_int = 0;
        let isar0_mib: [c_int; 2] = [CTL_MACHDEP, CPU_ID_AA64ISAR0];
        let mut isar0: u64 = 0;
        let mut len: usize = size_of_val(&isar0);
        if sysctl(isar0_mib.as_ptr(), 2, &raw mut isar0 as *mut c_void, &mut len, null_mut(), 0) != -1 {
            if ID_AA64ISAR0_AES(isar0) >= ID_AA64ISAR0_AES_BASE {
                haspmull = 1;
            }
        }
        return haspmull;
    }
    #[cfg(all(target_vendor = "apple", target_arch = "aarch64"))]
    {
        let mut haspmull: c_int = 0;
        let mut size: usize = size_of_val(&haspmull);
        return (sysctlbyname(c"hw.optional.arm.FEAT_PMULL".as_ptr(), &raw mut haspmull as *mut c_void, &mut size, null_mut(), 0) == 0 &&
            haspmull == 1) as c_int;
    }
    #[cfg(all(target_vendor = "apple", not(target_arch = "aarch64")))]
    return 0;
    /* Windows checks for crypto/AES support */
    #[cfg(windows)]
    return IsProcessorFeaturePresent(PF_ARM_V8_CRYPTO_INSTRUCTIONS_AVAILABLE);
    /* Compile-time check */
    #[cfg(not(any(target_os = "linux", target_os = "android", all(any(target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"), target_vendor = "apple", windows)))]
    return cfg!(target_feature = "aes") as c_int;
}

unsafe fn arm_has_eor3() -> c_int {
    #[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "aarch64"))]
    return (getauxval(AT_HWCAP) & HWCAP_SHA3 != 0) as c_int;
    #[cfg(all(any(target_os = "linux", target_os = "android"), not(target_arch = "aarch64")))]
    return 0;
    #[cfg(all(target_os = "freebsd", target_arch = "aarch64"))]
    {
        /* FreeBSD: check for SHA3 in id_aa64isar0_el1 */
        let id_aa64isar0_el1: u64;
        core::arch::asm!("mrs {}, id_aa64isar0_el1", out(reg) id_aa64isar0_el1);
        return (std::env::var_os("QEMU_EMULATING").is_none() &&
            ID_AA64ISAR0_SHA3_VAL(id_aa64isar0_el1) >= ID_AA64ISAR0_SHA3_BASE) as c_int;
    }
    #[cfg(all(target_os = "openbsd", target_arch = "aarch64"))]
    {
        let mut haseor3: c_int = 0;
        let isar0_mib: [c_int; 2] = [CTL_MACHDEP, CPU_ID_AA64ISAR0];
        let mut isar0: u64 = 0;
        let mut len: usize = size_of_val(&isar0);
        if sysctl(isar0_mib.as_ptr(), 2, &raw mut isar0 as *mut c_void, &mut len, null_mut(), 0) != -1 {
            if ID_AA64ISAR0_SHA3(isar0) >= ID_AA64ISAR0_SHA3_IMPL {
                haseor3 = 1;
            }
        }
        return haseor3;
    }
    /* All Apple Silicon (M1+) has SHA3/EOR3 support */
    #[cfg(all(target_vendor = "apple", target_arch = "aarch64"))]
    {
        let mut hassha3: c_int = 0;
        let mut size: usize = size_of_val(&hassha3);
        if sysctlbyname(c"hw.optional.arm.FEAT_SHA3".as_ptr(), &raw mut hassha3 as *mut c_void, &mut size, null_mut(), 0) == 0 && hassha3 == 1 {
            return 1;
        }
        /* Fallback to legacy name for older macOS versions */
        size = size_of_val(&hassha3);
        return (sysctlbyname(c"hw.optional.armv8_2_sha3".as_ptr(), &raw mut hassha3 as *mut c_void, &mut size, null_mut(), 0) == 0 &&
            hassha3 == 1) as c_int;
    }
    #[cfg(all(target_vendor = "apple", not(target_arch = "aarch64")))]
    return 0;
    /* Windows: No direct API for SHA3, return 0 for now */
    #[cfg(windows)]
    return 0;
    /* Compile-time check */
    #[cfg(not(any(target_os = "linux", target_os = "android", all(any(target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"), target_vendor = "apple", windows)))]
    return cfg!(target_feature = "sha3") as c_int;
}

/* AArch64 has neon. */
#[cfg(not(any(target_arch = "aarch64", target_arch = "arm64ec")))]
#[inline]
unsafe fn arm_has_neon() -> c_int {
    #[cfg(all(any(target_os = "freebsd", target_os = "openbsd"), feature = "arm_auxv_has_neon"))]
    {
        let mut hwcap: c_ulong = 0;
        elf_aux_info(AT_HWCAP, &raw mut hwcap as *mut c_void, size_of_val(&hwcap) as c_int);
        return (hwcap & HWCAP_NEON != 0) as c_int;
    }
    #[cfg(all(any(target_os = "linux", target_os = "android"), feature = "arm_auxv_has_neon"))]
    return (getauxval(AT_HWCAP) & HWCAP_ARM_NEON != 0) as c_int;
    #[cfg(target_vendor = "apple")]
    {
        let mut hasneon: c_int = 0;
        let mut size: usize = size_of_val(&hasneon);
        return (sysctlbyname(c"hw.optional.neon".as_ptr(), &raw mut hasneon as *mut c_void, &mut size, null_mut(), 0) == 0 &&
            hasneon == 1) as c_int;
    }
    #[cfg(all(target_os = "windows", target_vendor = "uwp", target_arch = "arm"))]
    return 1; /* Always supported */
    #[cfg(not(any(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), feature = "arm_auxv_has_neon"), target_vendor = "apple", all(target_os = "windows", target_vendor = "uwp", target_arch = "arm"))))]
    return cfg!(feature = "arm_nocheck_neon") as c_int;
}

/* AArch64 does not have ARMv6 SIMD. */
#[cfg(not(any(target_arch = "aarch64", target_arch = "arm64ec")))]
#[inline]
unsafe fn arm_has_simd() -> c_int {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        let platform: &[u8] = CStr::from_ptr(getauxval(AT_PLATFORM) as *const _).to_bytes();
        return (platform.starts_with(b"v6l") ||
            platform.starts_with(b"v7l") ||
            platform.starts_with(b"v8l")) as c_int;
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    return cfg!(feature = "arm_nocheck_simd") as c_int;
}

/* MIDR_EL1 bit field definitions */
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
fn MIDR_IMPLEMENTOR(midr: u64) -> u32 {
    ((midr & (0xff << 24)) >> 24) as u32
}
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
fn MIDR_PARTNUM(midr: u64) -> u32 {
    ((midr & (0xfff << 4)) >> 4) as u32
}

/* ARM CPU Implementer IDs */
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const ARM_IMPLEMENTER_ARM: u32 = 0x41;
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const ARM_IMPLEMENTER_QUALCOMM: u32 = 0x51;
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const ARM_IMPLEMENTER_APPLE: u32 = 0x61;

/* ARM CPU Part Numbers */

/* Cortex-X series - Multiple PMULL lanes */
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const ARM_PART_CORTEX_X1: u32 = 0xd44;
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const ARM_PART_CORTEX_X1C: u32 = 0xd4c;
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const ARM_PART_CORTEX_X2: u32 = 0xd48;
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const ARM_PART_CORTEX_X3: u32 = 0xd4e;
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const ARM_PART_CORTEX_X4: u32 = 0xd82;
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const ARM_PART_CORTEX_X925: u32 = 0xd85;

/* Neoverse V/N2 series - Multiple PMULL lanes */
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const ARM_PART_NEOVERSE_N2: u32 = 0xd49;
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const ARM_PART_NEOVERSE_V1: u32 = 0xd40;
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const ARM_PART_NEOVERSE_V2: u32 = 0xd4f;
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const ARM_PART_NEOVERSE_V3: u32 = 0xd8e;

/* Snapdragon X Elite/Plus - Custom core */
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
const QUALCOMM_PART_ORYON: u32 = 0x001;

/* Determine if CPU has fast PMULL (multiple execution units) */
#[inline]
unsafe fn arm_cpu_has_fast_pmull() -> c_int {
    /* On macOS, all Apple Silicon has fast PMULL */
    #[cfg(target_vendor = "apple")]
    return 1;
    #[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd", target_os = "openbsd"), target_arch = "aarch64"))]
    {
        /* We have to support the CPUID feature in HWCAP */
        #[cfg(any(target_os = "linux", target_os = "android"))]
        if getauxval(AT_HWCAP) & HWCAP_CPUID == 0 {
            return 0;
        }
        #[cfg(any(target_os = "freebsd", target_os = "openbsd"))]
        {
            let mut hwcap: c_ulong = 0;
            elf_aux_info(AT_HWCAP, &raw mut hwcap as *mut c_void, size_of_val(&hwcap) as c_int);
            if hwcap & HWCAP_CPUID == 0 {
                return 0;
            }
        }
        let midr: u64;
        core::arch::asm!("mrs {}, midr_el1", out(reg) midr);

        let implementer: u32 = MIDR_IMPLEMENTOR(midr);
        let part: u32 = MIDR_PARTNUM(midr);

        if implementer == ARM_IMPLEMENTER_APPLE {
            /* All Apple Silicon (M1+) have fast PMULL */
            return 1;
        } else if implementer == ARM_IMPLEMENTER_ARM {
            /* ARM Cortex-X and Neoverse V/N2 series have multi-lane PMULL */
            match part {
                ARM_PART_CORTEX_X1 |
                ARM_PART_CORTEX_X1C |
                ARM_PART_CORTEX_X2 |
                ARM_PART_CORTEX_X3 |
                ARM_PART_CORTEX_X4 |
                ARM_PART_CORTEX_X925 |
                ARM_PART_NEOVERSE_N2 |
                ARM_PART_NEOVERSE_V1 |
                ARM_PART_NEOVERSE_V2 |
                ARM_PART_NEOVERSE_V3 => return 1,
                _ => {}
            }
        } else if implementer == ARM_IMPLEMENTER_QUALCOMM {
            /* Qualcomm Oryon (Snapdragon X Elite/Plus) has fast PMULL */
            if part == QUALCOMM_PART_ORYON {
                return 1;
            }
        }
    }
    #[cfg(not(target_vendor = "apple"))]
    0
}

pub struct arm_cpu_features {
    pub has_simd: c_int,
    pub has_neon: c_int,
    pub has_crc32: c_int,
    pub has_pmull: c_int,
    pub has_eor3: c_int,
    pub has_fast_pmull: c_int,
}

pub unsafe fn arm_check_features(features: *mut arm_cpu_features) {
    #[cfg(any(target_arch = "aarch64", target_arch = "arm64ec"))]
    {
        (*features).has_simd = 0; /* never available */
        (*features).has_neon = 1; /* always available */
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "arm64ec")))]
    {
        (*features).has_simd = arm_has_simd();
        (*features).has_neon = arm_has_neon();
    }
    (*features).has_crc32 = arm_has_crc32();
    (*features).has_pmull = arm_has_pmull();
    (*features).has_eor3 = arm_has_eor3();
    (*features).has_fast_pmull = ((*features).has_pmull != 0 && arm_cpu_has_fast_pmull() != 0) as c_int;
}
