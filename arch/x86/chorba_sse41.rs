use crate::arch_functions::{chorba_small_nondestructive_sse2, crc32_braid_internal};
#[cfg(not(feature = "without_chorba"))]
use crate::arch_functions::crc32_chorba_118960_nondestructive;
#[cfg(not(feature = "without_chorba"))]
use crate::crc32::CHORBA_LARGE_THRESHOLD;
use crate::crc32::{CHORBA_MEDIUM_LOWER_THRESHOLD, CHORBA_MEDIUM_UPPER_THRESHOLD, CHORBA_SMALL_THRESHOLD_64BIT};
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

macro_rules! REALIGN_CHORBA {
    ($in0:ident, $in1:ident, $in2:ident, $in3:ident, $out0:ident, $out1:ident, $out2:ident, $out3:ident, $out4:ident, $shift:literal) => {
        $out0 = _mm_slli_si128($in0, $shift);
        $out1 = _mm_alignr_epi8($in1, $in0, $shift);
        $out2 = _mm_alignr_epi8($in2, $in1, $shift);
        $out3 = _mm_alignr_epi8($in3, $in2, $shift);
        $out4 = _mm_srli_si128($in3, $shift);
    };
}

macro_rules! STORE4 {
    ($out0:ident, $out1:ident, $out2:ident, $out3:ident, $out:ident) => {
        _mm_store_si128($out, $out0);
        _mm_store_si128($out.add(1), $out1);
        _mm_store_si128($out.add(2), $out2);
        _mm_store_si128($out.add(3), $out3);
        $out = $out.add(4);
    };
}

macro_rules! READ4 {
    ($out0:ident, $out1:ident, $out2:ident, $out3:ident, $in:ident) => {
        $out0 = _mm_load_si128($in);
        $out1 = _mm_load_si128($in.add(1));
        $out2 = _mm_load_si128($in.add(2));
        $out3 = _mm_load_si128($in.add(3));
        $in = $in.add(4);
    };
}

/* This is intentionally shifted one down to compensate for the deferred store from
 * the last iteration */
macro_rules! READ4_WITHXOR {
    ($out0:ident, $out1:ident, $out2:ident, $out3:ident, $xor0:ident, $xor1:ident, $xor2:ident, $xor3:ident, $in:ident) => {
        $out0 = _mm_xor_si128(*$in.add(1), $xor0);
        $out1 = _mm_xor_si128(*$in.add(2), $xor1);
        $out2 = _mm_xor_si128(*$in.add(3), $xor2);
        $out3 = _mm_xor_si128(*$in.add(4), $xor3);
    };
}

