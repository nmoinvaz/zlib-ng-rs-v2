/* crc32_fold_vpclmulqdq.rs -- VPCMULQDQ-based CRC32 folding implementation.
 * Copyright Wangyang Guo (wangyang.guo@intel.com)
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::crc32_fold_vpclmulqdq_tpl::crc32_fold_vpclmulqdq_tpl;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

macro_rules! ONCE {
    ($first:ident, $op:expr) => {
        if $first != 0 {
            $first = 0;
            $op;
        }
    };
}
macro_rules! XOR_INITIAL {
    ($where:ident, $zmm_initial:ident, $first:ident) => { ONCE!($first, $where = _mm512_xor_si512($where, $zmm_initial)) };
}

crc32_fold_vpclmulqdq_tpl!(fold_16_vpclmulqdq, (), (init_crc, zmm_initial, first));
crc32_fold_vpclmulqdq_tpl!(fold_16_vpclmulqdq_copy, (dst), ());
