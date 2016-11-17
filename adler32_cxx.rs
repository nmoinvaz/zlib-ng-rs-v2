/* adler32.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* @(#) $Id$ */

use crate::zutil::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_int, c_uint};

const BASE: uLong = 65521;      /* largest prime smaller than 65536 */
const NMAX: uInt = 5552;
/* NMAX is the largest n such that 255n(n+1)/2 + (n+1)(BASE-1) <= 2^32-1 */

/*
 * As we are using _signed_ integer arithmetic for the SSE/AVX2 implementations,
 * we consider the max as 2^31-1
 */
const NMAX_VEC: uInt = 5552;

const NMAX_VEC2: uInt = 5552;

macro_rules! DO1 {
    ($buf:ident, $i:expr, $adler:ident, $sum2:ident) => {
        $adler += *$buf.add($i) as uLong;
        $sum2 += $adler;
    };
}
macro_rules! DO2 {
    ($buf:ident, $i:expr, $($s:ident),*) => { DO1!($buf, $i, $($s),*); DO1!($buf, $i + 1, $($s),*); };
}
macro_rules! DO4 {
    ($buf:ident, $i:expr, $($s:ident),*) => { DO2!($buf, $i, $($s),*); DO2!($buf, $i + 2, $($s),*); };
}
macro_rules! DO8 {
    ($buf:ident, $i:expr, $($s:ident),*) => { DO4!($buf, $i, $($s),*); DO4!($buf, $i + 4, $($s),*); };
}
macro_rules! DO16 {
    ($buf:ident, $($s:ident),*) => { DO8!($buf, 0, $($s),*); DO8!($buf, 8, $($s),*); };
}

/* use NO_DIVIDE if your processor does not do division in hardware --
   try it both ways to see which is faster */
/* note that this assumes BASE is 65521, where 65536 % 65521 == 15
   (thank you to John Reiser for pointing this out) */
#[cfg(feature = "no_divide")]
macro_rules! CHOP {
    ($a:ident) => {
        let tmp: uLong = $a >> 16;
        $a &= 0xffff;
        $a += (tmp << 4) - tmp;
    };
}
#[cfg(feature = "no_divide")]
macro_rules! MOD28 {
    ($a:ident) => {
        CHOP!($a);
        if $a >= BASE {
            $a -= BASE;
        }
    };
}
#[cfg(feature = "no_divide")]
macro_rules! MOD {
    ($a:ident) => {
        CHOP!($a);
        MOD28!($a);
    };
}
#[cfg(feature = "no_divide")]
macro_rules! MOD63 {
    ($a:ident) => { /* this assumes a is not negative */
        let mut tmp: z_off64_t = $a >> 32;
        $a &= 0xffffffff;
        $a += (tmp << 8) - (tmp << 5) + tmp;
        tmp = $a >> 16;
        $a &= 0xffff;
        $a += (tmp << 4) - tmp;
        tmp = $a >> 16;
        $a &= 0xffff;
        $a += (tmp << 4) - tmp;
        if $a >= BASE as z_off64_t {
            $a -= BASE as z_off64_t;
        }
    };
}
#[cfg(not(feature = "no_divide"))]
macro_rules! MOD {
    ($a:ident) => {
        $a %= BASE;
    };
}
#[cfg(not(feature = "no_divide"))]
macro_rules! MOD28 {
    ($a:ident) => {
        $a %= BASE;
    };
}
#[cfg(not(feature = "no_divide"))]
macro_rules! MOD63 {
    ($a:ident) => {
        $a %= BASE as z_off64_t;
    };
}

#[repr(align(16))]
struct aligned_16<T>(T);
#[repr(align(32))]
struct aligned_32<T>(T);

