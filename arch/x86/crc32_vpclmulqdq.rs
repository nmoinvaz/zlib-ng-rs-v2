/* crc32_vpclmulqdq.rs -- VPCMULQDQ-based CRC32 folding implementation.
 * Copyright Wangyang Guo (wangyang.guo@intel.com)
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::crc32_pclmulqdq_tpl::crc32_pclmulqdq_tpl;

crc32_pclmulqdq_tpl!(cfg(true), [#[target_feature(enable = "pclmulqdq,sse4.2,avx512f,avx512dq,avx512bw,avx512vl,vpclmulqdq")]],
    crc32_fold_vpclmulqdq_copy, crc32_fold_vpclmulqdq, crc32_fold_vpclmulqdq_reset, crc32_fold_vpclmulqdq_final, crc32_vpclmulqdq);
