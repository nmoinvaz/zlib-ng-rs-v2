use core::arch::asm;

pub type uint16x2_t = u32;

/* The intrinsics of core::arch::arm are not stable yet. */
#[inline(always)]
pub unsafe fn __uqsub16(__a: uint16x2_t, __b: uint16x2_t) -> uint16x2_t {
    let __c: uint16x2_t;
    asm!("uqsub16\t{0}, {1}, {2}", out(reg) __c, in(reg) __a, in(reg) __b, options(pure, nomem, nostack));
    __c
}
