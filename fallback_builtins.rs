#[cfg(all(feature = "x86_cpuid", any(target_arch = "x86", target_arch = "x86_64")))]
use crate::x86::{x86_check_features, x86_cpu_has_tzcnt};
use core::ffi::c_ulong;

/* core::arch has this only for code compiled with BMI1 */
#[cfg(all(feature = "x86_cpuid", any(target_arch = "x86", target_arch = "x86_64")))]
#[inline(always)]
unsafe fn _tzcnt_u32(value: u32) -> u32 {
    let count: u32;
    core::arch::asm!("tzcnt {0:e}, {1:e}", out(reg) count, in(reg) value, options(pure, nomem, nostack));
    count
}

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
