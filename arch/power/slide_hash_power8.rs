/* Optimized slide_hash for POWER processors
 * Copyright (C) 2019-2020 IBM Corporation
 * Author: Matheus Castanho <msc@linux.ibm.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::slide_ppc_tpl::slide_ppc_tpl;
use core::arch::asm;

slide_ppc_tpl!(slide_hash_power8, slide_hash_head_power8);
