/* adler32_ssse3_tpl.rs -- adler32 ssse3 vectorized function templates
 * Copyright (C) 2022 Adam Stylinski
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* The functions that copy name the destination. */
macro_rules! adler32_ssse3_tpl {
    ($ADLER32:ident, $len_16:ident $(, $dst:ident)?) => {
        #[target_feature(enable = "ssse3")]
        pub unsafe fn $ADLER32(adler: *mut adler32_fold, $(mut $dst: *mut u8,)? mut src: *const u8, mut len: usize) {
            let (mut adler0, mut adler1): (u32, u32);

             /* split Adler-32 into component sums */
            adler1 = ((*adler).nsums >> 16) & 0xffff;
            adler0 = (*adler).nsums & 0xffff;

            /* in case user likes doing a byte at a time, keep it fast */
            if UNLIKELY(len == 1) {
                $(*$dst = *src;)?
                (*adler).nsums = adler32_len_1(adler0, src, adler1);
                return;
            }

            /* initial Adler-32 value (deferred check for len == 1 speed) */
            if UNLIKELY(src.is_null()) {
                (*adler).nsums = 1;
                return;
            }

            /* in case short lengths are provided, keep it somewhat fast */
            if UNLIKELY(len < 16) {
                (*adler).nsums = $len_16(adler0, src, $($dst,)? len, adler1);
                return;
            }

            let dot2v: __m128i = _mm_setr_epi8(32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17);
            let dot2v_0: __m128i = _mm_setr_epi8(16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1);
            let dot3v: __m128i = _mm_set1_epi16(1);
            let zero: __m128i = _mm_setzero_si128();

            let mut vbuf: __m128i = zero;
            let (mut vs1_0, mut vs3, mut vs1, mut vs2): (__m128i, __m128i, __m128i, __m128i) = (zero, zero, zero, zero);
            let (mut v_sad_sum1, mut v_short_sum2, mut vsum2): (__m128i, __m128i, __m128i);

            /* If our buffer is unaligned (likely), make the determination whether
             * or not there's enough of a buffer to consume to make the scalar, aligning
             * additions worthwhile or if it's worth it to just eat the cost of an unaligned
             * load. This is a pretty simple test, just test if 16 - the remainder + len is
             * < 16 */
            let mut max_iters: usize = NMAX as usize;
            let rem: usize = src as usize & 15;
            let align_offset: usize = 16 - rem;
            let mut k: usize = 0;
            let mut unaligned_jmp: bool = false;
            if rem != 0 {
                if len < 16 + align_offset {
                    /* Let's eat the cost of this one unaligned load so that
                     * we don't completely skip over the vectorization. Doing
                     * 16 bytes at a time unaligned is is better than 16 + <= 15
                     * sums */
                    vbuf = _mm_loadu_si128(src as *const __m128i);
                    len -= 16;
                    src = src.add(16);
                    $(
                        _mm_storeu_si128($dst as *mut __m128i, vbuf);
                        $dst = $dst.add(16);
                    )?
                    vs1 = _mm_cvtsi32_si128(adler0 as i32);
                    vs2 = _mm_cvtsi32_si128(adler1 as i32);
                    vs3 = _mm_setzero_si128();
                    vs1_0 = vs1;
                    unaligned_jmp = true;
                } else {
                    $(
                        copy_nonoverlapping(src, $dst, align_offset);
                        $dst = $dst.add(align_offset);
                    )?
                    for _ in 0..align_offset {
                        adler0 += *src as u32;
                        src = src.add(1);
                        adler1 += adler0;
                    }

                    /* lop off the max number of sums based on the scalar sums done
                     * above */
                    len -= align_offset;
                    max_iters -= align_offset;
                }
            }

            while unaligned_jmp || len >= 16 {
                if !unaligned_jmp {
                    vs1 = _mm_cvtsi32_si128(adler0 as i32);
                    vs2 = _mm_cvtsi32_si128(adler1 as i32);
                    vs3 = _mm_setzero_si128();
                    let mut vs2_0: __m128i = _mm_setzero_si128();
                    vs1_0 = vs1;

                    k = if len < max_iters { len } else { max_iters };
                    k -= k % 16;
                    len -= k;

                    while k >= 32 {
                        /*
                           vs1 = adler + sum(c[i])
                           vs2 = sum2 + 16 vs1 + sum( (16-i+1) c[i] )
                        */
                        vbuf = _mm_load_si128(src as *const __m128i);
                        let vbuf_0: __m128i = _mm_load_si128(src.add(16) as *const __m128i);
                        src = src.add(32);
                        k -= 32;

                        v_sad_sum1 = _mm_sad_epu8(vbuf, zero);
                        let v_sad_sum2: __m128i = _mm_sad_epu8(vbuf_0, zero);
                        $(
                            _mm_storeu_si128($dst as *mut __m128i, vbuf);
                            _mm_storeu_si128($dst.add(16) as *mut __m128i, vbuf_0);
                            $dst = $dst.add(32);
                        )?
                        vs1 = _mm_add_epi32(v_sad_sum1, vs1);
                        vs3 = _mm_add_epi32(vs1_0, vs3);

                        vs1 = _mm_add_epi32(v_sad_sum2, vs1);
                        v_short_sum2 = _mm_maddubs_epi16(vbuf, dot2v);
                        vsum2 = _mm_madd_epi16(v_short_sum2, dot3v);
                        let v_short_sum2_0: __m128i = _mm_maddubs_epi16(vbuf_0, dot2v_0);
                        vs2 = _mm_add_epi32(vsum2, vs2);
                        let vsum2_0: __m128i = _mm_madd_epi16(v_short_sum2_0, dot3v);
                        vs2_0 = _mm_add_epi32(vsum2_0, vs2_0);
                        vs1_0 = vs1;
                    }

                    vs2 = _mm_add_epi32(vs2_0, vs2);
                    vs3 = _mm_slli_epi32(vs3, 5);
                    vs2 = _mm_add_epi32(vs3, vs2);
                    vs3 = _mm_setzero_si128();
                }

                while unaligned_jmp || k >= 16 {
                    /*
                       vs1 = adler + sum(c[i])
                       vs2 = sum2 + 16 vs1 + sum( (16-i+1) c[i] )
                    */
                    if !unaligned_jmp {
                        vbuf = _mm_load_si128(src as *const __m128i);
                        src = src.add(16);
                        k -= 16;
                    }
                    unaligned_jmp = false;

                    v_sad_sum1 = _mm_sad_epu8(vbuf, zero);
                    $(
                        _mm_storeu_si128($dst as *mut __m128i, vbuf);
                        $dst = $dst.add(16);
                    )?
                    vs1 = _mm_add_epi32(v_sad_sum1, vs1);
                    vs3 = _mm_add_epi32(vs1_0, vs3);
                    v_short_sum2 = _mm_maddubs_epi16(vbuf, dot2v_0);
                    vsum2 = _mm_madd_epi16(v_short_sum2, dot3v);
                    vs2 = _mm_add_epi32(vsum2, vs2);
                    vs1_0 = vs1;
                }

                vs3 = _mm_slli_epi32(vs3, 4);
                vs2 = _mm_add_epi32(vs2, vs3);

                /* We don't actually need to do a full horizontal sum, since psadbw is actually doing
                 * a partial reduction sum implicitly and only summing to integers in vector positions
                 * 0 and 2. This saves us some contention on the shuffle port(s) */
                adler0 = partial_hsum(vs1) % BASE;
                adler1 = hsum(vs2) % BASE;
                max_iters = NMAX as usize;
            }

            /* Process tail (len < 16).  */
            (*adler).nsums = $len_16(adler0, src, $($dst,)? len, adler1);
        }
    };
}
pub(crate) use adler32_ssse3_tpl;
