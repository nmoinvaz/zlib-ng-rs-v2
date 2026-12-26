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
pub use crate::zconf::z_size_t;
#[cfg(not(feature = "zlib_compat"))]
pub use crate::zutil::zlibng_version as zVersion;
#[cfg(not(feature = "zlib_compat"))]
pub type z_size_t = usize;

/* In zlib-compat some functions and types use unsigned long, but zlib-ng use size_t */
#[cfg(feature = "zlib_compat")]
pub type z_uintmax_t = core::ffi::c_ulong;
#[cfg(not(feature = "zlib_compat"))]
pub type z_uintmax_t = usize;

/* Minimum of a and b. */
#[macro_export]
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
/* Absolute value of a. */
macro_rules! ABS {
    ($a:expr) => {
        if $a < 0 { -$a } else { $a }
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
macro_rules! ZSWAP32 {
    ($q:expr) => {
        (($q) as u32).swap_bytes()
    };
}
#[macro_export]
macro_rules! ZSWAP64 {
    ($q:expr) => {
        (($q) as u64).swap_bytes()
    };
}

macro_rules! Z_U16_TO_LE {
    ($x:expr) => { u16::to_le($x) };
}
macro_rules! Z_U32_TO_LE {
    ($x:expr) => { u32::to_le($x) };
}
macro_rules! Z_U64_TO_LE {
    ($x:expr) => { u64::to_le($x) };
}
macro_rules! Z_U16_FROM_LE {
    ($x:expr) => { u16::from_le($x) };
}
macro_rules! Z_U32_FROM_LE {
    ($x:expr) => { u32::from_le($x) };
}
macro_rules! Z_U64_FROM_LE {
    ($x:expr) => { u64::from_le($x) };
}
macro_rules! Z_U16_TO_BE {
    ($x:expr) => { u16::to_be($x) };
}
macro_rules! Z_U32_TO_BE {
    ($x:expr) => { u32::to_be($x) };
}
macro_rules! Z_U64_TO_BE {
    ($x:expr) => { u64::to_be($x) };
}
macro_rules! Z_U16_FROM_BE {
    ($x:expr) => { u16::from_be($x) };
}
macro_rules! Z_U32_FROM_BE {
    ($x:expr) => { u32::from_be($x) };
}
macro_rules! Z_U64_FROM_BE {
    ($x:expr) => { u64::from_be($x) };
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

/* Hint to compiler that a block of code is unreachable, typically in a switch default condition */
macro_rules! Z_UNREACHABLE {
    () => {
        core::hint::unreachable_unchecked()
    };
}

/* Force the compiler to treat variable as modified. Empty asm statement with an "inout" operand prevents
   the compiler from reordering or eliminating loads into the variable. This can help keep critical latency
   chains in the hot path from being shortened or optimized away. The variable is 4 bytes wide. */
macro_rules! Z_TOUCH {
    ($var:ident) => {
        #[cfg(any(target_arch = "x86_64", target_arch = "x86", target_arch = "aarch64"))]
        unsafe {
            let mut word: u32 = core::mem::transmute($var);
            #[cfg(target_arch = "aarch64")]
            core::arch::asm!("/* {0:w} */", inout(reg) word, options(pure, nomem, nostack, preserves_flags));
            #[cfg(not(target_arch = "aarch64"))]
            core::arch::asm!("/* {0:e} */", inout(reg) word, options(pure, nomem, nostack, preserves_flags));
            $var = core::mem::transmute(word);
        }
    };
}

macro_rules! HINT_ALIGNED {
    ($p:expr, $n:expr) => {
        {
            core::hint::assert_unchecked($p as usize % $n == 0);
            $p
        }
    };
}
macro_rules! HINT_ALIGNED_16 {
    ($p:expr) => { HINT_ALIGNED!($p, 16) };
}
macro_rules! HINT_ALIGNED_64 {
    ($p:expr) => { HINT_ALIGNED!($p, 64) };
}
macro_rules! HINT_ALIGNED_4096 {
    ($p:expr) => { HINT_ALIGNED!($p, 4096) };
}

/* Number of bytes needed to align ptr to the next alignment boundary */
macro_rules! ALIGN_DIFF {
    ($ptr:expr, $align:expr) => {
        ($align as usize - ($ptr as usize & ($align as usize - 1))) & ($align as usize - 1)
    };
}

/* Round up value to the nearest multiple of align (align must be power of 2) */
macro_rules! ALIGN_UP {
    ($value:expr, $align:expr) => {
        ($value + ($align - 1)) & !($align - 1)
    };
}

/* Round down value to the nearest multiple of align (align must be power of 2) */
macro_rules! ALIGN_DOWN {
    ($value:expr, $align:expr) => {
        $value & !($align - 1)
    };
}

/* PADSZ returns needed bytes to pad bpos to pad size
 * PAD_NN calculates pad size and adds it to bpos, returning the result.
 * All take an integer as bpos input, PADSZ also a pointer.
 */
macro_rules! PADSZ {
    ($bpos:expr, $pad:expr) => { ($pad - ($bpos as usize % $pad)) % $pad };
}
macro_rules! PAD_16 {
    ($bpos:expr) => { $bpos + PADSZ!($bpos, 16) };
}
macro_rules! PAD_64 {
    ($bpos:expr) => { $bpos + PADSZ!($bpos, 64) };
}
macro_rules! PAD_4096 {
    ($bpos:expr) => { $bpos + PADSZ!($bpos, 4096) };
}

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
        if unsafe { $crate::zutil::z_verbose } >= 0 {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracev {
    ($($x:tt)*) => {
        #[cfg(feature = "zlib_debug")]
        if unsafe { $crate::zutil::z_verbose } > 0 {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracevv {
    ($($x:tt)*) => {
        #[cfg(feature = "zlib_debug")]
        if unsafe { $crate::zutil::z_verbose } > 1 {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracec {
    ($c:expr, $($x:tt)*) => {
        #[cfg(feature = "zlib_debug")]
        if unsafe { $crate::zutil::z_verbose } > 0 && $c {
            eprint!($($x)*);
        }
    };
}
macro_rules! Tracecv {
    ($c:expr, $($x:tt)*) => {
        #[cfg(feature = "zlib_debug")]
        if unsafe { $crate::zutil::z_verbose } > 1 && $c {
            eprint!($($x)*);
        }
    };
}

/* OPTIMAL_CMP values determine the comparison width:
 * 64: Best for 64-bit architectures with unaligned access
 * 32: Best for 32-bit architectures with unaligned access
 * 16: Safe default for unknown architectures
 * 8:  Safe fallback for architectures without unaligned access
 * Note: The unaligned access mentioned is cpu-support, this allows compiler or
 *       separate unaligned intrinsics to utilize safe unaligned access, without
 *       utilizing unaligned pointers that are known to have undefined behavior.
 */
pub const OPTIMAL_CMP: u32 = if cfg!(target_pointer_width = "64") {
    64
} else if cfg!(target_pointer_width = "32") {
    32
} else {
    16
};

