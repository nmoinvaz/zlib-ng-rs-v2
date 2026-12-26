use core::ffi::c_void;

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
/* Maximum of a and b. */
macro_rules! MAX {
    ($a:expr, $b:expr) => {
        if $a < $b { $b } else { $a }
    };
}
/* Ignore unused variable warning */
macro_rules! Z_UNUSED {
    ($var:expr) => {
        let _ = $var;
    };
}

/* Reverse the bytes in a value. Use compiler intrinsics when
   possible to take advantage of hardware implementations. */
macro_rules! ZSWAP16 {
    ($q:expr) => {
        (($q) as u16).swap_bytes()
    };
}
#[macro_export]
macro_rules! ZSWAP32 {
    ($q:expr) => {
        (($q) as u32).swap_bytes()
    };
}
macro_rules! ZSWAP64 {
    ($q:expr) => {
        (($q) as u64).swap_bytes()
    };
}

#[cold]
fn cold() {}

pub fn LIKELY_NULL(x: *const c_void) -> bool {
    UNLIKELY(!x.is_null())
}

pub fn LIKELY(x: bool) -> bool {
    if !x {
        cold();
    }
    x
}

pub fn UNLIKELY(x: bool) -> bool {
    if x {
        cold();
    }
    x
}

macro_rules! prefetch {
    ($name:ident, $hint:ident, $prfm:literal) => {
        #[inline(always)]
        pub unsafe fn $name(addr: *const c_void) {
            #[cfg(target_arch = "x86")]
            core::arch::x86::_mm_prefetch(addr as *const i8, core::arch::x86::$hint);
            #[cfg(target_arch = "x86_64")]
            core::arch::x86_64::_mm_prefetch(addr as *const i8, core::arch::x86_64::$hint);
            #[cfg(target_arch = "aarch64")]
            core::arch::asm!(concat!("prfm ", $prfm, ", [{0}]"), in(reg) addr, options(nostack, preserves_flags));
            #[cfg(not(any(target_arch = "x86", target_arch = "x86_64", target_arch = "aarch64")))]
            let _ = addr;
        }
    };
}
prefetch!(PREFETCH_L1, _MM_HINT_T0, "pldl1keep");
prefetch!(PREFETCH_L2, _MM_HINT_T1, "pldl2keep");
prefetch!(PREFETCH_RW, _MM_HINT_ET1, "pstl2keep");

/* Diagnostic functions */

#[macro_export]
macro_rules! Assert {
    ($cond:expr, $msg:expr) => {
        #[cfg(feature = "zlib_debug")]
        if !$cond {
            $crate::zutil::z_error($msg);
        }
    };
}
macro_rules! Trace {
    ($($x:tt)*) => {
        #[cfg(feature = "zlib_debug")]
        if $crate::zutil::z_verbose >= 0 {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracev {
    ($($x:tt)*) => {
        #[cfg(feature = "zlib_debug")]
        if $crate::zutil::z_verbose > 0 {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracevv {
    ($($x:tt)*) => {
        #[cfg(feature = "zlib_debug")]
        if $crate::zutil::z_verbose > 1 {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracec {
    ($c:expr, $($x:tt)*) => {
        #[cfg(feature = "zlib_debug")]
        if $crate::zutil::z_verbose > 0 && $c {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracecv {
    ($c:expr, $($x:tt)*) => {
        #[cfg(feature = "zlib_debug")]
        if $crate::zutil::z_verbose > 1 && $c {
            eprint!($($x)*);
        }
    };
}

pub const UNALIGNED_OK: bool = !cfg!(feature = "no_unaligned") && cfg!(any(target_arch = "x86_64", target_arch = "x86", target_arch = "aarch64", target_arch = "arm",
    all(target_arch = "powerpc64", target_endian = "little")));
pub const UNALIGNED64_OK: bool = !cfg!(feature = "no_unaligned") && cfg!(any(target_arch = "x86_64", target_arch = "aarch64", all(target_arch = "powerpc64", target_endian = "little")));

/* Force compiler to emit unaligned memory accesses if unaligned access is supported
   on the architecture, otherwise don't assume unaligned access is supported. Older
   compilers don't optimize memcpy and memcmp calls to unaligned access instructions
   when it is supported on the architecture resulting in significant performance impact.
   Newer compilers might optimize memcpy but not all optimize memcmp for all integer types. */
macro_rules! zmemcpy_2 {
    ($dest:expr, $src:expr) => { ($dest as *mut u16).write_unaligned(($src as *const u16).read_unaligned()) };
}
macro_rules! zmemcmp_2 {
    ($str1:expr, $str2:expr) => { (($str1 as *const u16).read_unaligned() != ($str2 as *const u16).read_unaligned()) as core::ffi::c_int };
}
macro_rules! zmemcpy_4 {
    ($dest:expr, $src:expr) => { ($dest as *mut u32).write_unaligned(($src as *const u32).read_unaligned()) };
}
macro_rules! zmemcmp_4 {
    ($str1:expr, $str2:expr) => { (($str1 as *const u32).read_unaligned() != ($str2 as *const u32).read_unaligned()) as core::ffi::c_int };
}
macro_rules! zmemcpy_8 {
    ($dest:expr, $src:expr) => { ($dest as *mut u64).write_unaligned(($src as *const u64).read_unaligned()) };
}
macro_rules! zmemcmp_8 {
    ($str1:expr, $str2:expr) => { (($str1 as *const u64).read_unaligned() != ($str2 as *const u64).read_unaligned()) as core::ffi::c_int };
}
