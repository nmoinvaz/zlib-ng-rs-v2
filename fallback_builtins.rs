#[cfg(all(target_env = "msvc", feature = "x86_features", any(target_arch = "x86", target_arch = "x86_64")))]
use crate::x86_features::x86_cpu_has_tzcnt;
#[cfg(all(target_arch = "aarch64", feature = "arm_neon_slidehash", not(feature = "arm_neon_hasld4")))]
use core::arch::aarch64::*;
#[cfg(target_env = "msvc")]
use core::ffi::c_ulong;
#[cfg(all(target_env = "msvc", target_arch = "x86_64"))]
use core::ffi::c_ulonglong;

/* core::arch has this only for code compiled with BMI1 */
#[cfg(all(target_env = "msvc", feature = "x86_features", any(target_arch = "x86", target_arch = "x86_64")))]
#[inline(always)]
unsafe fn _tzcnt_u32(value: u32) -> u32 {
    let count: u32;
    core::arch::asm!("tzcnt {0:e}, {1:e}", out(reg) count, in(reg) value, options(pure, nomem, nostack));
    count
}

#[cfg(all(target_env = "msvc", feature = "x86_features", target_arch = "x86_64"))]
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
    #[cfg(all(feature = "x86_features", any(target_arch = "x86", target_arch = "x86_64")))]
    {
        if cfg!(feature = "x86_nocheck_tzcnt") || x86_cpu_has_tzcnt != 0 {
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

/* This is not a general purpose replacement for __builtin_ctzll. The function expects that value is != 0
 */
#[cfg(all(target_env = "msvc", target_arch = "x86_64"))]
#[inline(always)]
pub unsafe fn ctzll(value: u64) -> c_ulonglong {
    #[cfg(feature = "x86_features")]
    if cfg!(feature = "x86_nocheck_tzcnt") || x86_cpu_has_tzcnt != 0 {
        return _tzcnt_u64(value);
    }
    value.trailing_zeros() as c_ulonglong
}
#[cfg(not(target_env = "msvc"))]
#[inline(always)]
pub unsafe fn ctzll(value: u64) -> u32 {
    value.trailing_zeros()
}

#[cfg(all(target_arch = "aarch64", feature = "arm_neon_slidehash"))]
macro_rules! vqsubq_u16_x4_x1 {
    ($out:ident, $a:ident, $b:expr) => {
        $out.0 = vqsubq_u16($a.0, $b);
        $out.1 = vqsubq_u16($a.1, $b);
        $out.2 = vqsubq_u16($a.2, $b);
        $out.3 = vqsubq_u16($a.3, $b);
    };
}
#[cfg(all(target_arch = "aarch64", feature = "arm_neon_slidehash"))]
pub(crate) use vqsubq_u16_x4_x1;

#[cfg(all(target_arch = "aarch64", feature = "arm_neon_slidehash", not(feature = "arm_neon_hasld4")))]
#[inline(always)]
pub unsafe fn vld1q_u16_x4(a: *const u16) -> uint16x8x4_t {
    uint16x8x4_t(vld1q_u16(a), vld1q_u16(a.add(8)), vld1q_u16(a.add(16)), vld1q_u16(a.add(24)))
}

#[cfg(all(target_arch = "aarch64", feature = "arm_neon_slidehash", not(feature = "arm_neon_hasld4")))]
#[inline(always)]
pub unsafe fn vld1q_u8_x4(a: *const u8) -> uint8x16x4_t {
    uint8x16x4_t(vld1q_u8(a), vld1q_u8(a.add(16)), vld1q_u8(a.add(32)), vld1q_u8(a.add(48)))
}

#[cfg(all(target_arch = "aarch64", feature = "arm_neon_slidehash", not(feature = "arm_neon_hasld4")))]
#[inline(always)]
pub unsafe fn vst1q_u16_x4(p: *mut u16, a: uint16x8x4_t) {
    vst1q_u16(p, a.0);
    vst1q_u16(p.add(8), a.1);
    vst1q_u16(p.add(16), a.2);
    vst1q_u16(p.add(24), a.3);
}
