/* adler32_avx512.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011 Mark Adler
 * Authors:
 *   Adam Stylinski <kungfujesus06@gmail.com>
 *   Brian Bockelman <bockelman@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_avx512_p::*;
use crate::adler32_avx512_tpl::adler32_avx512_tpl;
use crate::adler32_p::*;
#[cfg(feature = "x86_avx2_adler32")]
use crate::cpu_features::adler32_avx2;
#[cfg(all(feature = "x86_ssse3_adler32", not(feature = "x86_avx2_adler32")))]
use crate::cpu_features::adler32_ssse3;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

adler32_avx512_tpl!(adler32_avx512);
adler32_avx512_tpl!(adler32_fold_copy_avx512, dst);
