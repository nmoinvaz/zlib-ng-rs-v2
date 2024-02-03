/* generic_functions.rs -- generic C implementations for arch-specific functions.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::{Pos, deflate_state};
use crate::zbuild::*;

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

pub use crate::insert_string_c::insert_string_c;
pub use crate::insert_string_c::quick_insert_string_c;
pub use crate::slide_hash_c::slide_hash_c;
pub use crate::insert_string_c::update_hash_c;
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
            if UNALIGNED_OK && cfg!(target_endian = "little") {
                #[cfg(any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64")))]
                if UNALIGNED64_OK {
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
