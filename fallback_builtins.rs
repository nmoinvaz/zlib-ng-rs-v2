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
#[cfg(all(target_env = "msvc", target_arch = "x86_64"))]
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
