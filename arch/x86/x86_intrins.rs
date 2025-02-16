use core::arch::x86::*;

/* core::arch::x86 leaves these two out. Without a 64-bit register the value goes through the stack. */
#[inline]
#[target_feature(enable = "sse2")]
pub unsafe fn _mm_cvtsi128_si64x(a: __m128i) -> i64 {
    core::mem::transmute::<__m128i, [i64; 2]>(a)[0]
}

#[inline]
#[target_feature(enable = "sse2")]
pub unsafe fn _mm_cvtsi64x_si128(a: i64) -> __m128i {
    _mm_set_epi64x(0, a)
}
