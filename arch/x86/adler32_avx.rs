/* adler32.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011 Mark Adler
 * Authors:
 *   Brian Bockelman <bockelman@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_p::*;
use crate::zutil::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_int, c_uchar};

/* 64 bit horizontal sum, adapted from Agner Fog's
 * vector library. */
#[inline]
#[target_feature(enable = "avx2")]
fn hsum(x: __m256i) -> u64 {
    let sum1: __m256i = _mm256_shuffle_epi32(x, 0x0E);
    let sum2: __m256i = _mm256_add_epi64(x, sum1);
    let sum3: __m128i = _mm256_extracti128_si256(sum2, 1);
    _mm_cvtsi128_si64(_mm_add_epi64(_mm256_castsi256_si128(sum2), sum3)) as u64
}

#[target_feature(enable = "avx2")]
pub unsafe fn adler32_avx2(mut adler: u32, mut buf: *const c_uchar, mut len: usize) -> u32 {
    let mut sum2: u32;

     /* split Adler-32 into component sums */
    sum2 = (adler >> 16) & 0xffff;
    adler &= 0xffff;

    /* in case user likes doing a byte at a time, keep it fast */
    if UNLIKELY(len == 1) {
        return adler32_len_1(adler, buf, sum2);
    }

    /* initial Adler-32 value (deferred check for len == 1 speed) */
    if UNLIKELY(buf.is_null()) {
        return 1;
    }

    /* in case short lengths are provided, keep it somewhat fast */
    if UNLIKELY(len < 16) {
        return adler32_len_16(adler, buf, len, sum2);
    }

    /* If we could shift over 128 bit lanes, a broadcast + shift would be better */
    let sMask: __m256i = _mm256_setr_epi32(0, 0, 0, 0, 0, 0, 0, -1);
    let mut vs1: __m256i = _mm256_set1_epi32(adler as i32);
    let mut vs2: __m256i = _mm256_set1_epi32(sum2 as i32);
    vs1 = _mm256_and_si256(vs1, sMask);
    vs2 = _mm256_and_si256(vs2, sMask);

    let dot1v: __m256i = _mm256_set1_epi8(1);
    let dot2v: __m256i = _mm256_setr_epi8(32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22,
                                          21, 20, 19, 18, 17, 16, 15, 14, 13, 12, 11,
                                          10, 9, 8, 7, 6, 5, 4, 3, 2, 1);
    let dot3v: __m256i = _mm256_set1_epi16(1);

    while len >= 32 {
        let mut vs1_0: __m256i = vs1;

        let mut k: c_int = if len < NMAX as usize { len as c_int } else { NMAX as c_int };
        k -= k % 32;
        len -= k as usize;

        while k >= 32 {
            /*
               vs1 = adler + sum(c[i])
               vs2 = sum2 + 16 vs1 + sum( (16-i+1) c[i] )
            */
            let vbuf: __m256i = _mm256_loadu_si256(buf as *const __m256i);
            buf = buf.add(32);
            k -= 32;

            let v_short_sum1: __m256i = _mm256_maddubs_epi16(vbuf, dot1v); // multiply-add, resulting in 8 shorts.
            let vsum1: __m256i = _mm256_madd_epi16(v_short_sum1, dot3v);   // sum 8 shorts to 4 int32_t;
            let v_short_sum2: __m256i = _mm256_maddubs_epi16(vbuf, dot2v);
            vs1 = _mm256_add_epi32(vsum1, vs1);
            let mut vsum2: __m256i = _mm256_madd_epi16(v_short_sum2, dot3v);
            vs1_0 = _mm256_slli_epi32(vs1_0, 5);
            vsum2 = _mm256_add_epi32(vsum2, vs2);
            vs2 = _mm256_add_epi32(vsum2, vs1_0);
            vs1_0 = vs1;
        }

        /* The compiler is generating the following sequence for this integer modulus
        * when done the scalar way, in GPRs:
            mov    $0x80078071,%edi // move magic constant into 32 bit register %edi
            ...
            vmovd  %xmm1,%esi // move vector lane 0 to 32 bit register %esi
            mov    %rsi,%rax  // zero-extend this value to 64 bit precision in %rax
            imul   %rdi,%rsi // do a signed multiplication with magic constant and vector element
            shr    $0x2f,%rsi // shift right by 47
            imul   $0xfff1,%esi,%esi // do a signed multiplication with value truncated to 32 bits with 0xfff1
            sub    %esi,%eax // subtract lower 32 bits of original vector value from modified one above
            ...
            // repeats for each element with vpextract instructions

            This is tricky with AVX2 for a number of reasons:
                1.) There's no 64 bit multiplication instruction, but there is a sequence to get there
                2.) There's ways to extend vectors to 64 bit precision, but no simple way to truncate
                    back down to 32 bit precision later (there is in AVX512)
                3.) Full width integer multiplications aren't cheap
            */

            // At this point, we have partial sums stored in vs1 and vs2.  There are AVX512 instructions that
            // would allow us to sum these quickly (VP4DPWSSD).  For now, just unpack and move on.
            /*uint32_t ALIGNED_(32) s1_unpack[8];
            uint32_t ALIGNED_(32) s2_unpack[8];

            _mm256_store_si256((__m256i*)s1_unpack, vs1);
            _mm256_store_si256((__m256i*)s2_unpack, vs2);


            adler = (s1_unpack[0] % BASE) + (s1_unpack[1] % BASE) + (s1_unpack[2] % BASE) + (s1_unpack[3] % BASE) +
                    (s1_unpack[4] % BASE) + (s1_unpack[5] % BASE) + (s1_unpack[6] % BASE) + (s1_unpack[7] % BASE);*/

            /* Will translate to nops */
            let s1lo: __m128i = _mm256_castsi256_si128(vs1);
            let s2lo: __m128i = _mm256_castsi256_si128(vs2);

            let s1hi: __m128i = _mm256_extracti128_si256(vs1, 1);
            let s2hi: __m128i = _mm256_extracti128_si256(vs2, 1);

            /* Convert up to 64 bit precision to prevent overflow */
            let s1lo256: __m256i = _mm256_cvtepi32_epi64(s1lo);
            let s1hi256: __m256i = _mm256_cvtepi32_epi64(s1hi);
            let s2lo256: __m256i = _mm256_cvtepi32_epi64(s2lo);
            let s2hi256: __m256i = _mm256_cvtepi32_epi64(s2hi);

            /* sum vectors in existing lanes */
            let s1Sum: __m256i = _mm256_add_epi64(s1lo256, s1hi256);
            let s2Sum: __m256i = _mm256_add_epi64(s2lo256, s2hi256);

            /* In AVX2-land, this trip through GPRs will probably
             * be unvoidable, as there's no cheap and easy conversion
             * from 64 bit integer to 32 bit. This casting to 32 bit
             * is cheap through GPRs (just register aliasing), and safe,
             * as our base is significantly smaller than UINT32_MAX */
            adler = (hsum(s1Sum) % BASE as u64) as u32;
            sum2 = (hsum(s2Sum) % BASE as u64) as u32;

            vs1 = _mm256_set1_epi32(adler as i32);
            vs1 = _mm256_and_si256(vs1, sMask);

            vs2 = _mm256_set1_epi32(sum2 as i32);
            vs2 = _mm256_and_si256(vs2, sMask);
    }

    /* Process tail (len < 16).  */
    adler32_len_16(adler, buf, len, sum2)
}
