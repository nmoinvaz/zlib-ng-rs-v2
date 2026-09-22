#![allow(unexpected_cfgs)]
use std::ffi::CStr;
#[cfg(all(not(installed), feature = "consumer_zlib_compat"))]
use z::zlib::zlibVersion as VERSION_FUNC;
#[cfg(all(not(installed), not(feature = "consumer_zlib_compat")))]
use z::zlib::zlibng_version as VERSION_FUNC;

// CMake finds the installed library, which has only the C interface.
#[cfg(installed)]
unsafe extern "C" {
    #[cfg_attr(feature = "consumer_zlib_compat", link_name = "zlibVersion")]
    #[cfg_attr(not(feature = "consumer_zlib_compat"), link_name = "zlibng_version")]
    fn VERSION_FUNC() -> *const std::ffi::c_char;
}

fn main() {
    println!("zlib-ng: {}", unsafe { CStr::from_ptr(VERSION_FUNC()) }.to_str().unwrap());
}
