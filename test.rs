use core::ffi::c_int;

unsafe extern "C" {
    fn getchar() -> c_int;
}
pub unsafe fn hello() -> c_int { getchar() }
