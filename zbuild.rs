#[cfg(feature = "zlib_compat")]
#[macro_export]
macro_rules! PREFIX2 {
    (VERSION) => { $crate::zlib::ZLIB_VERSION };
    (VERNUM) => { $crate::zlib::ZLIB_VERNUM };
}
#[cfg(not(feature = "zlib_compat"))]
#[macro_export]
macro_rules! PREFIX2 {
    (VERSION) => { $crate::zlib::ZLIBNG_VERSION };
    (VERNUM) => { $crate::zlib::ZLIBNG_VERNUM };
}
#[cfg(feature = "zlib_compat")]
pub use crate::zutil::zlibVersion as zVersion;
#[cfg(feature = "zlib_compat")]
pub type z_size_t = core::ffi::c_ulong;
#[cfg(not(feature = "zlib_compat"))]
pub use crate::zutil::zlibng_version as zVersion;
#[cfg(not(feature = "zlib_compat"))]
pub type z_size_t = usize;

/* Minimum of a and b. */
macro_rules! MIN {
    ($a:expr, $b:expr) => {
        if $a > $b { $b } else { $a }
    };
}
pub(crate) use MIN;
/* Maximum of a and b. */
macro_rules! MAX {
    ($a:expr, $b:expr) => {
        if $a < $b { $b } else { $a }
    };
}
pub(crate) use MAX;
/* Ignore unused variable warning */
macro_rules! Z_UNUSED {
    ($var:expr) => {
        let _ = $var;
    };
}
#[allow(unused_imports)]
pub(crate) use Z_UNUSED;