/* ========================================================================= */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn adler32_serial(mut adler: uLong, mut buf: *const Bytef, mut len: uInt) -> uLong {

    let mut sum2: uLong;
    let mut n: c_uint;

    /* split Adler-32 into component sums */
    sum2 = (adler >> 16) & 0xffff;
    adler &= 0xffff;

    /* in case user likes doing a byte at a time, keep it fast */
    if len == 1 {
        adler += *buf as uLong;
        if adler >= BASE {
            adler -= BASE;
        }
        sum2 += adler;
        if sum2 >= BASE {
            sum2 -= BASE;
        }
        return adler | (sum2 << 16);
    }

    /* initial Adler-32 value (deferred check for len == 1 speed) */
    if buf.is_null() {
        return 1;
    }

    /* in case short lengths are provided, keep it somewhat fast */
    if len < 16 {
        while len != 0 {
            len -= 1;
            adler += *buf as uLong;
            buf = buf.add(1);
            sum2 += adler;
        }
        if adler >= BASE {
            adler -= BASE;
        }
        MOD28!(sum2);           /* only added so many BASE's */
        return adler | (sum2 << 16);
    }

    /* do length NMAX blocks -- requires just one modulo operation */
    while len >= NMAX {
        len -= NMAX;
        n = NMAX / 16;          /* NMAX is divisible by 16 */
        loop {
            DO16!(buf, adler, sum2); /* 16 sums unrolled */
            buf = buf.add(16);
            n -= 1;
            if n == 0 {
                break;
            }
        }
        MOD!(adler);
        MOD!(sum2);
    }

    /* do remaining bytes (less than NMAX, still just one modulo) */
    if len != 0 {               /* avoid modulos if none remaining */
        while len >= 16 {
            len -= 16;
            DO16!(buf, adler, sum2);
            buf = buf.add(16);
        }
        while len != 0 {
            len -= 1;
            adler += *buf as uLong;
            buf = buf.add(1);
            sum2 += adler;
        }
        MOD!(adler);
        MOD!(sum2);
    }

    /* return recombined sums */
    adler | (sum2 << 16)
}

