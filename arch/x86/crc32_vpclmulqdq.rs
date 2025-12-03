/* crc32_vpclmulqdq.rs -- VPCMULQDQ-based CRC32 folding implementation.
 * Copyright Wangyang Guo (wangyang.guo@intel.com)
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::crc32_fold_pclmulqdq_tpl::crc32_fold_pclmulqdq_tpl;
use core::ptr::null_mut;

crc32_fold_pclmulqdq_tpl!(true, [#[target_feature(enable = "pclmulqdq,sse4.2,avx512f,avx512dq,avx512bw,avx512vl,vpclmulqdq")]]);

#[target_feature(enable = "pclmulqdq,sse4.2,avx512f,avx512dq,avx512bw,avx512vl,vpclmulqdq")]
pub unsafe fn crc32_fold_vpclmulqdq_reset(crc: *mut crc32_fold) -> u32 {
    crc32_fold_reset(crc)
}

#[target_feature(enable = "pclmulqdq,sse4.2,avx512f,avx512dq,avx512bw,avx512vl,vpclmulqdq")]
pub unsafe fn crc32_fold_vpclmulqdq_final(crc: *mut crc32_fold) -> u32 {
    crc32_fold_final(crc)
}

#[target_feature(enable = "pclmulqdq,sse4.2,avx512f,avx512dq,avx512bw,avx512vl,vpclmulqdq")]
pub unsafe fn crc32_fold_vpclmulqdq(crc: *mut crc32_fold, src: *const u8, len: usize, init_crc: u32) {
    crc32_fold_copy::<false>(crc, null_mut(), src, len, init_crc);
}

#[target_feature(enable = "pclmulqdq,sse4.2,avx512f,avx512dq,avx512bw,avx512vl,vpclmulqdq")]
pub unsafe fn crc32_fold_vpclmulqdq_copy(crc: *mut crc32_fold, dst: *mut u8, src: *const u8, len: usize) {
    crc32_fold_copy::<true>(crc, dst, src, len, 0);
}

#[target_feature(enable = "pclmulqdq,sse4.2,avx512f,avx512dq,avx512bw,avx512vl,vpclmulqdq")]
pub unsafe fn crc32_vpclmulqdq(crc32: u32, buf: *const u8, len: usize) -> u32 {
    /* For lens smaller than ~12, crc32_small method is faster.
     * But there are also minimum requirements for the pclmul functions due to alignment */
    if len < 16 {
        return crc32_small(crc32, buf, len);
    }

    #[repr(C, align(16))]
    struct aligned(crc32_fold);
    let mut crc_state: aligned = core::mem::zeroed();
    crc32_fold_reset(&mut crc_state.0);
    crc32_fold_copy::<false>(&mut crc_state.0, null_mut(), buf, len, crc32);
    crc32_fold_final(&mut crc_state.0)
}
