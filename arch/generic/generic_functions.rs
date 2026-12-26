/* generic_functions.rs -- generic C implementations for arch-specific functions.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::deflate_state;
#[cfg(feature = "disable_runtime_cpu_detection")]
use crate::inflate::inflate_state;
#[cfg(feature = "disable_runtime_cpu_detection")]
use crate::inflate_buffers::{inflate_input, inflate_output};
#[cfg(feature = "disable_runtime_cpu_detection")]
use crate::zlib::z_stream;

pub type adler32_func = unsafe fn(adler: u32, buf: *const u8, len: usize) -> u32;
pub type adler32_copy_func = unsafe fn(adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32;
pub type compare256_func = unsafe fn(src0: *const u8, src1: *const u8) -> u32;
pub type crc32_func = unsafe fn(crc: u32, buf: *const u8, len: usize) -> u32;
pub type crc32_copy_func = unsafe fn(crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32;
pub type slide_hash_func = unsafe fn(s: *mut deflate_state);

#[allow(unused_imports)]
pub use crate::crc32::crc32_small;

pub use crate::adler32_c::{adler32_c, adler32_copy_c};

pub use crate::chunkset_c::chunkmemset_safe_c;

pub use crate::compare256_c::{compare256_64, compare256_8, compare256_c};

pub use crate::crc32_braid_c::{crc32_braid, crc32_copy_braid};

#[cfg(not(feature = "without_chorba"))]
pub use crate::crc32_chorba_c::{crc32_chorba, crc32_copy_chorba};

pub use crate::chunkset_c::{inflate_fast_c, inflate_fast_safe_c};

pub use crate::compare256_c::{longest_match_c, longest_match_slow_knuth_c, longest_match_slow_roll_c};

pub use crate::slide_hash_c::{slide_hash_c, slide_hash_head_c};

#[cfg(feature = "disable_runtime_cpu_detection")]
pub struct native_s {
    pub adler32: unsafe fn(adler: u32, buf: *const u8, len: usize) -> u32,
    pub adler32_copy: unsafe fn(adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32,
    pub chunkmemset_safe: unsafe fn(out: *mut u8, from: *mut u8, len: usize, left: usize) -> *mut u8,
    pub compare256: unsafe fn(src0: *const u8, src1: *const u8) -> u32,
    pub crc32: unsafe fn(crc: u32, buf: *const u8, len: usize) -> u32,
    pub crc32_copy: unsafe fn(crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32,
    pub inflate_fast: unsafe fn(strm: &mut z_stream, state: &mut inflate_state, input: &mut inflate_input, output: &mut inflate_output),
    pub inflate_fast_safe: unsafe fn(strm: &mut z_stream, state: &mut inflate_state, input: &mut inflate_input, output: &mut inflate_output),
    pub longest_match: unsafe fn(s: *mut deflate_state, cur_match: u32) -> u32,
    pub longest_match_slow_knuth: unsafe fn(s: *mut deflate_state, cur_match: u32) -> u32,
    pub longest_match_slow_roll: unsafe fn(s: *mut deflate_state, cur_match: u32) -> u32,
    pub slide_hash: unsafe fn(s: *mut deflate_state),
    pub slide_hash_head: unsafe fn(s: *mut deflate_state),
}

#[cfg(feature = "disable_runtime_cpu_detection")]
pub const native: native_s = native_s {
    // Generic fallbacks when no native implementation exists
    adler32: adler32_c,
    adler32_copy: adler32_copy_c,
    chunkmemset_safe: chunkmemset_safe_c,
    #[cfg(not(feature = "without_chorba"))]
    crc32: crc32_chorba,
    #[cfg(feature = "without_chorba")]
    crc32: crc32_braid,
    #[cfg(not(feature = "without_chorba"))]
    crc32_copy: crc32_copy_chorba,
    #[cfg(feature = "without_chorba")]
    crc32_copy: crc32_copy_braid,
    inflate_fast: inflate_fast_c,
    inflate_fast_safe: inflate_fast_safe_c,
    slide_hash: slide_hash_c,
    slide_hash_head: slide_hash_head_c,
    longest_match: longest_match_c,
    longest_match_slow_knuth: longest_match_slow_knuth_c,
    longest_match_slow_roll: longest_match_slow_roll_c,
    compare256: compare256_c,
};
