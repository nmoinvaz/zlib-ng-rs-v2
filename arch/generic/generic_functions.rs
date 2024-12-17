/* generic_functions.rs -- generic C implementations for arch-specific functions.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "disable_runtime_cpu_detection")]
use crate::crc32::crc32_fold;
use crate::deflate::{Pos, deflate_state};
use crate::zbuild::*;
#[cfg(feature = "disable_runtime_cpu_detection")]
use crate::zlib::z_stream;
#[cfg(feature = "disable_runtime_cpu_detection")]
use core::ffi::c_uint;

pub use crate::crc32_fold_c::{crc32_fold_c, crc32_fold_copy_c, crc32_fold_final_c, crc32_fold_reset_c};
pub use crate::adler32_fold_c::adler32_fold_copy_c;

pub type adler32_func = unsafe fn(adler: u32, buf: *const u8, len: usize) -> u32;
pub type compare256_func = unsafe fn(src0: *const u8, src1: *const u8) -> u32;
pub type crc32_func = unsafe fn(crc32: u32, buf: *const u8, len: usize) -> u32;

pub use crate::adler32_c::adler32_c;
pub use crate::chunkset_c::{chunkmemset_safe_c, chunksize_c, inflate_fast_c};
pub use crate::crc32_braid_c::crc32_braid;
pub use crate::compare256_c::compare256_c;
pub use crate::compare256_c::compare256_unaligned_16;
#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
pub use crate::compare256_c::compare256_unaligned_32;
#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
pub use crate::compare256_c::compare256_unaligned_64;

pub type slide_hash_func = unsafe fn(s: *mut deflate_state);

pub use crate::slide_hash_c::slide_hash_c;
pub use crate::compare256_c::longest_match_c;
pub use crate::compare256_c::longest_match_unaligned_16;
#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
pub use crate::compare256_c::longest_match_unaligned_32;
#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
pub use crate::compare256_c::longest_match_unaligned_64;
pub use crate::compare256_c::longest_match_slow_c;
pub use crate::compare256_c::longest_match_slow_unaligned_16;
#[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
pub use crate::compare256_c::longest_match_slow_unaligned_32;
#[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
pub use crate::compare256_c::longest_match_slow_unaligned_64;

// Select generic implementation for longest_match, longest_match_slow, longest_match_slow functions.
macro_rules! select_generic {
    ($GENERIC:ident: $func:ty, $c:ident, $unaligned_16:ident, $unaligned_32:ident, $unaligned_64:ident) => {
        pub const $GENERIC: $func = 'select: {
            if cfg!(target_endian = "little") && OPTIMAL_CMP >= 32 {
                #[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
                if OPTIMAL_CMP >= 64 {
                    break 'select $unaligned_64;
                }
                #[cfg(any(feature = "have_builtin_ctz", target_env = "msvc"))]
                break 'select $unaligned_32;
                #[cfg(not(any(feature = "have_builtin_ctz", target_env = "msvc")))]
                break 'select $unaligned_16;
            }
            $c
        };
    };
}
select_generic!(longest_match_generic: unsafe fn(s: *mut deflate_state, cur_match: Pos) -> u32,
    longest_match_c, longest_match_unaligned_16, longest_match_unaligned_32, longest_match_unaligned_64);
select_generic!(longest_match_slow_generic: unsafe fn(s: *mut deflate_state, cur_match: Pos) -> u32,
    longest_match_slow_c, longest_match_slow_unaligned_16, longest_match_slow_unaligned_32, longest_match_slow_unaligned_64);
select_generic!(compare256_generic: compare256_func,
    compare256_c, compare256_unaligned_16, compare256_unaligned_32, compare256_unaligned_64);

#[cfg(feature = "disable_runtime_cpu_detection")]
pub struct native_s {
    pub adler32: unsafe fn(adler: u32, buf: *const u8, len: usize) -> u32,
    pub adler32_fold_copy: unsafe fn(adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32,
    pub chunkmemset_safe: unsafe fn(out: *mut u8, from: *mut u8, len: c_uint, left: c_uint) -> *mut u8,
    pub chunksize: unsafe fn() -> u32,
    pub compare256: unsafe fn(src0: *const u8, src1: *const u8) -> u32,
    pub crc32: unsafe fn(crc: u32, buf: *const u8, len: usize) -> u32,
    pub crc32_fold: unsafe fn(crc: *mut crc32_fold, src: *const u8, len: usize, init_crc: u32),
    pub crc32_fold_copy: unsafe fn(crc: *mut crc32_fold, dst: *mut u8, src: *const u8, len: usize),
    pub crc32_fold_final: unsafe fn(crc: *mut crc32_fold) -> u32,
    pub crc32_fold_reset: unsafe fn(crc: *mut crc32_fold) -> u32,
    pub inflate_fast: unsafe fn(strm: *mut z_stream, start: u32),
    pub longest_match: unsafe fn(s: *mut deflate_state, cur_match: Pos) -> u32,
    pub longest_match_slow: unsafe fn(s: *mut deflate_state, cur_match: Pos) -> u32,
    pub slide_hash: unsafe fn(s: *mut deflate_state),
}

#[cfg(feature = "disable_runtime_cpu_detection")]
pub const native: native_s = native_s {
    // Generic code
    adler32: adler32_c,
    adler32_fold_copy: adler32_fold_copy_c,
    chunkmemset_safe: chunkmemset_safe_c,
    chunksize: chunksize_c,
    crc32: crc32_braid,
    crc32_fold: crc32_fold_c,
    crc32_fold_copy: crc32_fold_copy_c,
    crc32_fold_final: crc32_fold_final_c,
    crc32_fold_reset: crc32_fold_reset_c,
    inflate_fast: inflate_fast_c,
    slide_hash: slide_hash_c,
    longest_match: longest_match_generic,
    longest_match_slow: longest_match_slow_generic,
    compare256: compare256_generic,
};
