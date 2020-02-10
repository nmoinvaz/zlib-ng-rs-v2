#[cfg(all(feature = "x86_cpuid", any(target_arch = "x86", target_arch = "x86_64")))]
use crate::x86::{x86_check_features, x86_cpu_has_tzcnt};
use core::ffi::c_ulong;

#[inline(always)]
pub unsafe fn ctzl(value: c_ulong) -> c_ulong {
    #[cfg(all(feature = "x86_cpuid", any(target_arch = "x86", target_arch = "x86_64")))]
    {
        #[cfg(target_arch = "x86")]
        use core::arch::x86::_tzcnt_u32;
        #[cfg(target_arch = "x86_64")]
        use core::arch::x86_64::_tzcnt_u32;
        x86_check_features();
        if x86_cpu_has_tzcnt != 0 {
            return _tzcnt_u32(value);
        }
    }
    value.trailing_zeros() as c_ulong
}
