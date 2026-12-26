#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

/* Written because *_add_epi32(a) sets off ubsan */
#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
pub fn _mm512_reduce_add_epu32(x: __m512i) -> u32 {
    let a: __m256i = _mm512_extracti64x4_epi64(x, 1);
    let b: __m256i = _mm512_extracti64x4_epi64(x, 0);

    let a_plus_b: __m256i = _mm256_add_epi32(a, b);
    let c: __m128i = _mm256_extracti128_si256(a_plus_b, 1);
    let d: __m128i = _mm256_extracti128_si256(a_plus_b, 0);
    let c_plus_d: __m128i = _mm_add_epi32(c, d);

    let sum1: __m128i = _mm_unpackhi_epi64(c_plus_d, c_plus_d);
    let sum2: __m128i = _mm_add_epi32(sum1, c_plus_d);
    let sum3: __m128i = _mm_shuffle_epi32(sum2, 0x01);
    let sum4: __m128i = _mm_add_epi32(sum2, sum3);

    _mm_cvtsi128_si32(sum4) as u32
}

#[inline]
#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,bmi1,bmi2")]
pub fn partial_hsum(x: __m512i) -> u32 {
    /* We need a permutation vector to extract every other integer. The
     * rest are going to be zeros. Marking this const so the compiler stands
     * a better chance of keeping this resident in a register through entire
     * loop execution. We certainly have enough zmm registers (32) */
    let perm_vec: __m512i = _mm512_setr_epi32(0, 2, 4, 6, 8, 10, 12, 14,
                                              1, 1, 1, 1, 1,  1,  1,  1);

    let non_zero: __m512i = _mm512_permutexvar_epi32(perm_vec, x);

    /* From here, it's a simple 256 bit wide reduction sum */
    let non_zero_avx: __m256i = _mm512_castsi512_si256(non_zero);

    /* See Agner Fog's vectorclass for a decent reference. Essentially, phadd is
     * pretty slow, much slower than the longer instruction sequence below */
    let sum1: __m128i = _mm_add_epi32(_mm256_extracti128_si256(non_zero_avx, 1),
                                      _mm256_castsi256_si128(non_zero_avx));
    let sum2: __m128i = _mm_add_epi32(sum1, _mm_unpackhi_epi64(sum1, sum1));
    let sum3: __m128i = _mm_add_epi32(sum2, _mm_shuffle_epi32(sum2, 1));
    _mm_cvtsi128_si32(sum3) as u32
}