/* ========================================================================= */
#[unsafe(no_mangle)]
#[target_feature(enable = "ssse3")]
pub unsafe extern "C" fn adler32_vec(mut adler: uLong, mut buf: *const Bytef, mut len: uInt) -> uLong {

    let mut sum2: uLong;

    /* split Adler-32 into component sums */
    sum2 = (adler >> 16) & 0xffff;
    adler &= 0xffff;

    /* in case user likes doing a byte at a time, keep it fast */
    if UNLIKELY(len == 1) {
        adler += *buf as uLong;
        if adler >= BASE {
            adler -= BASE;
        }
        sum2 += adler;
        if sum2 >= BASE {
            sum2 -= BASE;
        }
        return adler | (sum2 << 16);
    }

    /* initial Adler-32 value (deferred check for len == 1 speed) */
    if UNLIKELY(buf.is_null()) {
        return 1;
    }

    /* in case short lengths are provided, keep it somewhat fast */
    if UNLIKELY(len < 16) {
        while len != 0 {
            len -= 1;
            adler += *buf as uLong;
            buf = buf.add(1);
            sum2 += adler;
        }
        if adler >= BASE {
            adler -= BASE;
        }
        MOD28!(sum2);           /* only added so many BASE's */
        return adler | (sum2 << 16);
    }

    let (mut s1, mut s2): (aligned_16<[u32; 4]>, aligned_16<[u32; 4]>) = (aligned_16([0; 4]), aligned_16([0; 4]));
    s1.0[3] = adler as u32;
    s2.0[3] = sum2 as u32;
    let dot1: aligned_16<[i8; 16]> = aligned_16([1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]);
    let dot1v: __m128i = _mm_load_si128(dot1.0.as_ptr() as *const __m128i);
    let dot2: aligned_16<[i8; 16]> = aligned_16([16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
    let dot2v: __m128i = _mm_load_si128(dot2.0.as_ptr() as *const __m128i);
    let dot3: aligned_16<[i16; 8]> = aligned_16([1, 1, 1, 1, 1, 1, 1, 1]);
    let dot3v: __m128i = _mm_load_si128(dot3.0.as_ptr() as *const __m128i);
    // We will need to multiply by
    //let shift: aligned_16<[i8; 4]> = aligned_16([0, 0, 0, 4]); //[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4];
    let shift: aligned_16<[i8; 16]> = aligned_16([4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    let shiftv: __m128i = _mm_load_si128(shift.0.as_ptr() as *const __m128i);
    while len >= 16 {
        //println!("Starting iteration with length {}", len);
        let mut vs1: __m128i = _mm_load_si128(s1.0.as_ptr() as *const __m128i);
        let mut vs2: __m128i = _mm_load_si128(s2.0.as_ptr() as *const __m128i);
        let mut vs1_0: __m128i = vs1;
        let mut k: c_int = if len < NMAX_VEC { len as c_int } else { NMAX_VEC as c_int };
        k -= k % 16;
        len -= k as uInt;
        while k >= 16 {
            /*
               vs1 = adler + sum(c[i])
               vs2 = sum2 + 16 vs1 + sum( (16-i+1) c[i] )

               NOTE: 256-bit equivalents are:
                 _mm256_maddubs_epi16 <- operates on 32 bytes to 16 shorts
                 _mm256_madd_epi16    <- Sums 16 shorts to 8 int32_t.
               We could rewrite the below to use 256-bit instructions instead of 128-bit.
            */
            let vbuf: __m128i = _mm_loadu_si128(buf as *const __m128i);
            //println!("vbuf: {:?}", *(buf as *const [u8; 16]));
            buf = buf.add(16);
            k -= 16;
            let v_short_sum1: __m128i = _mm_maddubs_epi16(vbuf, dot1v); // multiply-add, resulting in 8 shorts.
            //{let mut test = aligned_16([0i16; 8]); _mm_store_si128(test.0.as_mut_ptr() as *mut __m128i, v_short_sum1); println!("v_short_sum1: {:?}", test.0);}
            let vsum1: __m128i = _mm_madd_epi16(v_short_sum1, dot3v);  // sum 8 shorts to 4 int32_t;
            //{let mut t2 = aligned_16([0u32; 4]); _mm_store_si128(t2.0.as_mut_ptr() as *mut __m128i, vsum1); println!("vsum1: {:?}", t2.0);}
            let v_short_sum2: __m128i = _mm_maddubs_epi16(vbuf, dot2v);
            //{let mut test = aligned_16([0i16; 8]); _mm_store_si128(test.0.as_mut_ptr() as *mut __m128i, v_short_sum2); println!("v_short_sum2: {:?}", test.0);}
            vs1 = _mm_add_epi32(vsum1, vs1);
            let mut vsum2: __m128i = _mm_madd_epi16(v_short_sum2, dot3v);
            //{let mut t2 = aligned_16([0u32; 4]); _mm_store_si128(t2.0.as_mut_ptr() as *mut __m128i, vsum2); println!("vsum2: {:?}", t2.0);}
            vs1_0 = _mm_sll_epi32(vs1_0, shiftv);
            //{let mut t2 = aligned_16([0u32; 4]); _mm_store_si128(t2.0.as_mut_ptr() as *mut __m128i, vs1_0); println!("16*vs1_0: {:?}", t2.0);}
            vsum2 = _mm_add_epi32(vsum2, vs2);
            vs2 = _mm_add_epi32(vsum2, vs1_0);
            vs1_0 = vs1;
        }
        // At this point, we have partial sums stored in vs1 and vs2.  There are AVX512 instructions that
        // would allow us to sum these quickly (VP4DPWSSD).  For now, just unpack and move on.
        let mut s1_unpack: aligned_16<[u32; 4]> = aligned_16([0; 4]);
        let mut s2_unpack: aligned_16<[u32; 4]> = aligned_16([0; 4]);
        _mm_store_si128(s1_unpack.0.as_mut_ptr() as *mut __m128i, vs1);
        //{let mut t2 = aligned_16([0u32; 4]); _mm_store_si128(t2.0.as_mut_ptr() as *mut __m128i, vs1); println!("vs1: {:?}", t2.0);}
        _mm_store_si128(s2_unpack.0.as_mut_ptr() as *mut __m128i, vs2);
        adler = s1_unpack.0.iter().map(|&s| s as uLong % BASE).sum();
        MOD!(adler);
        s1.0[3] = adler as u32;
        sum2 = s2_unpack.0.iter().map(|&s| s as uLong % BASE).sum();
        MOD!(sum2);
        s2.0[3] = sum2 as u32;
    }

    while len != 0 {
        len -= 1;
        //println!("Handling tail end.");
        adler += *buf as uLong;
        buf = buf.add(1);
        sum2 += adler;
    }
    MOD!(adler);
    MOD!(sum2);

    /* return recombined sums */
    adler | (sum2 << 16)
}

/* ========================================================================= */
#[unsafe(no_mangle)]
#[target_feature(enable = "avx2")]
pub unsafe extern "C" fn adler32_avx(mut adler: uLong, mut buf: *const Bytef, mut len: uInt) -> uLong {

    let mut sum2: uLong;

    /* split Adler-32 into component sums */
    sum2 = (adler >> 16) & 0xffff;
    adler &= 0xffff;

    /* in case user likes doing a byte at a time, keep it fast */
    if UNLIKELY(len == 1) {
        adler += *buf as uLong;
        if adler >= BASE {
            adler -= BASE;
        }
        sum2 += adler;
        if sum2 >= BASE {
            sum2 -= BASE;
        }
        return adler | (sum2 << 16);
    }

    /* initial Adler-32 value (deferred check for len == 1 speed) */
    if UNLIKELY(buf.is_null()) {
        return 1;
    }

    /* in case short lengths are provided, keep it somewhat fast */
    if UNLIKELY(len < 32) {
        while len != 0 {
            len -= 1;
            adler += *buf as uLong;
            buf = buf.add(1);
            sum2 += adler;
        }
        if adler >= BASE {
            adler -= BASE;
        }
        MOD28!(sum2);           /* only added so many BASE's */
        return adler | (sum2 << 16);
    }

    let (mut s1, mut s2): (aligned_32<[u32; 8]>, aligned_32<[u32; 8]>) = (aligned_32([0; 8]), aligned_32([0; 8]));
    s1.0[7] = adler as u32; // TODO: would a masked load be faster?
    s2.0[7] = sum2 as u32;
    let dot1: aligned_32<[i8; 32]> = aligned_32([1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]);
    let dot1v: __m256i = _mm256_load_si256(dot1.0.as_ptr() as *const __m256i);
    let dot2: aligned_32<[i8; 32]> = aligned_32([32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17, 16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
    let dot2v: __m256i = _mm256_load_si256(dot2.0.as_ptr() as *const __m256i);
    let dot3: aligned_32<[i16; 16]> = aligned_32([1, 1, 1, 1, 1, 1, 1, 1,  1, 1, 1, 1, 1, 1, 1, 1]);
    let dot3v: __m256i = _mm256_load_si256(dot3.0.as_ptr() as *const __m256i);
    // We will need to multiply by
    let shift: aligned_16<[i8; 16]> = aligned_16([5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    let shiftv: __m128i = _mm_load_si128(shift.0.as_ptr() as *const __m128i);
    while len >= 32 {
        //println!("Starting iteration with length {}", len);
        let mut vs1: __m256i = _mm256_load_si256(s1.0.as_ptr() as *const __m256i);
        let mut vs2: __m256i = _mm256_load_si256(s2.0.as_ptr() as *const __m256i);
        let mut vs1_0: __m256i = vs1;
        let mut k: c_int = if len < NMAX_VEC { len as c_int } else { NMAX_VEC as c_int };
        k -= k % 32;
        len -= k as uInt;
        while k >= 32 {
            /*
               vs1 = adler + sum(c[i])
               vs2 = sum2 + 16 vs1 + sum( (16-i+1) c[i] )
            */
            let vbuf: __m256i = _mm256_loadu_si256(buf as *const __m256i);
            //println!("vbuf: {:?}", *(buf as *const [u8; 16]));
            buf = buf.add(32);
            k -= 32;
            let v_short_sum1: __m256i = _mm256_maddubs_epi16(vbuf, dot1v); // multiply-add, resulting in 8 shorts.
            //{let mut test = aligned_16([0i16; 8]); _mm_store_si128(test.0.as_mut_ptr() as *mut __m128i, v_short_sum1); println!("v_short_sum1: {:?}", test.0);}
            let vsum1: __m256i = _mm256_madd_epi16(v_short_sum1, dot3v);  // sum 8 shorts to 4 int32_t;
            //{let mut t2 = aligned_16([0u32; 4]); _mm_store_si128(t2.0.as_mut_ptr() as *mut __m128i, vsum1); println!("vsum1: {:?}", t2.0);}
            let v_short_sum2: __m256i = _mm256_maddubs_epi16(vbuf, dot2v);
            //{let mut test = aligned_16([0i16; 8]); _mm_store_si128(test.0.as_mut_ptr() as *mut __m128i, v_short_sum2); println!("v_short_sum2: {:?}", test.0);}
            vs1 = _mm256_add_epi32(vsum1, vs1);
            let mut vsum2: __m256i = _mm256_madd_epi16(v_short_sum2, dot3v);
            //{let mut t2 = aligned_16([0u32; 4]); _mm_store_si128(t2.0.as_mut_ptr() as *mut __m128i, vsum2); println!("vsum2: {:?}", t2.0);}
            vs1_0 = _mm256_sll_epi32(vs1_0, shiftv);
            //{let mut t2 = aligned_16([0u32; 4]); _mm_store_si128(t2.0.as_mut_ptr() as *mut __m128i, vs1_0); println!("16*vs1_0: {:?}", t2.0);}
            vsum2 = _mm256_add_epi32(vsum2, vs2);
            vs2 = _mm256_add_epi32(vsum2, vs1_0);
            vs1_0 = vs1;
        }
        // At this point, we have partial sums stored in vs1 and vs2.  There are AVX512 instructions that
        // would allow us to sum these quickly (VP4DPWSSD).  For now, just unpack and move on.
        let mut s1_unpack: aligned_32<[u32; 8]> = aligned_32([0; 8]);
        let mut s2_unpack: aligned_32<[u32; 8]> = aligned_32([0; 8]);
        _mm256_store_si256(s1_unpack.0.as_mut_ptr() as *mut __m256i, vs1);
        //{let mut t2 = aligned_16([0u32; 4]); _mm_store_si128(t2.0.as_mut_ptr() as *mut __m128i, vs1); println!("vs1: {:?}", t2.0);}
        _mm256_store_si256(s2_unpack.0.as_mut_ptr() as *mut __m256i, vs2);
        adler = s1_unpack.0.iter().map(|&s| s as uLong % BASE).sum();
        MOD!(adler);
        s1.0[7] = adler as u32;
        sum2 = s2_unpack.0.iter().map(|&s| s as uLong % BASE).sum();
        MOD!(sum2);
        s2.0[7] = sum2 as u32;
    }

    while len != 0 {
        len -= 1;
        //println!("Handling tail end.");
        adler += *buf as uLong;
        buf = buf.add(1);
        sum2 += adler;
    }
    MOD!(adler);
    MOD!(sum2);

    /* return recombined sums */
    adler | (sum2 << 16)
}

unsafe fn adler32_impl(adler: uLong, buf: *const Bytef, len: uInt) -> uLong {
    if is_x86_feature_detected!("avx2") {
        //println!("Using AVX2 version");
        return adler32_avx(adler, buf, len);
    }
    if is_x86_feature_detected!("sse4.2") {
        //println!("Using SSE4.2 version");
        return adler32_vec(adler, buf, len);
    }
    //println!("Using default version");
    adler32_serial(adler, buf, len)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn adler32(adler: uLong, buf: *const Bytef, len: uInt) -> uLong {
    adler32_impl(adler, buf, len)
}

/* ========================================================================= */
unsafe fn adler32_combine_(adler1: uLong, adler2: uLong, mut len2: z_off64_t) -> uLong {
    let mut sum1: uLong;
    let mut sum2: uLong;
    let rem: uLong;

    /* for negative len, return invalid adler32 as a clue for debugging */
    if len2 < 0 {
        return 0xffffffff;
    }

    /* the derivation of this formula is left as an exercise for the reader */
    MOD63!(len2);               /* assumes len2 >= 0 */
    rem = len2 as uLong;
    sum1 = adler1 & 0xffff;
    sum2 = rem * sum1;
    MOD!(sum2);
    sum1 += (adler2 & 0xffff) + BASE - 1;
    sum2 += ((adler1 >> 16) & 0xffff) + ((adler2 >> 16) & 0xffff) + BASE - rem;
    if sum1 >= BASE {
        sum1 -= BASE;
    }
    if sum1 >= BASE {
        sum1 -= BASE;
    }
    if sum2 >= (BASE << 1) {
        sum2 -= BASE << 1;
    }
    if sum2 >= BASE {
        sum2 -= BASE;
    }
    sum1 | (sum2 << 16)
}

/* ========================================================================= */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn adler32_combine(adler1: uLong, adler2: uLong, len2: z_off_t) -> uLong {
    adler32_combine_(adler1, adler2, len2 as z_off64_t)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn adler32_combine64(adler1: uLong, adler2: uLong, len2: z_off64_t) -> uLong {
    adler32_combine_(adler1, adler2, len2)
}
