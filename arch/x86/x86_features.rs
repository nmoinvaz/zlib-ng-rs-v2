/* x86_features.rs - x86 feature check
 *
 * Copyright (C) 2013 Intel Corporation. All rights reserved.
 * Author:
 *  Jim Kukunas
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

 /* x86_features.rs -- check for CPU features
  * Copyright (C) 2013 Intel Corporation Jim Kukunas
  * For conditions of distribution and use, see copyright notice in zlib.rs
  */

use core::arch::asm;
#[cfg(target_arch = "x86")]
use core::arch::x86::{CpuidResult, __cpuid, __cpuid_count};
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::{CpuidResult, __cpuid, __cpuid_count};
use core::ffi::{c_int, c_uint};

pub struct x86_cpu_features {
    pub has_avx2: c_int,
    pub has_avx512: c_int,
    pub has_avx512vnni: c_int,
    pub has_sse2: c_int,
    pub has_ssse3: c_int,
    pub has_sse42: c_int,
    pub has_pclmulqdq: c_int,
    pub has_vpclmulqdq: c_int,
    pub has_os_save_ymm: c_int,
    pub has_os_save_zmm: c_int,
}

#[cfg(feature = "x86_sse2")]
pub use crate::chunkset_sse2::{chunkmemset_safe_sse2, chunksize_sse2, inflate_fast_sse2};
#[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_sse2::compare256_sse2;
#[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_sse2::longest_match_sse2;
#[cfg(all(feature = "x86_sse2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_sse2::longest_match_slow_sse2;
#[cfg(feature = "x86_sse2")]
pub use crate::slide_hash_sse2::slide_hash_sse2;
#[cfg(feature = "x86_ssse3")]
pub use crate::adler32_ssse3::adler32_ssse3;
#[cfg(feature = "x86_ssse3")]
pub use crate::chunkset_ssse3::{chunkmemset_safe_ssse3, inflate_fast_ssse3};
#[cfg(feature = "x86_sse42")]
pub use crate::adler32_sse42::adler32_fold_copy_sse42;
#[cfg(feature = "x86_sse42")]
pub use crate::insert_string_sse42::insert_string_sse42;
#[cfg(feature = "x86_sse42")]
pub use crate::insert_string_sse42::quick_insert_string_sse42;
#[cfg(feature = "x86_sse42")]
pub use crate::insert_string_sse42::update_hash_sse42;
#[cfg(feature = "x86_avx2")]
pub use crate::adler32_avx2::adler32_avx2;
#[cfg(feature = "x86_avx2")]
pub use crate::adler32_avx2::adler32_fold_copy_avx2;
#[cfg(feature = "x86_avx2")]
pub use crate::chunkset_avx2::{chunkmemset_safe_avx2, chunksize_avx2, inflate_fast_avx2};
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_avx2::compare256_avx2;
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_avx2::longest_match_avx2;
#[cfg(all(feature = "x86_avx2", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub use crate::compare256_avx2::longest_match_slow_avx2;
#[cfg(feature = "x86_avx2")]
pub use crate::slide_hash_avx2::slide_hash_avx2;
#[cfg(feature = "x86_avx512")]
pub use crate::adler32_avx512::adler32_avx512;
#[cfg(feature = "x86_avx512")]
pub use crate::adler32_avx512::adler32_fold_copy_avx512;
#[cfg(feature = "x86_avx512vnni")]
pub use crate::adler32_avx512_vnni::adler32_avx512_vnni;
#[cfg(feature = "x86_avx512vnni")]
pub use crate::adler32_avx512_vnni::adler32_fold_copy_avx512_vnni;
#[cfg(feature = "x86_pclmulqdq_crc")]
pub use crate::crc32_pclmulqdq::{crc32_fold_pclmulqdq, crc32_fold_pclmulqdq_copy, crc32_fold_pclmulqdq_final, crc32_fold_pclmulqdq_reset, crc32_pclmulqdq};
#[cfg(feature = "x86_vpclmulqdq_crc")]
pub use crate::crc32_vpclmulqdq::{crc32_fold_vpclmulqdq, crc32_fold_vpclmulqdq_copy, crc32_fold_vpclmulqdq_final, crc32_fold_vpclmulqdq_reset, crc32_vpclmulqdq};

#[inline]
unsafe fn xgetbv(xcr: c_uint) -> u64 {
    let (eax, edx): (u32, u32);
    asm!("xgetbv", in("ecx") xcr, out("eax") eax, out("edx") edx, options(nomem, nostack, preserves_flags));
    (edx as u64) << 32 | eax as u64
}

pub unsafe fn x86_check_features(features: *mut x86_cpu_features) {
    let CpuidResult { eax: maxbasic, .. } = __cpuid(0);
    let CpuidResult { ecx, edx, .. } = __cpuid(1);

    (*features).has_sse2 = (edx & 0x4000000) as c_int;
    (*features).has_ssse3 = (ecx & 0x200) as c_int;
    (*features).has_sse42 = (ecx & 0x100000) as c_int;
    (*features).has_pclmulqdq = (ecx & 0x2) as c_int;

    if ecx & 0x08000000 != 0 {
        let xfeature: u64 = xgetbv(0);

        (*features).has_os_save_ymm = ((xfeature & 0x06) == 0x06) as c_int;
        (*features).has_os_save_zmm = ((xfeature & 0xe6) == 0xe6) as c_int;
    }

    if maxbasic >= 7 {
        let CpuidResult { ebx, ecx, .. } = __cpuid_count(7, 0);

        // check BMI1 bit
        // Reference: https://software.intel.com/sites/default/files/article/405250/how-to-detect-new-instruction-support-in-the-4th-generation-intel-core-processor-family.pdf
        (*features).has_vpclmulqdq = (ecx & 0x400) as c_int;

        // check AVX2 bit if the OS supports saving YMM registers
        if (*features).has_os_save_ymm != 0 {
            (*features).has_avx2 = (ebx & 0x20) as c_int;
        }

        // check AVX512 bits if the OS supports saving ZMM registers
        if (*features).has_os_save_zmm != 0 {
            (*features).has_avx512 = (ebx & 0x00010000) as c_int;
            (*features).has_avx512vnni = (ecx & 0x800) as c_int;
        }
    }
}
