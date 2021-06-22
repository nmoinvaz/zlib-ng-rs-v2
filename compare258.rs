/* compare258.rs -- aligned and unaligned versions of compare258
 * Copyright (C) 2020 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
#[cfg(all(feature = "unaligned_ok", any(feature = "have_builtin_ctz", target_env = "msvc")))]
use crate::fallback_builtins::ctz;
#[cfg(all(feature = "unaligned_ok", feature = "unaligned64_ok", any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64"))))]
use crate::fallback_builtins::ctzll;
use crate::match_tpl::*;
use crate::zutil::*;
use core::ffi::{c_uchar, c_uint};

/* ALIGNED, byte comparison */
#[inline]
unsafe fn compare256_c_static(mut src0: *const c_uchar, mut src1: *const c_uchar) -> u32 {
    let mut len: u32 = 0;

    loop {
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if *src0 != *src1 {
            return len;
        }
        src0 = src0.add(1);
        src1 = src1.add(1);
        len += 1;
        if len >= 256 {
            break;
        }
    }

    256
}

#[inline]
unsafe fn compare258_c_static(mut src0: *const c_uchar, mut src1: *const c_uchar) -> u32 {
    if *src0 != *src1 {
        return 0;
    }
    src0 = src0.add(1);
    src1 = src1.add(1);
    if *src0 != *src1 {
        return 1;
    }
    src0 = src0.add(1);
    src1 = src1.add(1);

    compare256_c_static(src0, src1) + 2
}

pub unsafe fn compare258_c(src0: *const c_uchar, src1: *const c_uchar) -> u32 {
    compare258_c_static(src0, src1)
}

match_tpl!(longest_match_c, compare256_c_static, compare258_c_static, false);
match_tpl!(longest_match_slow_c, compare256_c_static, compare258_c_static, true);

/* UNALIGNED_OK, 16-bit integer comparison */
#[cfg(feature = "unaligned_ok")]
#[inline]
unsafe fn compare256_unaligned_16_static(mut src0: *const c_uchar, mut src1: *const c_uchar) -> u32 {
    let mut len: u32 = 0;

    loop {
        if (src0 as *const u16).read_unaligned() != (src1 as *const u16).read_unaligned() {
            return len + (*src0 == *src1) as u32;
        }
        src0 = src0.add(2);
        src1 = src1.add(2);
        len += 2;
        if (src0 as *const u16).read_unaligned() != (src1 as *const u16).read_unaligned() {
            return len + (*src0 == *src1) as u32;
        }
        src0 = src0.add(2);
        src1 = src1.add(2);
        len += 2;
        if (src0 as *const u16).read_unaligned() != (src1 as *const u16).read_unaligned() {
            return len + (*src0 == *src1) as u32;
        }
        src0 = src0.add(2);
        src1 = src1.add(2);
        len += 2;
        if (src0 as *const u16).read_unaligned() != (src1 as *const u16).read_unaligned() {
            return len + (*src0 == *src1) as u32;
        }
        src0 = src0.add(2);
        src1 = src1.add(2);
        len += 2;
        if len >= 256 {
            break;
        }
    }

    256
}

#[cfg(feature = "unaligned_ok")]
#[inline]
unsafe fn compare258_unaligned_16_static(src0: *const c_uchar, src1: *const c_uchar) -> u32 {
    if (src0 as *const u16).read_unaligned() != (src1 as *const u16).read_unaligned() {
        return (*src0 == *src1) as u32;
    }

    compare256_unaligned_16_static(src0.add(2), src1.add(2)) + 2
}

#[cfg(feature = "unaligned_ok")]
pub unsafe fn compare258_unaligned_16(src0: *const c_uchar, src1: *const c_uchar) -> u32 {
    compare258_unaligned_16_static(src0, src1)
}

#[cfg(feature = "unaligned_ok")]
match_tpl!(longest_match_unaligned_16, compare256_unaligned_16_static, compare258_unaligned_16_static, false);
#[cfg(feature = "unaligned_ok")]
match_tpl!(longest_match_slow_unaligned_16, compare256_unaligned_16_static, compare258_unaligned_16_static, true);

