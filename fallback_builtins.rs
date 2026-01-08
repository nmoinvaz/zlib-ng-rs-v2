/* This is not a general purpose replacement for __builtin_ctz. The function expects that value is != 0
 */
#[cfg(target_env = "msvc")]
#[inline(always)]
pub unsafe fn ctz(value: u32) -> u32 {
    Assert!(value != 0, c"Invalid input value: 0");
    #[cfg(all(feature = "x86_features", target_arch = "x86"))]
    return core::arch::x86::_tzcnt_u32(value);
    #[cfg(all(feature = "x86_features", target_arch = "x86_64"))]
    return core::arch::x86_64::_tzcnt_u32(value);
    #[cfg(not(all(feature = "x86_features", any(target_arch = "x86", target_arch = "x86_64"))))]
    value.trailing_zeros()
}
#[cfg(not(target_env = "msvc"))]
#[inline(always)]
pub unsafe fn ctz(value: u32) -> u32 {
    value.trailing_zeros()
}

/* This is not a general purpose replacement for __builtin_ctzll. The function expects that value is != 0
 */
#[cfg(all(target_env = "msvc", target_pointer_width = "64"))]
#[inline(always)]
pub unsafe fn ctzll(value: u64) -> u32 {
    Assert!(value != 0, c"Invalid input value: 0");
    #[cfg(feature = "x86_features")]
    return core::arch::x86_64::_tzcnt_u64(value) as u32;
    #[cfg(not(feature = "x86_features"))]
    value.trailing_zeros()
}
#[cfg(not(target_env = "msvc"))]
#[inline(always)]
pub unsafe fn ctzll(value: u64) -> u32 {
    value.trailing_zeros()
}

#[cfg(feature = "have_builtin_bitreverse16")]
#[inline(always)]
pub fn bitreverse16(value: u16) -> u16 {
    value.reverse_bits()
}
#[cfg(all(not(feature = "have_builtin_bitreverse16"), target_arch = "loongarch64"))]
/* LoongArch bit reversal for 16-bit values */
#[inline(always)]
pub fn bitreverse16(value: u16) -> u16 {
    let res: u32;
    unsafe { core::arch::asm!("bitrev.w {0}, {1}", out(reg) res, in(reg) value as u32, options(pure, nomem, nostack)) };
    (res >> 16) as u16
}
#[cfg(all(not(feature = "have_builtin_bitreverse16"), not(target_arch = "loongarch64")))]
/* Bit reversal for 8-bit values using multiplication method */
macro_rules! bitrev8 {
    ($value:expr) => {
        (((($value) as u8 as u64 * 0x80200802) & 0x0884422110).wrapping_mul(0x0101010101) >> 32) as u8
    };
}
#[cfg(all(not(feature = "have_builtin_bitreverse16"), not(target_arch = "loongarch64")))]
/* General purpose bit reversal for 16-bit values */
#[inline(always)]
pub fn bitreverse16(value: u16) -> u16 {
    bitrev8!(value >> 8) as u16 | (bitrev8!(value) as u16) << 8
}
