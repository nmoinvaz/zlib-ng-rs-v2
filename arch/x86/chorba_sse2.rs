use crate::arch_functions::crc32_braid_internal;
#[cfg(not(feature = "without_chorba"))]
use crate::arch_functions::crc32_chorba_118960_nondestructive;
#[cfg(not(feature = "without_chorba"))]
use crate::crc32::CHORBA_LARGE_THRESHOLD;
use crate::crc32::CHORBA_SMALL_THRESHOLD_64BIT;
#[cfg(not(feature = "without_chorba"))]
use crate::crc32_braid_p::z_word_t;
use crate::crc32_braid_tbl::crc_table;
#[cfg(target_arch = "x86")]
use crate::x86_intrins::*;
#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::ptr::copy_nonoverlapping;

#[repr(align(16))]
struct aligned16<T>(T);

macro_rules! READ_NEXT {
    ($in:expr, $off:ident, $a:ident, $b:ident) => {
        $a = _mm_load_si128($in.add($off / size_of::<u64>()) as *const __m128i);
        $b = _mm_load_si128($in.add($off / size_of::<u64>() + 2) as *const __m128i);
    };
}

macro_rules! NEXT_ROUND {
    ($invec:ident, $a:ident, $b:ident, $c:ident, $d:ident) => {
        $a = _mm_xor_si128(_mm_slli_epi64($invec, 17), _mm_slli_epi64($invec, 55));
        $b = _mm_xor_si128(_mm_xor_si128(_mm_srli_epi64($invec, 47), _mm_srli_epi64($invec, 9)), _mm_slli_epi64($invec, 19));
        $c = _mm_xor_si128(_mm_srli_epi64($invec, 45), _mm_slli_epi64($invec, 44));
        $d = _mm_srli_epi64($invec, 20);
    };
}