/* UNALIGNED_OK, 32-bit integer comparison */
#[cfg(all(feature = "unaligned_ok", any(feature = "have_builtin_ctz", target_env = "msvc")))]
#[inline]
unsafe fn compare256_unaligned_32_static(mut src0: *const c_uchar, mut src1: *const c_uchar) -> u32 {
    let mut len: u32 = 0;

    loop {
        let sv: u32 = (src0 as *const u32).read_unaligned();
        let mv: u32 = (src1 as *const u32).read_unaligned();
        let diff: u32 = sv ^ mv;

        if diff != 0 {
            let match_byte: u32 = ctz(diff) as u32 / 8;
            return len + match_byte;
        }

        src0 = src0.add(4);
        src1 = src1.add(4);
        len += 4;
        if len >= 256 {
            break;
        }
    }

    256
}

#[cfg(all(feature = "unaligned_ok", any(feature = "have_builtin_ctz", target_env = "msvc")))]
#[inline]
unsafe fn compare258_unaligned_32_static(src0: *const c_uchar, src1: *const c_uchar) -> u32 {
    if (src0 as *const u16).read_unaligned() != (src1 as *const u16).read_unaligned() {
        return (*src0 == *src1) as u32;
    }

    compare256_unaligned_32_static(src0.add(2), src1.add(2)) + 2
}

#[cfg(all(feature = "unaligned_ok", any(feature = "have_builtin_ctz", target_env = "msvc")))]
pub unsafe fn compare258_unaligned_32(src0: *const c_uchar, src1: *const c_uchar) -> u32 {
    compare258_unaligned_32_static(src0, src1)
}

#[cfg(all(feature = "unaligned_ok", any(feature = "have_builtin_ctz", target_env = "msvc")))]
match_tpl!(longest_match_unaligned_32, compare256_unaligned_32_static, compare258_unaligned_32_static, false);
#[cfg(all(feature = "unaligned_ok", any(feature = "have_builtin_ctz", target_env = "msvc")))]
match_tpl!(longest_match_slow_unaligned_32, compare256_unaligned_32_static, compare258_unaligned_32_static, true);

/* UNALIGNED64_OK, 64-bit integer comparison */
#[cfg(all(feature = "unaligned_ok", feature = "unaligned64_ok", any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64"))))]
#[inline]
unsafe fn compare256_unaligned_64_static(mut src0: *const c_uchar, mut src1: *const c_uchar) -> u32 {
    let mut len: u32 = 0;

    loop {
        let sv: u64 = (src0 as *const u64).read_unaligned();
        let mv: u64 = (src1 as *const u64).read_unaligned();
        let diff: u64 = sv ^ mv;

        if diff != 0 {
            let match_byte: u64 = ctzll(diff) as u64 / 8;
            return len + match_byte as u32;
        }

        src0 = src0.add(8);
        src1 = src1.add(8);
        len += 8;
        if len >= 256 {
            break;
        }
    }

    256
}

#[cfg(all(feature = "unaligned_ok", feature = "unaligned64_ok", any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64"))))]
#[inline]
unsafe fn compare258_unaligned_64_static(src0: *const c_uchar, src1: *const c_uchar) -> u32 {
    if (src0 as *const u16).read_unaligned() != (src1 as *const u16).read_unaligned() {
        return (*src0 == *src1) as u32;
    }

    compare256_unaligned_64_static(src0.add(2), src1.add(2)) + 2
}

#[cfg(all(feature = "unaligned_ok", feature = "unaligned64_ok", any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64"))))]
pub unsafe fn compare258_unaligned_64(src0: *const c_uchar, src1: *const c_uchar) -> u32 {
    compare258_unaligned_64_static(src0, src1)
}

#[cfg(all(feature = "unaligned_ok", feature = "unaligned64_ok", any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64"))))]
match_tpl!(longest_match_unaligned_64, compare256_unaligned_64_static, compare258_unaligned_64_static, false);
#[cfg(all(feature = "unaligned_ok", feature = "unaligned64_ok", any(feature = "have_builtin_ctzll", all(target_env = "msvc", target_arch = "x86_64"))))]
match_tpl!(longest_match_slow_unaligned_64, compare256_unaligned_64_static, compare258_unaligned_64_static, true);
