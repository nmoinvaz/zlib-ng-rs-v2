/* crc32_vpclmulqdq_avx512.rs -- VPCLMULQDQ-based CRC32 with AVX-512.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::crc32_pclmulqdq_tpl::crc32_pclmulqdq_tpl;
use core::ptr::null_mut;

crc32_pclmulqdq_tpl!($, true, true, [#[target_feature(enable = "pclmulqdq,sse4.2,avx512f,avx512dq,avx512bw,avx512vl,vpclmulqdq")]]);

#[target_feature(enable = "pclmulqdq,sse4.2,avx512f,avx512dq,avx512bw,avx512vl,vpclmulqdq")]
pub unsafe fn crc32_vpclmulqdq_avx512(crc: u32, buf: *const u8, len: usize) -> u32 {
    crc32_copy_impl::<false>(crc, null_mut(), buf, len)
}

#[target_feature(enable = "pclmulqdq,sse4.2,avx512f,avx512dq,avx512bw,avx512vl,vpclmulqdq")]
pub unsafe fn crc32_copy_vpclmulqdq_avx512(crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    crc32_copy_impl::<true>(crc, dst, src, len)
}
