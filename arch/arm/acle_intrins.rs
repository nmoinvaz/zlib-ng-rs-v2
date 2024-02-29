#[cfg(all(feature = "arm_crc32", any(target_arch = "aarch64", target_arch = "arm64ec")))]
pub use core::arch::aarch64::{__crc32b, __crc32d, __crc32h, __crc32w};
#[cfg(target_arch = "arm")]
use core::arch::asm;

/* The intrinsics of core::arch::arm are not stable yet. */
#[cfg(all(feature = "arm_crc32", target_arch = "arm"))]
macro_rules! crc32 {
    ($name:ident, $insn:literal, $t:ty) => {
        #[inline(always)]
        pub unsafe fn $name(mut crc: u32, data: $t) -> u32 {
            asm!(concat!($insn, " {0}, {0}, {1}"), inout(reg) crc, in(reg) data as u32, options(pure, nomem, nostack));
            crc
        }
    };
}
#[cfg(all(feature = "arm_crc32", target_arch = "arm"))]
crc32!(__crc32b, "crc32b", u8);
#[cfg(all(feature = "arm_crc32", target_arch = "arm"))]
crc32!(__crc32h, "crc32h", u16);
#[cfg(all(feature = "arm_crc32", target_arch = "arm"))]
crc32!(__crc32w, "crc32w", u32);
#[cfg(all(feature = "arm_crc32", target_arch = "arm"))]
#[inline(always)]
pub unsafe fn __crc32d(crc: u32, data: u64) -> u32 {
    __crc32w(__crc32w(crc, data as u32), (data >> 32) as u32)
}

#[cfg(feature = "arm_simd")]
pub type uint16x2_t = u32;

#[cfg(feature = "arm_simd")]
#[inline(always)]
pub unsafe fn __uqsub16(__a: uint16x2_t, __b: uint16x2_t) -> uint16x2_t {
    let __c: uint16x2_t;
    asm!("uqsub16 {0}, {1}, {2}", out(reg) __c, in(reg) __a, in(reg) __b, options(pure, nomem, nostack));
    __c
}
