#[cfg(all(target_env = "msvc", feature = "x86_cpuid", any(target_arch = "x86", target_arch = "x86_64")))]
use crate::x86::{x86_check_features, x86_cpu_has_tzcnt};
#[cfg(target_env = "msvc")]
use core::ffi::c_ulong;
#[cfg(all(target_env = "msvc", target_arch = "x86_64"))]
use core::ffi::c_ulonglong;

/* core::arch has this only for code compiled with BMI1 */
#[cfg(all(target_env = "msvc", feature = "x86_cpuid", any(target_arch = "x86", target_arch = "x86_64")))]
#[inline(always)]
unsafe fn _tzcnt_u32(value: u32) -> u32 {
    let count: u32;
    core::arch::asm!("tzcnt {0:e}, {1:e}", out(reg) count, in(reg) value, options(pure, nomem, nostack));
    count
}

#[cfg(all(target_env = "msvc", feature = "x86_cpuid", target_arch = "x86_64"))]
#[inline(always)]
unsafe fn _tzcnt_u64(value: u64) -> u64 {
    let count: u64;
    core::arch::asm!("tzcnt {0}, {1}", out(reg) count, in(reg) value, options(pure, nomem, nostack));
    count
}

/* This is not a general purpose replacement for __builtin_ctz. The function expects that value is != 0
 */
#[cfg(target_env = "msvc")]
#[inline(always)]
pub unsafe fn ctz(value: u32) -> c_ulong {
    #[cfg(all(feature = "x86_cpuid", any(target_arch = "x86", target_arch = "x86_64")))]
    {
        if x86_cpu_has_tzcnt != 0 {
            return _tzcnt_u32(value);
        }
    }
    value.trailing_zeros() as c_ulong
}
#[cfg(not(target_env = "msvc"))]
#[inline(always)]
pub unsafe fn ctz(value: u32) -> u32 {
    value.trailing_zeros()
}

/* This is not a general purpose replacement for __builtin_ctzl. The function expects that value is != 0
 */
#[cfg(target_env = "msvc")]
#[inline(always)]
pub unsafe fn ctzl(value: c_ulong) -> c_ulong {
    #[cfg(all(feature = "x86_cpuid", any(target_arch = "x86", target_arch = "x86_64")))]
    {
        x86_check_features();
        if x86_cpu_has_tzcnt != 0 {
            return _tzcnt_u32(value);
        }
    }
    value.trailing_zeros() as c_ulong
}

/* This is not a general purpose replacement for __builtin_ctzll. The function expects that value is != 0
 */
#[cfg(all(target_env = "msvc", target_arch = "x86_64"))]
#[inline(always)]
pub unsafe fn ctzll(value: u64) -> c_ulonglong {
    #[cfg(feature = "x86_cpuid")]
    if x86_cpu_has_tzcnt != 0 {
        return _tzcnt_u64(value);
    }
    value.trailing_zeros() as c_ulonglong
}
#[cfg(not(target_env = "msvc"))]
#[inline(always)]
pub unsafe fn ctzll(value: u64) -> u32 {
    value.trailing_zeros()
}
