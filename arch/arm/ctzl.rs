use core::ffi::c_ulong;

#[cfg(target_env = "msvc")]
#[inline(always)]
pub unsafe fn ctzl(value: c_ulong) -> c_ulong {
    value.reverse_bits().leading_zeros() as c_ulong
}
