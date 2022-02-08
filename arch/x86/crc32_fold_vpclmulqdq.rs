/* crc32_fold_vpclmulqdq.rs -- VPCMULQDQ-based CRC32 folding implementation.
 * Copyright Wangyang Guo (wangyang.guo@intel.com)
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

macro_rules! ONCE {
    ($first:ident, $op:expr) => {
        if $first != 0 {
            $first = 0;
            $op;
        }
    };
}
macro_rules! XOR_INITIAL {
    ($where:ident, $zmm_initial:ident, $first:ident) => { ONCE!($first, $where = _mm512_xor_si512($where, $zmm_initial)) };
}

#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,vpclmulqdq")]
pub unsafe fn fold_16_vpclmulqdq(xmm_crc0: &mut __m128i, xmm_crc1: &mut __m128i,
    xmm_crc2: &mut __m128i, xmm_crc3: &mut __m128i, mut dst: *mut u8, mut src: *const u8, mut len: usize) -> usize {
    let len_tmp: usize = len;
    let (mut zmm_t0, mut zmm_t1, mut zmm_t2, mut zmm_t3): (__m512i, __m512i, __m512i, __m512i);
    let (mut zmm_crc0, mut zmm_crc1, mut zmm_crc2, mut zmm_crc3): (__m512i, __m512i, __m512i, __m512i);
    let (mut z0, mut z1, mut z2, mut z3): (__m512i, __m512i, __m512i, __m512i);
    let zmm_fold4: __m512i = _mm512_set4_epi32(
        0x00000001, 0x54442bd4, 0x00000001, 0xc6e41596_u32 as i32);
    let zmm_fold16: __m512i = _mm512_set4_epi32(
        0x00000001, 0x1542778a, 0x00000001, 0x322d1430);

    // zmm register init
    zmm_crc0 = _mm512_setzero_si512();
    zmm_t0 = _mm512_loadu_si512(src as *const __m512i);
    zmm_crc1 = _mm512_loadu_si512((src as *const __m512i).add(1));
    zmm_crc2 = _mm512_loadu_si512((src as *const __m512i).add(2));
    zmm_crc3 = _mm512_loadu_si512((src as *const __m512i).add(3));

    /* already have intermediate CRC in xmm registers
        * fold4 with 4 xmm_crc to get zmm_crc0
    */
    zmm_crc0 = _mm512_inserti32x4(zmm_crc0, *xmm_crc0, 0);
    zmm_crc0 = _mm512_inserti32x4(zmm_crc0, *xmm_crc1, 1);
    zmm_crc0 = _mm512_inserti32x4(zmm_crc0, *xmm_crc2, 2);
    zmm_crc0 = _mm512_inserti32x4(zmm_crc0, *xmm_crc3, 3);
    z0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x01);
    zmm_crc0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x10);
    zmm_crc0 = _mm512_xor_si512(z0, zmm_crc0);
    zmm_crc0 = _mm512_xor_si512(zmm_crc0, zmm_t0);

    _mm512_storeu_si512(dst as *mut __m512i, zmm_t0);
    _mm512_storeu_si512((dst as *mut __m512i).add(1), zmm_crc1);
    _mm512_storeu_si512((dst as *mut __m512i).add(2), zmm_crc2);
    _mm512_storeu_si512((dst as *mut __m512i).add(3), zmm_crc3);
    len -= 256;
    src = src.add(256);
    dst = dst.add(256);

    // fold-16 loops
    while len >= 256 {
        zmm_t0 = _mm512_loadu_si512(src as *const __m512i);
        zmm_t1 = _mm512_loadu_si512((src as *const __m512i).add(1));
        zmm_t2 = _mm512_loadu_si512((src as *const __m512i).add(2));
        zmm_t3 = _mm512_loadu_si512((src as *const __m512i).add(3));

        z0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold16, 0x01);
        z1 = _mm512_clmulepi64_epi128(zmm_crc1, zmm_fold16, 0x01);
        z2 = _mm512_clmulepi64_epi128(zmm_crc2, zmm_fold16, 0x01);
        z3 = _mm512_clmulepi64_epi128(zmm_crc3, zmm_fold16, 0x01);

        zmm_crc0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold16, 0x10);
        zmm_crc1 = _mm512_clmulepi64_epi128(zmm_crc1, zmm_fold16, 0x10);
        zmm_crc2 = _mm512_clmulepi64_epi128(zmm_crc2, zmm_fold16, 0x10);
        zmm_crc3 = _mm512_clmulepi64_epi128(zmm_crc3, zmm_fold16, 0x10);

        zmm_crc0 = _mm512_xor_si512(z0, zmm_crc0);
        zmm_crc1 = _mm512_xor_si512(z1, zmm_crc1);
        zmm_crc2 = _mm512_xor_si512(z2, zmm_crc2);
        zmm_crc3 = _mm512_xor_si512(z3, zmm_crc3);

        zmm_crc0 = _mm512_xor_si512(zmm_crc0, zmm_t0);
        zmm_crc1 = _mm512_xor_si512(zmm_crc1, zmm_t1);
        zmm_crc2 = _mm512_xor_si512(zmm_crc2, zmm_t2);
        zmm_crc3 = _mm512_xor_si512(zmm_crc3, zmm_t3);

        _mm512_storeu_si512(dst as *mut __m512i, zmm_t0);
        _mm512_storeu_si512((dst as *mut __m512i).add(1), zmm_t1);
        _mm512_storeu_si512((dst as *mut __m512i).add(2), zmm_t2);
        _mm512_storeu_si512((dst as *mut __m512i).add(3), zmm_t3);
        len -= 256;
        src = src.add(256);
        dst = dst.add(256);
    }
    // zmm_crc[0,1,2,3] -> zmm_crc0
    z0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x01);
    zmm_crc0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x10);
    zmm_crc0 = _mm512_xor_si512(z0, zmm_crc0);
    zmm_crc0 = _mm512_xor_si512(zmm_crc0, zmm_crc1);

    z0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x01);
    zmm_crc0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x10);
    zmm_crc0 = _mm512_xor_si512(z0, zmm_crc0);
    zmm_crc0 = _mm512_xor_si512(zmm_crc0, zmm_crc2);

    z0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x01);
    zmm_crc0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x10);
    zmm_crc0 = _mm512_xor_si512(z0, zmm_crc0);
    zmm_crc0 = _mm512_xor_si512(zmm_crc0, zmm_crc3);

    // zmm_crc0 -> xmm_crc[0, 1, 2, 3]
    *xmm_crc0 = _mm512_extracti32x4_epi32(zmm_crc0, 0);
    *xmm_crc1 = _mm512_extracti32x4_epi32(zmm_crc0, 1);
    *xmm_crc2 = _mm512_extracti32x4_epi32(zmm_crc0, 2);
    *xmm_crc3 = _mm512_extracti32x4_epi32(zmm_crc0, 3);

    len_tmp - len  // return n bytes processed
}

