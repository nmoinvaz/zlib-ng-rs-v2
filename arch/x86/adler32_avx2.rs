/* adler32_avx2.rs -- compute the Adler-32 checksum of a data stream
 * Copyright (C) 1995-2011 Mark Adler
 * Copyright (C) 2022 Adam Stylinski
 * Authors:
 *   Brian Bockelman <bockelman@gmail.com>
 *   Adam Stylinski <kungfujesus06@gmail.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32_avx2_p::*;
use crate::adler32_p::*;
use crate::arch_functions::{adler32_copy_sse42, adler32_ssse3};
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

#[inline]
#[target_feature(enable = "avx2,bmi1,bmi2")]
unsafe fn adler32_copy_impl<const COPY: bool>(mut adler: u32, mut dst: *mut u8, mut src: *const u8, mut len: usize) -> u32 {
    let (mut adler0, mut adler1): (u32, u32);
    adler1 = (adler >> 16) & 0xffff;
    adler0 = adler & 0xffff;

    loop {
        if len < 16 {
            return adler32_copy_tail::<15, COPY>(adler0, dst, src, len, adler1, true);
        } else if len < 32 {
            /* LLVM 17+ omits vzeroupper here: https://github.com/llvm/llvm-project/issues/251253 */
            _mm256_zeroupper();
            if COPY {
                return adler32_copy_sse42(adler, dst, src, len);
            } else {
                return adler32_ssse3(adler, src, len);
            }
        }

        let (mut vs1, mut vs2, mut vs2_0): (__m256i, __m256i, __m256i);

        let dot2v: __m256i = _mm256_setr_epi8(64, 63, 62, 61, 60, 59, 58, 57, 56, 55, 54, 53, 52, 51, 50, 49, 48, 47,
                                              46, 45, 44, 43, 42, 41, 40, 39, 38, 37, 36, 35, 34, 33);
        let dot2v_0: __m256i = _mm256_setr_epi8(32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17, 16, 15,
                                                14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1);
        let dot3v: __m256i = _mm256_set1_epi16(1);

        while len >= 32 {
            vs1 = _mm256_setzero_si256();
            vs2 = _mm256_setzero_si256();
            let mut vs1_0: __m256i = vs1;
            let mut vs3: __m256i = _mm256_setzero_si256();
            vs2_0 = vs3;

            let mut k: usize = ALIGN_DOWN!(MIN!(len, NMAX as usize), 32);
            len -= k;
            /* The sums start at zero and the incoming s1 enters s2 here, so the vector work does not wait on the
             * previous call's checksum */
            adler1 += k as u32 * adler0;

            while k >= 64 {
                let vbuf: __m256i = _mm256_loadu_si256(src as *const __m256i);
                let vbuf_0: __m256i = _mm256_loadu_si256(src.add(32) as *const __m256i);
                src = src.add(64);
                k -= 64;

                let vs1_sad: __m256i = _mm256_sad_epu8(vbuf, _mm256_setzero_si256());
                let vs1_sad2: __m256i = _mm256_sad_epu8(vbuf_0, _mm256_setzero_si256());

                if COPY {
                    _mm256_storeu_si256(dst as *mut __m256i, vbuf);
                    _mm256_storeu_si256(dst.add(32) as *mut __m256i, vbuf_0);
                    dst = dst.add(64);
                }

                vs1 = _mm256_add_epi32(vs1, vs1_sad);
                vs3 = _mm256_add_epi32(vs3, vs1_0);
                let v_short_sum2: __m256i = _mm256_maddubs_epi16(vbuf, dot2v); // sum 32 uint8s to 16 shorts
                let v_short_sum2_0: __m256i = _mm256_maddubs_epi16(vbuf_0, dot2v_0); // sum 32 uint8s to 16 shorts
                let vsum2: __m256i = _mm256_madd_epi16(v_short_sum2, dot3v); // sum 16 shorts to 8 uint32s
                let vsum2_0: __m256i = _mm256_madd_epi16(v_short_sum2_0, dot3v); // sum 16 shorts to 8 uint32s
                vs1 = _mm256_add_epi32(vs1_sad2, vs1);
                vs2 = _mm256_add_epi32(vsum2, vs2);
                vs2_0 = _mm256_add_epi32(vsum2_0, vs2_0);
                vs1_0 = vs1;
            }

            vs2 = _mm256_add_epi32(vs2_0, vs2);
            vs3 = _mm256_slli_epi32(vs3, 6);
            vs2 = _mm256_add_epi32(vs3, vs2);
            vs3 = _mm256_setzero_si256();

            while k >= 32 {
                /*
                   vs1 = adler + sum(c[i])
                   vs2 = sum2 + 32 vs1 + sum( (32-i+1) c[i] )
                */
                let vbuf: __m256i = _mm256_loadu_si256(src as *const __m256i);
                src = src.add(32);
                k -= 32;

                let vs1_sad: __m256i = _mm256_sad_epu8(vbuf, _mm256_setzero_si256()); // Sum of abs diff, resulting in 2 x int32's

                if COPY {
                    _mm256_storeu_si256(dst as *mut __m256i, vbuf);
                    dst = dst.add(32);
                }

                vs1 = _mm256_add_epi32(vs1, vs1_sad);
                vs3 = _mm256_add_epi32(vs3, vs1_0);
                let v_short_sum2: __m256i = _mm256_maddubs_epi16(vbuf, dot2v_0); // sum 32 uint8s to 16 shorts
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

            We can, however, do a relatively cheap sequence for horizontal sums.
            Then, we simply do the integer modulus on the resulting 64 bit GPR, on a scalar value. It was
            previously thought that casting to 64 bit precision was needed prior to the horizontal sum, but
            that is simply not the case, as NMAX is defined as the maximum number of scalar sums that can be
            performed on the maximum possible inputs before overflow
            */

            /* In AVX2-land, this trip through GPRs will probably be unavoidable, as there's no cheap and easy
             * conversion from 64 bit integer to 32 bit (needed for the inexpensive modulus with a constant).
             * This casting to 32 bit is cheap through GPRs (just register aliasing). See above for exactly
             * what the compiler is doing to avoid integer divisions. */
            adler0 = (adler0 + partial_hsum256(vs1)) % BASE;
            adler1 = (adler1 + hsum256(vs2)) % BASE;
        }

        adler = adler0 | (adler1 << 16);

        if len == 0 {
            return adler;
        }
    }
}

#[target_feature(enable = "avx2,bmi1,bmi2")]
pub unsafe fn adler32_avx2(adler: u32, src: *const u8, len: usize) -> u32 {
    adler32_copy_impl::<false>(adler, core::ptr::null_mut(), src, len)
}

#[target_feature(enable = "avx2,bmi1,bmi2")]
pub unsafe fn adler32_copy_avx2(adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    adler32_copy_impl::<true>(adler, dst, src, len)
}
