/* This is not a general purpose replacement for __builtin_ctz. The function expects that value is != 0
 */
#[cfg(target_env = "msvc")]
#[inline(always)]
pub fn ctz(value: u32) -> u32 {
    Assert!(value != 0, c"Invalid input value: 0");
    value.trailing_zeros()
}
#[cfg(not(target_env = "msvc"))]
#[inline(always)]
pub fn ctz(value: u32) -> u32 {
    value.trailing_zeros()
}

/* This is not a general purpose replacement for __builtin_ctzll. The function expects that value is != 0
 */
#[cfg(all(target_env = "msvc", target_arch = "x86_64"))]
#[inline(always)]
pub fn ctzll(value: u64) -> u32 {
    Assert!(value != 0, c"Invalid input value: 0");
    value.trailing_zeros()
}
#[cfg(not(target_env = "msvc"))]
#[inline(always)]
pub fn ctzll(value: u64) -> u32 {
    value.trailing_zeros()
}
