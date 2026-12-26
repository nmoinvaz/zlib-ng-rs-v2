/* Optimized slide_hash for PowerPC processors with VMX instructions
 * Copyright (C) 2017-2021 Mika T. Lindqvist <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::slide_ppc_tpl::slide_ppc_tpl;
use core::arch::asm;

slide_ppc_tpl!(slide_hash_vmx, slide_hash_head_vmx);