#[inline]
#[target_feature(enable = "sse4.1")]
unsafe fn crc32_chorba_32768_nondestructive_sse41(mut crc: u32, buf: *const u64, len: usize) -> u32 {
    let input: *const u64 = buf;
    let mut bitbuffer = aligned16([0 as u64; 32768 / size_of::<u64>()]);
    let bitbuffer: *mut u64 = bitbuffer.0.as_mut_ptr();
    let bitbuffer_v: *mut __m128i = bitbuffer as *mut __m128i;
    let bitbufferbytes: *const u8 = bitbuffer as *const u8;
    let z: __m128i = _mm_setzero_si128();

    let bitbuf128: *mut __m128i = bitbuffer_v.add(64);
    let mut bitbuf144: *mut __m128i = bitbuffer_v.add(72);
    let mut bitbuf182: *mut __m128i = bitbuffer_v.add(91);
    let mut bitbuf210: *mut __m128i = bitbuffer_v.add(105);
    let mut bitbuf300: *mut __m128i = bitbuffer_v.add(150);
    let mut bitbuf0: *mut __m128i = bitbuf128;
    let mut inptr: *const __m128i = input as *const __m128i;

    /* We only need to zero out the bytes between the 128'th value and the 144th
     * that are actually read */
    let mut z_cursor: *mut __m128i = bitbuf128;
    for _ in 0..2 {
        STORE4!(z, z, z, z, z_cursor);
    }

    /* We only need to zero out the bytes between the 144'th value and the 182nd that
     * are actually read */
    z_cursor = bitbuf144.add(8);
    for _ in 0..11 {
        _mm_store_si128(z_cursor, z);
        z_cursor = z_cursor.add(1);
    }

    /* We only need to zero out the bytes between the 182nd value and the 210th that
     * are actually read. */
    z_cursor = bitbuf182;
    for _ in 0..4 {
        STORE4!(z, z, z, z, z_cursor);
    }

    /* We need to mix this in */
    let init_crc: __m128i = _mm_cvtsi64_si128(crc as i64);
    crc = 0;

    let mut i: usize = 0;

    /* Previous iteration runs carried over */
    let mut buf144: __m128i = z;
    let mut buf182: __m128i = z;
    let mut buf210: __m128i = z;

    while i + 300 * 8 + 64 < len && i < 22 * 8 {
        let (mut in12, in34, in56, in78, in_1, in23, in45, in67, in8_);

        READ4!(in12, in34, in56, in78, inptr);

        if i == 0 {
            in12 = _mm_xor_si128(in12, init_crc);
        }

        REALIGN_CHORBA!(in12, in34, in56, in78, in_1, in23, in45, in67, in8_, 8);

        let a: __m128i = _mm_xor_si128(buf144, in_1);

        STORE4!(a, in23, in45, in67, bitbuf144);
        buf144 = in8_;

        let e: __m128i = _mm_xor_si128(buf182, in_1);
        STORE4!(e, in23, in45, in67, bitbuf182);
        buf182 = in8_;

        let m: __m128i = _mm_xor_si128(buf210, in_1);
        STORE4!(m, in23, in45, in67, bitbuf210);
        buf210 = in8_;

        STORE4!(in12, in34, in56, in78, bitbuf300);
        i += 64;
    }

    while i + 300 * 8 + 64 < len && i < 32 * 8 {
        let (in12, in34, in56, in78, in_1, in23, in45, in67, in8_);
        READ4!(in12, in34, in56, in78, inptr);

        REALIGN_CHORBA!(in12, in34, in56, in78, in_1, in23, in45, in67, in8_, 8);

        let a: __m128i = _mm_xor_si128(buf144, in_1);

        STORE4!(a, in23, in45, in67, bitbuf144);
        buf144 = in8_;

        let (e, f, g, h);
        e = _mm_xor_si128(buf182, in_1);
        READ4_WITHXOR!(f, g, h, buf182, in23, in45, in67, in8_, bitbuf182);
        STORE4!(e, f, g, h, bitbuf182);

        let m: __m128i = _mm_xor_si128(buf210, in_1);
        STORE4!(m, in23, in45, in67, bitbuf210);
        buf210 = in8_;

        STORE4!(in12, in34, in56, in78, bitbuf300);
        i += 64;
    }

    while i + 300 * 8 + 64 < len && i < 84 * 8 {
        let (in12, in34, in56, in78, in_1, in23, in45, in67, in8_);
        READ4!(in12, in34, in56, in78, inptr);

        REALIGN_CHORBA!(in12, in34, in56, in78, in_1, in23, in45, in67, in8_, 8);

        let (a, b, c, d);
        a = _mm_xor_si128(buf144, in_1);
        READ4_WITHXOR!(b, c, d, buf144, in23, in45, in67, in8_, bitbuf144);
        STORE4!(a, b, c, d, bitbuf144);

        let (e, f, g, h);
        e = _mm_xor_si128(buf182, in_1);
        READ4_WITHXOR!(f, g, h, buf182, in23, in45, in67, in8_, bitbuf182);
        STORE4!(e, f, g, h, bitbuf182);

        let m: __m128i = _mm_xor_si128(buf210, in_1);
        STORE4!(m, in23, in45, in67, bitbuf210);
        buf210 = in8_;

        STORE4!(in12, in34, in56, in78, bitbuf300);
        i += 64;
    }

    while i + 300 * 8 + 64 < len {
        let (in12, in34, in56, in78, in_1, in23, in45, in67, in8_);

        if i < 128 * 8 {
            READ4!(in12, in34, in56, in78, inptr);
        } else {
            in12 = _mm_xor_si128(_mm_load_si128(inptr), _mm_load_si128(bitbuf0));
            inptr = inptr.add(1);
            bitbuf0 = bitbuf0.add(1);
            in34 = _mm_xor_si128(_mm_load_si128(inptr), _mm_load_si128(bitbuf0));
            inptr = inptr.add(1);
            bitbuf0 = bitbuf0.add(1);
            in56 = _mm_xor_si128(_mm_load_si128(inptr), _mm_load_si128(bitbuf0));
            inptr = inptr.add(1);
            bitbuf0 = bitbuf0.add(1);
            in78 = _mm_xor_si128(_mm_load_si128(inptr), _mm_load_si128(bitbuf0));
            inptr = inptr.add(1);
            bitbuf0 = bitbuf0.add(1);
        }

        // [0, 145, 183, 211]

        /* Pre Penryn CPUs the unpack should be faster */
        REALIGN_CHORBA!(in12, in34, in56, in78, in_1, in23, in45, in67, in8_, 8);

        let (a, b, c, d);
        a = _mm_xor_si128(buf144, in_1);
        READ4_WITHXOR!(b, c, d, buf144, in23, in45, in67, in8_, bitbuf144);
        STORE4!(a, b, c, d, bitbuf144);

        let (e, f, g, h);
        e = _mm_xor_si128(buf182, in_1);
        READ4_WITHXOR!(f, g, h, buf182, in23, in45, in67, in8_, bitbuf182);
        STORE4!(e, f, g, h, bitbuf182);

        let (n, o, p);
        let m: __m128i = _mm_xor_si128(buf210, in_1);

        /* Couldn't tell you why but despite knowing that this is always false,
         * removing this branch with GCC makes things significantly slower. Some
         * loop bodies must be being joined or something */
        if i < 84 * 8 {
            n = in23;
            o = in45;
            p = in67;
            buf210 = in8_;
        } else {
            READ4_WITHXOR!(n, o, p, buf210, in23, in45, in67, in8_, bitbuf210);
        }

        STORE4!(m, n, o, p, bitbuf210);
        STORE4!(in12, in34, in56, in78, bitbuf300);
        i += 64;
    }

    /* Second half of stores bubbled out */
    _mm_store_si128(bitbuf144, buf144);
    _mm_store_si128(bitbuf182, buf182);
    _mm_store_si128(bitbuf210, buf210);

    /* We also have to zero out the tail */
    let mut left_to_z: usize = len - (300 * 8 + i);
    let mut bitbuf_tail: *mut __m128i = bitbuffer.add(300 + i / 8) as *mut __m128i;
    while left_to_z >= 64 {
        STORE4!(z, z, z, z, bitbuf_tail);
        left_to_z -= 64;
    }

    while left_to_z >= 16 {
        _mm_store_si128(bitbuf_tail, z);
        bitbuf_tail = bitbuf_tail.add(1);
        left_to_z -= 16;
    }

    let mut tail_bytes: *mut u8 = bitbuf_tail as *mut u8;
    while left_to_z != 0 {
        left_to_z -= 1;
        *tail_bytes = 0;
        tail_bytes = tail_bytes.add(1);
    }

    let r#final = &mut aligned16([0 as u64; 9]).0;
    let (mut next12, mut next34, mut next56);
    next12 = z;
    next34 = z;
    next56 = z;

    while i + 72 < len {
        let (mut in1in2, mut in3in4);
        let (in1in2_, in3in4_);
        let (ab1, ab2, ab3, ab4);
        let (cd1, cd2, cd3, cd4);

        READ_NEXT!(input, i, in1in2, in3in4);
        READ_NEXT!(bitbuffer, i, in1in2_, in3in4_);

        in1in2 = _mm_xor_si128(_mm_xor_si128(in1in2, in1in2_), next12);
        in3in4 = _mm_xor_si128(in3in4, in3in4_);

        NEXT_ROUND!(in1in2, ab1, ab2, ab3, ab4);

        let a2_: __m128i = _mm_slli_si128(ab2, 8);
        let ab1_next34: __m128i = _mm_xor_si128(next34, ab1);
        in3in4 = _mm_xor_si128(in3in4, ab1_next34);
        in3in4 = _mm_xor_si128(a2_, in3in4);
        NEXT_ROUND!(in3in4, cd1, cd2, cd3, cd4);

        let b2c2: __m128i = _mm_alignr_epi8(cd2, ab2, 8);
        let mut a4_: __m128i = _mm_slli_si128(ab4, 8);
        a4_ = _mm_xor_si128(b2c2, a4_);
        next12 = _mm_xor_si128(ab3, a4_);
        next12 = _mm_xor_si128(next12, cd1);

        let d2_: __m128i = _mm_srli_si128(cd2, 8);
        let b4c4: __m128i = _mm_alignr_epi8(cd4, ab4, 8);
        next12 = _mm_xor_si128(next12, next56);
        next34 = _mm_xor_si128(cd3, _mm_xor_si128(b4c4, d2_));
        next56 = _mm_srli_si128(cd4, 8);
        i += 32;
    }

    copy_nonoverlapping(input.add(i / size_of::<u64>()) as *const u8, r#final.as_mut_ptr() as *mut u8, len - i);
    let mut final128: *mut __m128i = r#final.as_mut_ptr() as *mut __m128i;
    _mm_store_si128(final128, _mm_xor_si128(_mm_load_si128(final128), next12));
    final128 = final128.add(1);
    _mm_store_si128(final128, _mm_xor_si128(_mm_load_si128(final128), next34));
    final128 = final128.add(1);
    _mm_store_si128(final128, _mm_xor_si128(_mm_load_si128(final128), next56));

    let final_bytes: *const u8 = r#final.as_ptr() as *const u8;

    for j in 0..len - i {
        crc = crc_table[((crc ^ *final_bytes.add(j) as u32 ^ *bitbufferbytes.add(j + i) as u32) & 0xff) as usize] ^ (crc >> 8);
    }
    crc
}

#[target_feature(enable = "sse4.1")]
pub unsafe fn crc32_chorba_sse41(crc: u32, buf: *const u8, mut len: usize) -> u32 {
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
        } else if len > CHORBA_MEDIUM_LOWER_THRESHOLD && len <= CHORBA_MEDIUM_UPPER_THRESHOLD {
            c = crc32_chorba_32768_nondestructive_sse41(c, aligned_buf, len);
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

#[target_feature(enable = "sse4.1")]
pub unsafe fn crc32_copy_chorba_sse41(mut crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    crc = crc32_chorba_sse41(crc, src, len);
    copy_nonoverlapping(src, dst, len);
    crc
}
