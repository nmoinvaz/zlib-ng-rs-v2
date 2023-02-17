/*
 * Compute the CRC32 using a parallelized folding approach with the PCLMULQDQ
 * instruction.
 *
 * A white paper describing this algorithm can be found at:
 *     doc/crc-pclmulqdq.pdf
 *
 * Copyright (C) 2013 Intel Corporation. All rights reserved.
 * Copyright (C) 2016 Marian Beermann (support for initial value)
 * Authors:
 *     Wajdi Feghali   <wajdi.k.feghali@intel.com>
 *     Jim Guilford    <james.guilford@intel.com>
 *     Vinodh Gopal    <vinodh.gopal@intel.com>
 *     Erdinc Ozturk   <erdinc.ozturk@intel.com>
 *     Jim Kukunas     <james.t.kukunas@linux.intel.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::crc32_pclmulqdq_tpl::crc32_pclmulqdq_tpl;

crc32_pclmulqdq_tpl!(cfg(false), [#[target_feature(enable = "pclmulqdq,sse4.2")]],
    crc32_fold_pclmulqdq_copy, crc32_fold_pclmulqdq, crc32_fold_pclmulqdq_reset, crc32_fold_pclmulqdq_final, crc32_pclmulqdq);
