/* adler32_avx2.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011 Mark Adler
 * Authors:
 *   Brian Bockelman <bockelman@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_p::*;
use crate::zbuild::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ffi::{c_int, c_uchar};

/* 32 bit horizontal sum, adapted from Agner Fog's vector library. */
#[inline]
#[target_feature(enable = "avx2")]
fn hsum(x: __m256i) -> u32 {
    let sum1: __m128i = _mm_add_epi32(_mm256_extracti128_si256(x, 1),
                                      _mm256_castsi256_si128(x));
    let sum2: __m128i = _mm_add_epi32(sum1, _mm_unpackhi_epi64(sum1, sum1));
    let sum3: __m128i = _mm_add_epi32(sum2, _mm_shuffle_epi32(sum2, 1));
    _mm_cvtsi128_si32(sum3) as u32
}

#[inline]
#[target_feature(enable = "avx2")]
fn partial_hsum(x: __m256i) -> u32 {
    /* We need a permutation vector to extract every other integer. The
     * rest are going to be zeros */
    let perm_vec: __m256i = _mm256_setr_epi32(0, 2, 4, 6, 1, 1, 1, 1);
    let non_zero: __m256i = _mm256_permutevar8x32_epi32(x, perm_vec);
    let non_zero_sse: __m128i = _mm256_castsi256_si128(non_zero);
    let sum2: __m128i = _mm_add_epi32(non_zero_sse, _mm_unpackhi_epi64(non_zero_sse, non_zero_sse));
    let sum3: __m128i = _mm_add_epi32(sum2, _mm_shuffle_epi32(sum2, 1));
    _mm_cvtsi128_si32(sum3) as u32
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

    let mut vs1: __m256i = _mm256_zextsi128_si256(_mm_cvtsi32_si128(adler as i32));
    let mut vs2: __m256i = _mm256_zextsi128_si256(_mm_cvtsi32_si128(sum2 as i32));

    let dot2v: __m256i = _mm256_setr_epi8(32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17, 16, 15,
                                          14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1);
    let dot3v: __m256i = _mm256_set1_epi16(1);
    let zero: __m256i = _mm256_setzero_si256();

    while len >= 32 {
        let mut vs1_0: __m256i = vs1;
        let mut vs3: __m256i = _mm256_setzero_si256();

        let mut k: c_int = if len < NMAX as usize { len as c_int } else { NMAX as c_int };
        k -= k % 32;
        len -= k as usize;

        while k >= 32 {
            /*
               vs1 = adler + sum(c[i])
               vs2 = sum2 + 32 vs1 + sum( (32-i+1) c[i] )
            */
            let vbuf: __m256i = _mm256_loadu_si256(buf as *const __m256i);
            buf = buf.add(32);
            k -= 32;

            let vs1_sad: __m256i = _mm256_sad_epu8(vbuf, zero); // Sum of abs diff, resulting in 2 x int32's
            vs1 = _mm256_add_epi32(vs1, vs1_sad);
            vs3 = _mm256_add_epi32(vs3, vs1_0);
            let v_short_sum2: __m256i = _mm256_maddubs_epi16(vbuf, dot2v); // sum 32 uint8s to 16 shorts
            let vsum2: __m256i = _mm256_madd_epi16(v_short_sum2, dot3v); // sum 16 shorts to 8 uint32s
            vs2 = _mm256_add_epi32(vsum2, vs2);
            vs1_0 = vs1;
        }

        /* Defer the multiplication with 32 to outside of the loop */
        vs3 = _mm256_slli_epi32(vs3, 5);
        vs2 = _mm256_add_epi32(vs2, vs3);

        /* The compiler is generating the following sequence for this integer modulus
        * when done the scalar way, in GPRs:

        adler = (s1_unpack[0] % BASE) + (s1_unpack[1] % BASE) + (s1_unpack[2] % BASE) + (s1_unpack[3] % BASE) +
                (s1_unpack[4] % BASE) + (s1_unpack[5] % BASE) + (s1_unpack[6] % BASE) + (s1_unpack[7] % BASE);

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

        We can, however, and do a relatively cheap sequence for horizontal sums.
        Then, we simply do the integer modulus on the resulting 64 bit GPR, on a scalar value. It was
        previously thought that casting to 64 bit precision was needed prior to the horizontal sum, but
        that is simply not the case, as NMAX is defined as the maximum number of scalar sums that can be
        performed on the maximum possible inputs before overflow
        */

        /* In AVX2-land, this trip through GPRs will probably be unvoidable, as there's no cheap and easy
         * conversion from 64 bit integer to 32 bit (needed for the inexpensive modulus with a constant).
         * This casting to 32 bit is cheap through GPRs (just register aliasing). See above for exactly
         * what the compiler is doing to avoid integer divisions. */
        adler = partial_hsum(vs1) % BASE;
        sum2 = hsum(vs2) % BASE;

        vs1 = _mm256_zextsi128_si256(_mm_cvtsi32_si128(adler as i32));
        vs2 = _mm256_zextsi128_si256(_mm_cvtsi32_si128(sum2 as i32));
    }

    /* Process tail (len < 16).  */
    adler32_len_16(adler, buf, len, sum2)
}