#[target_feature(enable = "avx512f,avx512dq,avx512bw,avx512vl,vpclmulqdq")]
pub unsafe fn fold_16_vpclmulqdq_nocp(xmm_crc0: &mut __m128i, xmm_crc1: &mut __m128i,
    xmm_crc2: &mut __m128i, xmm_crc3: &mut __m128i, mut src: *const u8, mut len: usize,
    init_crc: __m128i, mut first: i32) -> usize {
    let len_tmp: usize = len;
    let (mut zmm_t0, mut zmm_t1, mut zmm_t2, mut zmm_t3): (__m512i, __m512i, __m512i, __m512i);
    let (mut zmm_crc0, mut zmm_crc1, mut zmm_crc2, mut zmm_crc3): (__m512i, __m512i, __m512i, __m512i);
    let (mut z0, mut z1, mut z2, mut z3): (__m512i, __m512i, __m512i, __m512i);
    let zmm_initial: __m512i = _mm512_zextsi128_si512(init_crc);
    let zmm_fold4: __m512i = _mm512_set4_epi32(
        0x00000001, 0x54442bd4, 0x00000001, 0xc6e41596_u32 as i32);
    let zmm_fold16: __m512i = _mm512_set4_epi32(
        0x00000001, 0x1542778a, 0x00000001, 0x322d1430);

    // zmm register init
    zmm_crc0 = _mm512_setzero_si512();
    zmm_t0 = _mm512_loadu_si512(src as *const __m512i);
    XOR_INITIAL!(zmm_t0, zmm_initial, first);
    zmm_crc1 = _mm512_loadu_si512((src as *const __m512i).add(1));
    zmm_crc2 = _mm512_loadu_si512((src as *const __m512i).add(2));
    zmm_crc3 = _mm512_loadu_si512((src as *const __m512i).add(3));

    /* already have intermediate CRC in xmm registers
        * fold4 with 4 xmm_crc to get zmm_crc0
    */
    zmm_crc0 = _mm512_inserti32x4(zmm_crc0, *xmm_crc0, 0);
    zmm_crc0 = _mm512_inserti32x4(zmm_crc0, *xmm_crc1, 1);
    zmm_crc0 = _mm512_inserti32x4(zmm_crc0, *xmm_crc2, 2);
    zmm_crc0 = _mm512_inserti32x4(zmm_crc0, *xmm_crc3, 3);
    z0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x01);
    zmm_crc0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x10);
    zmm_crc0 = _mm512_xor_si512(z0, zmm_crc0);
    zmm_crc0 = _mm512_xor_si512(zmm_crc0, zmm_t0);

    len -= 256;
    src = src.add(256);

    // fold-16 loops
    while len >= 256 {
        zmm_t0 = _mm512_loadu_si512(src as *const __m512i);
        zmm_t1 = _mm512_loadu_si512((src as *const __m512i).add(1));
        zmm_t2 = _mm512_loadu_si512((src as *const __m512i).add(2));
        zmm_t3 = _mm512_loadu_si512((src as *const __m512i).add(3));

        z0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold16, 0x01);
        z1 = _mm512_clmulepi64_epi128(zmm_crc1, zmm_fold16, 0x01);
        z2 = _mm512_clmulepi64_epi128(zmm_crc2, zmm_fold16, 0x01);
        z3 = _mm512_clmulepi64_epi128(zmm_crc3, zmm_fold16, 0x01);

        zmm_crc0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold16, 0x10);
        zmm_crc1 = _mm512_clmulepi64_epi128(zmm_crc1, zmm_fold16, 0x10);
        zmm_crc2 = _mm512_clmulepi64_epi128(zmm_crc2, zmm_fold16, 0x10);
        zmm_crc3 = _mm512_clmulepi64_epi128(zmm_crc3, zmm_fold16, 0x10);

        zmm_crc0 = _mm512_xor_si512(z0, zmm_crc0);
        zmm_crc1 = _mm512_xor_si512(z1, zmm_crc1);
        zmm_crc2 = _mm512_xor_si512(z2, zmm_crc2);
        zmm_crc3 = _mm512_xor_si512(z3, zmm_crc3);

        zmm_crc0 = _mm512_xor_si512(zmm_crc0, zmm_t0);
        zmm_crc1 = _mm512_xor_si512(zmm_crc1, zmm_t1);
        zmm_crc2 = _mm512_xor_si512(zmm_crc2, zmm_t2);
        zmm_crc3 = _mm512_xor_si512(zmm_crc3, zmm_t3);
        len -= 256;
        src = src.add(256);
    }
    // zmm_crc[0,1,2,3] -> zmm_crc0
    z0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x01);
    zmm_crc0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x10);
    zmm_crc0 = _mm512_xor_si512(z0, zmm_crc0);
    zmm_crc0 = _mm512_xor_si512(zmm_crc0, zmm_crc1);

    z0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x01);
    zmm_crc0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x10);
    zmm_crc0 = _mm512_xor_si512(z0, zmm_crc0);
    zmm_crc0 = _mm512_xor_si512(zmm_crc0, zmm_crc2);

    z0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x01);
    zmm_crc0 = _mm512_clmulepi64_epi128(zmm_crc0, zmm_fold4, 0x10);
    zmm_crc0 = _mm512_xor_si512(z0, zmm_crc0);
    zmm_crc0 = _mm512_xor_si512(zmm_crc0, zmm_crc3);

    // zmm_crc0 -> xmm_crc[0, 1, 2, 3]
    *xmm_crc0 = _mm512_extracti32x4_epi32(zmm_crc0, 0);
    *xmm_crc1 = _mm512_extracti32x4_epi32(zmm_crc0, 1);
    *xmm_crc2 = _mm512_extracti32x4_epi32(zmm_crc0, 2);
    *xmm_crc3 = _mm512_extracti32x4_epi32(zmm_crc0, 3);

    len_tmp - len  // return n bytes processed
}