#[target_feature(enable = "sse2")]
pub unsafe fn chorba_small_nondestructive_sse2(mut crc: u32, buf: *const u64, len: usize) -> u32 {
    let input: *const u64 = buf;
    let r#final = &mut aligned16([0 as u64; 9]).0;
    let mut next1: u64 = crc as u64;
    crc = 0;
    let mut next2: u64 = 0;
    let mut next3: u64 = 0;
    let mut next4: u64 = 0;
    let mut next5: u64 = 0;

    let mut next12: __m128i = _mm_cvtsi64_si128(next1 as i64);
    let mut next34: __m128i = _mm_setzero_si128();
    let mut next56: __m128i = _mm_setzero_si128();
    let (mut ab1, mut ab2, mut ab3, mut ab4, mut cd1, mut cd2, mut cd3, mut cd4);

    let mut i: usize = 0;

    /* This is weird, doing for vs while drops 10% off the exec time */
    while (i + 256 + 40 + 32 + 32) < len {
        let (mut in1in2, mut in3in4);

        /*
        uint64_t chorba1 = input[i / sizeof(uint64_t)];
        uint64_t chorba2 = input[i / sizeof(uint64_t) + 1];
        uint64_t chorba3 = input[i / sizeof(uint64_t) + 2];
        uint64_t chorba4 = input[i / sizeof(uint64_t) + 3];
        uint64_t chorba5 = input[i / sizeof(uint64_t) + 4];
        uint64_t chorba6 = input[i / sizeof(uint64_t) + 5];
        uint64_t chorba7 = input[i / sizeof(uint64_t) + 6];
        uint64_t chorba8 = input[i / sizeof(uint64_t) + 7];
        */

        let inputPtr: *const u64 = input.add(i / size_of::<u64>());
        let mut inputPtr128: *const __m128i = inputPtr as *const __m128i;
        let mut chorba12: __m128i = _mm_load_si128(inputPtr128);
        inputPtr128 = inputPtr128.add(1);
        let mut chorba34: __m128i = _mm_load_si128(inputPtr128);
        inputPtr128 = inputPtr128.add(1);
        let mut chorba56: __m128i = _mm_load_si128(inputPtr128);
        inputPtr128 = inputPtr128.add(1);
        let mut chorba78: __m128i = _mm_load_si128(inputPtr128);
        inputPtr128 = inputPtr128.add(1);

        chorba12 = _mm_xor_si128(chorba12, next12);
        chorba34 = _mm_xor_si128(chorba34, next34);
        chorba56 = _mm_xor_si128(chorba56, next56);
        chorba78 = _mm_xor_si128(chorba78, chorba12);
        let chorba45: __m128i = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(chorba34), _mm_castsi128_pd(chorba56), 1));
        let chorba23: __m128i = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(chorba12), _mm_castsi128_pd(chorba34), 1));
        /*
        chorba1 ^= next1;
        chorba2 ^= next2;
        chorba3 ^= next3;
        chorba4 ^= next4;
        chorba5 ^= next5;
        chorba7 ^= chorba1;
        chorba8 ^= chorba2;
        */
        i += 8 * 8;

        /* 0-3 */
        /*in1 = input[i / sizeof(uint64_t)];
        in2 = input[i / sizeof(uint64_t) + 1];*/
        READ_NEXT!(input, i, in1in2, in3in4);
        let chorba34xor: __m128i = _mm_xor_si128(chorba34, _mm_unpacklo_epi64(_mm_setzero_si128(), chorba12));
        in1in2 = _mm_xor_si128(in1in2, chorba34xor);
        /*
        in1 ^= chorba3;
        in2 ^= chorba4 ^ chorba1;
        */

        NEXT_ROUND!(in1in2, ab1, ab2, ab3, ab4);
        /*
        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = (in1 >> 20);

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = (in2 >> 20);

        */

        in3in4 = _mm_xor_si128(in3in4, ab1);
        /* _hopefully_ we don't get a huge domain switching penalty for this. This seems to be the best sequence */
        let chorba56xor: __m128i = _mm_xor_si128(chorba56, _mm_unpacklo_epi64(_mm_setzero_si128(), ab2));

        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(chorba56xor, chorba23));
        in3in4 = _mm_xor_si128(in3in4, chorba12);

        NEXT_ROUND!(in3in4, cd1, cd2, cd3, cd4);
        /*
        in3 = input[i / sizeof(uint64_t) + 2];
        in4 = input[i / sizeof(uint64_t) + 3];
        in3 ^= a1 ^ chorba5 ^ chorba2 ^ chorba1;
        in4 ^= b1 ^a2 ^ chorba6 ^ chorba3 ^ chorba2;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = (in3 >> 20);

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = (in4 >> 20);
        */

        let mut b2c2: __m128i = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab2), _mm_castsi128_pd(cd2), 1));
        let mut a4_: __m128i = _mm_unpacklo_epi64(_mm_setzero_si128(), ab4);
        a4_ = _mm_xor_si128(b2c2, a4_);
        next12 = _mm_xor_si128(ab3, a4_);
        next12 = _mm_xor_si128(next12, cd1);

        let mut d2_: __m128i = _mm_unpackhi_epi64(cd2, _mm_setzero_si128());
        let mut b4c4: __m128i = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab4), _mm_castsi128_pd(cd4), 1));

        /*out1 = a3 ^ b2 ^ c1;
        out2 = b3 ^ c2 ^ d1 ^ a4;*/
        next34 = _mm_xor_si128(cd3, _mm_xor_si128(b4c4, d2_));
        next56 = _mm_unpackhi_epi64(cd4, _mm_setzero_si128());

        //out3 = b4 ^ c3 ^ d2;
        //out4 = c4 ^ d3;

        //out5 = d4;

        /*
        next1 = out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;
        */

        i += 32;

        /* 4-7 */
        /*in1 = input[i / sizeof(uint64_t)];
        in2 = input[i / sizeof(uint64_t) + 1];*/
        READ_NEXT!(input, i, in1in2, in3in4);

        in1in2 = _mm_xor_si128(in1in2, next12);
        in1in2 = _mm_xor_si128(in1in2, chorba78);
        in1in2 = _mm_xor_si128(in1in2, chorba45);
        in1in2 = _mm_xor_si128(in1in2, chorba34);

        /*
        in1 ^= next1 ^ chorba7 ^ chorba4 ^ chorba3;
        in2 ^= next2 ^ chorba8 ^ chorba5 ^ chorba4;
        */

        /*
        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = (in1 >> 20);

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = (in2 >> 20);
        */

        NEXT_ROUND!(in1in2, ab1, ab2, ab3, ab4);

        /*
        in3 = input[i / sizeof(uint64_t) + 2];
        in4 = input[i / sizeof(uint64_t) + 3];

        in3 ^= next3 ^ a1 ^ chorba6 ^ chorba5;
        in4 ^= next4 ^ b1 ^ a2  ^ chorba7 ^ chorba6;
        */
        in3in4 = _mm_xor_si128(in3in4, next34);
        in3in4 = _mm_xor_si128(in3in4, ab1);
        in3in4 = _mm_xor_si128(in3in4, chorba56);
        let chorba67: __m128i = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(chorba56), _mm_castsi128_pd(chorba78), 1));
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(chorba67, _mm_unpacklo_epi64(_mm_setzero_si128(), ab2)));

        /*
        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = (in3 >> 20);

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = (in4 >> 20);
        */

        NEXT_ROUND!(in3in4, cd1, cd2, cd3, cd4);

        //*
        b2c2 = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab2), _mm_castsi128_pd(cd2), 1));
        a4_ = _mm_unpacklo_epi64(_mm_setzero_si128(), ab4);
        a4_ = _mm_xor_si128(b2c2, a4_);
        next12 = _mm_xor_si128(ab3, cd1);

        next12 = _mm_xor_si128(next12, a4_);
        next12 = _mm_xor_si128(next12, next56);
        b4c4 = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab4), _mm_castsi128_pd(cd4), 1));
        next34 = _mm_xor_si128(b4c4, cd3);
        d2_ = _mm_unpackhi_epi64(cd2, _mm_setzero_si128());
        next34 = _mm_xor_si128(next34, d2_);
        next56 = _mm_unpackhi_epi64(cd4, _mm_setzero_si128());
        //*/

        /*
        out1 = a3 ^ b2 ^ c1;
        out2 = b3 ^ c2 ^ d1 ^ a4;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;
        */

        i += 32;

        /* 8-11 */
        /*
        in1 = input[i / sizeof(uint64_t)];
        in2 = input[i / sizeof(uint64_t) + 1];
        in1 ^= next1 ^ chorba8 ^ chorba7 ^ chorba1;
        in2 ^= next2 ^ chorba8 ^ chorba2;
        */

        READ_NEXT!(input, i, in1in2, in3in4);

        let chorba80: __m128i = _mm_unpackhi_epi64(chorba78, _mm_setzero_si128());
        let next12_chorba12: __m128i = _mm_xor_si128(next12, chorba12);
        in1in2 = _mm_xor_si128(in1in2, chorba80);
        in1in2 = _mm_xor_si128(in1in2, chorba78);
        in1in2 = _mm_xor_si128(in1in2, next12_chorba12);

        NEXT_ROUND!(in1in2, ab1, ab2, ab3, ab4);

        /*
        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = (in1 >> 20);

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = (in2 >> 20);
        */

        /*in3 = input[i / sizeof(uint64_t) + 2];
        in4 = input[i / sizeof(uint64_t) + 3];*/
        in3in4 = _mm_xor_si128(next34, in3in4);
        in3in4 = _mm_xor_si128(in3in4, ab1);
        let mut a2_: __m128i = _mm_unpacklo_epi64(_mm_setzero_si128(), ab2);
        in3in4 = _mm_xor_si128(in3in4, chorba34);
        in3in4 = _mm_xor_si128(in3in4, a2_);

        /*
        in3 ^= next3 ^ a1 ^ chorba3;
        in4 ^= next4 ^ a2 ^ b1 ^ chorba4;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = (in3 >> 20);

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = (in4 >> 20);
        */


        NEXT_ROUND!(in3in4, cd1, cd2, cd3, cd4);

        a4_ = _mm_unpacklo_epi64(next56, ab4);
        next12 = _mm_xor_si128(a4_, ab3);
        next12 = _mm_xor_si128(next12, cd1);
        b2c2 = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab2), _mm_castsi128_pd(cd2), 1));
        b4c4 = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab4), _mm_castsi128_pd(cd4), 1));
        d2_ = _mm_unpackhi_epi64(cd2, _mm_setzero_si128());
        next12 = _mm_xor_si128(next12, b2c2);
        next34 = _mm_xor_si128(b4c4, cd3);
        next34 = _mm_xor_si128(next34, d2_);
        next56 = _mm_unpackhi_epi64(cd4, _mm_setzero_si128());

        /*
        out1 =      a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;
        */

        i += 32;

        /* 12-15 */
        /*
        in1 = input[i / sizeof(uint64_t)];
        in2 = input[i / sizeof(uint64_t) + 1];
        */
        READ_NEXT!(input, i, in1in2, in3in4);
        in1in2 = _mm_xor_si128(in1in2, next12);
        let chorb56xorchorb12: __m128i = _mm_xor_si128(chorba56, chorba12);
        in1in2 = _mm_xor_si128(in1in2, chorb56xorchorb12);
        let chorb1_: __m128i = _mm_unpacklo_epi64(_mm_setzero_si128(), chorba12);
        in1in2 = _mm_xor_si128(in1in2, chorb1_);


        /*
        in1 ^= next1 ^ chorba5 ^ chorba1;
        in2 ^= next2 ^ chorba6 ^ chorba2 ^ chorba1;

        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = (in1 >> 20);

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = (in2 >> 20);
        */

        NEXT_ROUND!(in1in2, ab1, ab2, ab3, ab4);

        /*
        in3 = input[i / sizeof(uint64_t) + 2];
        in4 = input[i / sizeof(uint64_t) + 3];
        in3 ^= next3 ^ a1 ^ chorba7 ^ chorba3 ^ chorba2 ^ chorba1;
        in4 ^= next4 ^ a2 ^ b1 ^ chorba8 ^ chorba4 ^ chorba3 ^ chorba2;
        */

        in3in4 = _mm_xor_si128(next34, in3in4);
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(ab1, chorba78));
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(chorba34, chorba12));
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(chorba23, _mm_unpacklo_epi64(_mm_setzero_si128(), ab2)));
        NEXT_ROUND!(in3in4, cd1, cd2, cd3, cd4);

        /*

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = (in3 >> 20);

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = (in4 >> 20);
        */

        //*
        a4_ = _mm_unpacklo_epi64(next56, ab4);
        next12 = _mm_xor_si128(_mm_xor_si128(a4_, ab3), cd1);
        b2c2 = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab2), _mm_castsi128_pd(cd2), 1));
        b4c4 = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab4), _mm_castsi128_pd(cd4), 1));
        d2_ = _mm_unpackhi_epi64(cd2, _mm_setzero_si128());
        next12 = _mm_xor_si128(next12, b2c2);
        next34 = _mm_xor_si128(b4c4, cd3);
        next34 = _mm_xor_si128(next34, d2_);
        next56 = _mm_unpackhi_epi64(cd4, _mm_setzero_si128());
        //*/

        /*
        out1 =      a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;
        */

        i += 32;

        /* 16-19 */
        /*
        in1 = input[i / sizeof(uint64_t)];
        in2 = input[i / sizeof(uint64_t) + 1];
        in1 ^= next1 ^ chorba5 ^ chorba4 ^ chorba3 ^ chorba1;
        in2 ^= next2 ^ chorba6 ^ chorba5 ^ chorba4 ^ chorba1 ^ chorba2;
        */
        //*
        READ_NEXT!(input, i, in1in2, in3in4);
        let chorba1_: __m128i = _mm_unpacklo_epi64(_mm_setzero_si128(), chorba12);
        in1in2 = _mm_xor_si128(_mm_xor_si128(next12, in1in2), _mm_xor_si128(chorba56, chorba45));
        in1in2 = _mm_xor_si128(in1in2, _mm_xor_si128(chorba12, chorba34));
        in1in2 = _mm_xor_si128(chorba1_, in1in2);

        NEXT_ROUND!(in1in2, ab1, ab2, ab3, ab4);
        //*/

        /*
        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = (in1 >> 20);

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = (in2 >> 20);
        */

        /*
        in3 = input[i / sizeof(uint64_t) + 2];
        in4 = input[i / sizeof(uint64_t) + 3];
        */
        //*
        a2_ = _mm_unpacklo_epi64(_mm_setzero_si128(), ab2);
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(ab1, chorba78));
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(chorba56, chorba34));
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(chorba23, chorba67));
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(chorba1_, a2_));
        in3in4 = _mm_xor_si128(in3in4, next34);
        //*/
        /*
        in3 ^= next3 ^ a1 ^ chorba7 ^ chorba6 ^ chorba5 ^ chorba2 ^ chorba3;
        in4 ^= next4 ^ a2 ^ b1 ^ chorba8 ^ chorba7 ^ chorba6 ^ chorba3 ^ chorba4 ^ chorba1;
        */
        NEXT_ROUND!(in3in4, cd1, cd2, cd3, cd4);

        /*
        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = (in3 >> 20);

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = (in4 >> 20);
        */

        a4_ = _mm_unpacklo_epi64(next56, ab4);
        next12 = _mm_xor_si128(_mm_xor_si128(a4_, ab3), cd1);
        b2c2 = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab2), _mm_castsi128_pd(cd2), 1));
        b4c4 = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab4), _mm_castsi128_pd(cd4), 1));
        d2_ = _mm_unpackhi_epi64(cd2, _mm_setzero_si128());
        next12 = _mm_xor_si128(next12, b2c2);
        next34 = _mm_xor_si128(b4c4, cd3);
        next34 = _mm_xor_si128(next34, d2_);
        next56 = _mm_unpackhi_epi64(cd4, _mm_setzero_si128());

        /*
        out1 =      a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;
        */

        i += 32;

        /* 20-23 */
        /*
        in1 = input[i / sizeof(uint64_t)];
        in2 = input[i / sizeof(uint64_t) + 1];
        in1 ^= next1 ^ chorba8 ^ chorba7 ^ chorba4 ^ chorba5 ^ chorba2 ^ chorba1;
        in2 ^= next2 ^ chorba8 ^ chorba5 ^ chorba6 ^ chorba3 ^ chorba2;
        */

        READ_NEXT!(input, i, in1in2, in3in4);
        in1in2 = _mm_xor_si128(in1in2, _mm_xor_si128(next12, chorba78));
        in1in2 = _mm_xor_si128(in1in2, _mm_xor_si128(chorba45, chorba56));
        in1in2 = _mm_xor_si128(in1in2, _mm_xor_si128(chorba23, chorba12));
        in1in2 = _mm_xor_si128(in1in2, chorba80);
        NEXT_ROUND!(in1in2, ab1, ab2, ab3, ab4);

        /*
        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = (in1 >> 20);

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = (in2 >> 20);
        */

        /*
        in3 = input[i / sizeof(uint64_t) + 2];
        in4 = input[i / sizeof(uint64_t) + 3];
        in3 ^= next3 ^ a1 ^ chorba7 ^ chorba6 ^ chorba4 ^ chorba3 ^ chorba1;
        in4 ^= next4 ^ a2 ^ b1 ^ chorba8 ^ chorba7 ^ chorba5 ^ chorba4 ^ chorba2 ^ chorba1;
        */
        a2_ = _mm_unpacklo_epi64(_mm_setzero_si128(), ab2);
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(next34, ab1));
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(chorba78, chorba67));
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(chorba45, chorba34));
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(chorba1_, a2_));
        in3in4 = _mm_xor_si128(in3in4, chorba12);
        NEXT_ROUND!(in3in4, cd1, cd2, cd3, cd4);

        /*
        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = (in3 >> 20);

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = (in4 >> 20);
        */

        /*
        out1 =      a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;
        */

        a4_ = _mm_unpacklo_epi64(next56, ab4);
        next12 = _mm_xor_si128(_mm_xor_si128(a4_, ab3), cd1);
        b2c2 = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab2), _mm_castsi128_pd(cd2), 1));
        b4c4 = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab4), _mm_castsi128_pd(cd4), 1));
        d2_ = _mm_unpackhi_epi64(cd2, _mm_setzero_si128());
        next12 = _mm_xor_si128(next12, b2c2);
        next34 = _mm_xor_si128(b4c4, cd3);
        next34 = _mm_xor_si128(next34, d2_);
        next56 = _mm_unpackhi_epi64(cd4, _mm_setzero_si128());

        i += 32;

        /* 24-27 */
        /*
        in1 = input[i / sizeof(uint64_t)];
        in2 = input[i / sizeof(uint64_t) + 1];
        in1 ^= next1 ^ chorba8 ^ chorba6 ^ chorba5 ^ chorba3 ^ chorba2 ^ chorba1;
        in2 ^= next2 ^ chorba7 ^ chorba6 ^ chorba4 ^ chorba3 ^ chorba2;
        */

        READ_NEXT!(input, i, in1in2, in3in4);
        in1in2 = _mm_xor_si128(in1in2, _mm_xor_si128(next12, chorba67));
        in1in2 = _mm_xor_si128(in1in2, _mm_xor_si128(chorba56, chorba34));
        in1in2 = _mm_xor_si128(in1in2, _mm_xor_si128(chorba23, chorba12));
        in1in2 = _mm_xor_si128(in1in2, chorba80);
        NEXT_ROUND!(in1in2, ab1, ab2, ab3, ab4);

        /*
        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = (in1 >> 20);

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = (in2 >> 20);
        */

        /*in3 = input[i / sizeof(uint64_t) + 2];
        in4 = input[i / sizeof(uint64_t) + 3];
        in3 ^= next3 ^ a1 ^ chorba8 ^ chorba7 ^ chorba5 ^ chorba4 ^ chorba3;
        in4 ^= next4 ^ a2 ^ b1 ^ chorba8 ^ chorba6 ^ chorba5 ^ chorba4;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = (in3 >> 20);

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = (in4 >> 20);
        */
        a2_ = _mm_unpacklo_epi64(_mm_setzero_si128(), ab2);
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(next34, ab1));
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(chorba78, chorba56));
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(chorba45, chorba34));
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(chorba80, a2_));
        NEXT_ROUND!(in3in4, cd1, cd2, cd3, cd4);

        a4_ = _mm_unpacklo_epi64(next56, ab4);
        next12 = _mm_xor_si128(_mm_xor_si128(a4_, ab3), cd1);
        b2c2 = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab2), _mm_castsi128_pd(cd2), 1));
        b4c4 = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab4), _mm_castsi128_pd(cd4), 1));
        d2_ = _mm_unpackhi_epi64(cd2, _mm_setzero_si128());
        next12 = _mm_xor_si128(next12, b2c2);
        next34 = _mm_xor_si128(b4c4, cd3);
        next34 = _mm_xor_si128(next34, d2_);
        next56 = _mm_unpackhi_epi64(cd4, _mm_setzero_si128());

        /*
        out1 =      a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;
        */
        i += 32;

        /* 28-31 */
        /*
        in1 = input[i / sizeof(uint64_t)];
        in2 = input[i / sizeof(uint64_t) + 1];
        in1 ^= next1 ^ chorba7 ^ chorba6 ^ chorba5;
        in2 ^= next2 ^ chorba8 ^ chorba7 ^ chorba6;
        */
        READ_NEXT!(input, i, in1in2, in3in4);
        in1in2 = _mm_xor_si128(in1in2, _mm_xor_si128(next12, chorba78));
        in1in2 = _mm_xor_si128(in1in2, _mm_xor_si128(chorba67, chorba56));
        NEXT_ROUND!(in1in2, ab1, ab2, ab3, ab4);

        /*
        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = (in1 >> 20);

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = (in2 >> 20);
        */

        /*
        in3 = input[i / sizeof(uint64_t) + 2];
        in4 = input[i / sizeof(uint64_t) + 3];
        in3 ^= next3 ^ a1 ^ chorba8 ^ chorba7;
        in4 ^= next4 ^ a2 ^ b1 ^ chorba8;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = (in3 >> 20);

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = (in4 >> 20);
        */
        a2_ = _mm_unpacklo_epi64(_mm_setzero_si128(), ab2);
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(next34, ab1));
        in3in4 = _mm_xor_si128(in3in4, _mm_xor_si128(chorba78, chorba80));
        in3in4 = _mm_xor_si128(a2_, in3in4);
        NEXT_ROUND!(in3in4, cd1, cd2, cd3, cd4);

        /*
        out1 =      a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;
        */

        /*
        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;
        */

        a4_ = _mm_unpacklo_epi64(next56, ab4);
        next12 = _mm_xor_si128(_mm_xor_si128(a4_, ab3), cd1);
        b2c2 = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab2), _mm_castsi128_pd(cd2), 1));
        b4c4 = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab4), _mm_castsi128_pd(cd4), 1));
        d2_ = _mm_unpackhi_epi64(cd2, _mm_setzero_si128());
        next12 = _mm_xor_si128(next12, b2c2);
        next34 = _mm_xor_si128(b4c4, cd3);
        next34 = _mm_xor_si128(next34, d2_);
        next56 = _mm_unpackhi_epi64(cd4, _mm_setzero_si128());
        i += 32;
    }

    while (i + 40 + 32) < len {
        let (mut in1in2, mut in3in4);

        /*in1 = input[i / sizeof(uint64_t)];
        in2 = input[i / sizeof(uint64_t) + 1];*/
        //READ_NEXT_UNALIGNED(input, i, in1in2, in3in4);
        READ_NEXT!(input, i, in1in2, in3in4);
        in1in2 = _mm_xor_si128(in1in2, next12);

        /*
        in1 ^=next1;
        in2 ^=next2;
        */

        NEXT_ROUND!(in1in2, ab1, ab2, ab3, ab4);
        /*
        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = (in1 >> 20);

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = (in2 >> 20);
        */

        /*
        in3 = input[i / sizeof(uint64_t) + 2];
        in4 = input[i / sizeof(uint64_t) + 3];
        in3 ^= next3 ^ a1;
        in4 ^= next4 ^ a2 ^ b1;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = (in3 >> 20);

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = (in4 >> 20);
        */

        let a2_: __m128i = _mm_unpacklo_epi64(_mm_setzero_si128(), ab2);
        let ab1_next34: __m128i = _mm_xor_si128(next34, ab1);
        in3in4 = _mm_xor_si128(in3in4, ab1_next34);
        in3in4 = _mm_xor_si128(a2_, in3in4);
        NEXT_ROUND!(in3in4, cd1, cd2, cd3, cd4);

        /*

        out1 = a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;
        */

        let b2c2: __m128i = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab2), _mm_castsi128_pd(cd2), 1));
        let mut a4_: __m128i = _mm_unpacklo_epi64(_mm_setzero_si128(), ab4);
        a4_ = _mm_xor_si128(b2c2, a4_);
        next12 = _mm_xor_si128(ab3, a4_);
        next12 = _mm_xor_si128(next12, cd1);

        let d2_: __m128i = _mm_unpackhi_epi64(cd2, _mm_setzero_si128());
        let b4c4: __m128i = _mm_castpd_si128(_mm_shuffle_pd(_mm_castsi128_pd(ab4), _mm_castsi128_pd(cd4), 1));
        next12 = _mm_xor_si128(next12, next56);
        next34 = _mm_xor_si128(cd3, _mm_xor_si128(b4c4, d2_));
        next56 = _mm_unpackhi_epi64(cd4, _mm_setzero_si128());
        i += 32;
    }

    next1 = _mm_cvtsi128_si64(next12) as u64;
    next2 = _mm_cvtsi128_si64(_mm_unpackhi_epi64(next12, next12)) as u64;
    next3 = _mm_cvtsi128_si64(next34) as u64;
    next4 = _mm_cvtsi128_si64(_mm_unpackhi_epi64(next34, next34)) as u64;
    next5 = _mm_cvtsi128_si64(next56) as u64;

    /* Skip the call to memcpy */
    let mut copy_len: usize = len - i;
    let mut final128: *mut __m128i = r#final.as_mut_ptr() as *mut __m128i;
    let mut input128: *const __m128i = input.add(i / size_of::<u64>()) as *const __m128i;
    while copy_len >= 64 {
        _mm_store_si128(final128, _mm_load_si128(input128));
        final128 = final128.add(1);
        input128 = input128.add(1);
        _mm_store_si128(final128, _mm_load_si128(input128));
        final128 = final128.add(1);
        input128 = input128.add(1);
        _mm_store_si128(final128, _mm_load_si128(input128));
        final128 = final128.add(1);
        input128 = input128.add(1);
        _mm_store_si128(final128, _mm_load_si128(input128));
        final128 = final128.add(1);
        input128 = input128.add(1);
        copy_len -= 64;
    }

    while copy_len >= 16 {
        _mm_store_si128(final128, _mm_load_si128(input128));
        final128 = final128.add(1);
        input128 = input128.add(1);
        copy_len -= 16;
    }

    let mut src_bytes: *const u8 = input128 as *const u8;
    let mut dst_bytes: *mut u8 = final128 as *mut u8;
    while copy_len != 0 {
        copy_len -= 1;
        *dst_bytes = *src_bytes;
        dst_bytes = dst_bytes.add(1);
        src_bytes = src_bytes.add(1);
    }

    r#final[0] ^= next1;
    r#final[1] ^= next2;
    r#final[2] ^= next3;
    r#final[3] ^= next4;
    r#final[4] ^= next5;

    /* We perform the same loop that braid_internal is doing but we'll skip
     * the function call for this tiny tail */
    let mut final_bytes: *const u8 = r#final.as_ptr() as *const u8;
    let mut rem: usize = len - i;

    while rem != 0 {
        rem -= 1;
        crc = crc_table[((crc ^ *final_bytes as u32) & 0xff) as usize] ^ (crc >> 8);
        final_bytes = final_bytes.add(1);
    }

    crc
}

