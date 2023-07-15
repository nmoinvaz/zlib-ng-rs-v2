#[cfg(any(target_arch = "aarch64", target_arch = "arm64ec"))]
pub use core::arch::aarch64::*;

#[cfg(all(any(target_arch = "aarch64", target_arch = "arm64ec"), feature = "arm_neon"))]
macro_rules! vqsubq_u16_x4_x1 {
    ($out:ident, $a:ident, $b:expr) => {
        $out.0 = vqsubq_u16($a.0, $b);
        $out.1 = vqsubq_u16($a.1, $b);
        $out.2 = vqsubq_u16($a.2, $b);
        $out.3 = vqsubq_u16($a.3, $b);
    };
}
#[cfg(all(any(target_arch = "aarch64", target_arch = "arm64ec"), feature = "arm_neon"))]
pub(crate) use vqsubq_u16_x4_x1;

#[cfg(all(any(target_arch = "aarch64", target_arch = "arm64ec"), not(feature = "arm_neon_hasld4"), feature = "arm_neon"))]
#[inline(always)]
pub unsafe fn vld1q_u16_x4(a: *const u16) -> uint16x8x4_t {
    uint16x8x4_t(vld1q_u16(a), vld1q_u16(a.add(8)), vld1q_u16(a.add(16)), vld1q_u16(a.add(24)))
}

#[cfg(all(any(target_arch = "aarch64", target_arch = "arm64ec"), not(feature = "arm_neon_hasld4"), feature = "arm_neon"))]
#[inline(always)]
pub unsafe fn vld1q_u8_x4(a: *const u8) -> uint8x16x4_t {
    uint8x16x4_t(vld1q_u8(a), vld1q_u8(a.add(16)), vld1q_u8(a.add(32)), vld1q_u8(a.add(48)))
}

#[cfg(all(any(target_arch = "aarch64", target_arch = "arm64ec"), not(feature = "arm_neon_hasld4"), feature = "arm_neon"))]
#[inline(always)]
pub unsafe fn vst1q_u16_x4(p: *mut u16, a: uint16x8x4_t) {
    vst1q_u16(p, a.0);
    vst1q_u16(p.add(8), a.1);
    vst1q_u16(p.add(16), a.2);
    vst1q_u16(p.add(24), a.3);
}