#[target_feature(enable = "sse2")]
pub unsafe fn crc32_chorba_sse2(crc: u32, buf: *const u8, mut len: usize) -> u32 {
    let aligned_buf: *const u64;
    let mut c: u32 = !crc & 0xffffffff;
    let algn_diff: usize = 16_usize.wrapping_sub(buf as usize & 15) & 15;

    if len > algn_diff + CHORBA_SMALL_THRESHOLD_64BIT {
        if algn_diff != 0 {
            c = crc32_braid_internal(c, buf, algn_diff);
            len -= algn_diff;
        }
        aligned_buf = buf.add(algn_diff) as *const u64;
        #[cfg(not(feature = "without_chorba"))]
        let large: bool = len > CHORBA_LARGE_THRESHOLD;
        #[cfg(feature = "without_chorba")]
        let large: bool = false;
        if large {
            #[cfg(not(feature = "without_chorba"))]
            {
                c = crc32_chorba_118960_nondestructive(c, aligned_buf as *const z_word_t, len);
            }
        } else {
            c = chorba_small_nondestructive_sse2(c, aligned_buf, len);
        }
    } else {
        // Process too short lengths using crc32_braid
        c = crc32_braid_internal(c, buf, len);
    }

    /* Return the CRC, post-conditioned. */
    c ^ 0xffffffff
}

#[target_feature(enable = "sse2")]
pub unsafe fn crc32_copy_chorba_sse2(mut crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    crc = crc32_chorba_sse2(crc, src, len);
    copy_nonoverlapping(src, dst, len);
    crc
}
