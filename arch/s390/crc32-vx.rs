/*
 * Hardware-accelerated CRC-32 variants for Linux on z Systems
 *
 * Use the z/Architecture Vector Extension Facility to accelerate the
 * computing of bitreflected CRC-32 checksums.
 *
 * This CRC-32 implementation algorithm is bitreflected and processes
 * the least-significant bit first (Little-Endian).
 *
 * This code was originally written by Hendrik Brueckner
 * <brueckner@linux.vnet.ibm.com> for use in the Linux kernel and has been
 * relicensed under the zlib license.
 */

use crate::arch_functions::crc32_braid;
use core::arch::asm;
use core::ffi::c_uchar;
use core::ptr::copy_nonoverlapping;

/* The intrinsics of core::arch::s390x are not stable yet. A vector is the number that its register holds. */
type uv16qi = u128;
type uv2di = u128;

const fn uv2di(a: u64, b: u64) -> uv2di {
    (a as u128) << 64 | b as u128
}

#[inline]
#[target_feature(enable = "vector")]
unsafe fn vec_gfmsum_128(a: uv2di, b: uv2di) -> uv16qi {
    let r: uv16qi;
    asm!("vgfmg {r}, {a}, {b}", r = lateout(vreg) r, a = in(vreg) a, b = in(vreg) b, options(pure, nomem, nostack));
    r
}

#[inline]
#[target_feature(enable = "vector")]
unsafe fn vec_gfmsum_accum_128(a: uv2di, b: uv2di, c: uv16qi) -> uv16qi {
    let r: uv16qi;
    asm!("vgfmag {r}, {a}, {b}, {c}", r = lateout(vreg) r, a = in(vreg) a, b = in(vreg) b, c = in(vreg) c, options(pure, nomem, nostack));
    r
}

/* Zero-extend the two rightmost words. */
#[inline]
fn vec_unpackl(a: uv2di) -> uv2di {
    uv2di((a >> 32) as u32 as u64, a as u32 as u64)
}

/* Load 16 bytes in reverse order. */
#[inline]
unsafe fn load_le2be(buf: *const c_uchar) -> uv2di {
    (buf as *const u128).read_unaligned().swap_bytes()
}

#[target_feature(enable = "vector")]
unsafe fn crc32_le_vgfm_16(crc: u32, mut buf: *const u8, mut len: usize) -> u32 {
    /*
     * The CRC-32 constant block contains reduction constants to fold and
     * process particular chunks of the input data stream in parallel.
     *
     * For the CRC-32 variants, the constants are precomputed according to
     * these definitions:
     *
     *      R1 = [(x4*128+32 mod P'(x) << 32)]' << 1
     *      R2 = [(x4*128-32 mod P'(x) << 32)]' << 1
     *      R3 = [(x128+32 mod P'(x) << 32)]'   << 1
     *      R4 = [(x128-32 mod P'(x) << 32)]'   << 1
     *      R5 = [(x64 mod P'(x) << 32)]'       << 1
     *      R6 = [(x32 mod P'(x) << 32)]'       << 1
     *
     *      The bitreflected Barret reduction constant, u', is defined as
     *      the bit reversal of floor(x**64 / P(x)).
     *
     *      where P(x) is the polynomial in the normal domain and the P'(x) is the
     *      polynomial in the reversed (bitreflected) domain.
     *
     * CRC-32 (IEEE 802.3 Ethernet, ...) polynomials:
     *
     *      P(x)  = 0x04C11DB7
     *      P'(x) = 0xEDB88320
     */
    const r2r1: uv2di = uv2di(0x1C6E41596, 0x154442BD4);                               /* R2, R1 */
    const r4r3: uv2di = uv2di(0x0CCAA009E, 0x1751997D0);                               /* R4, R3 */
    const r5: uv2di = uv2di(0, 0x163CD6124);                                           /* R5 */
    const ru_poly: uv2di = uv2di(0, 0x1F7011641);                                      /* u' */
    const crc_poly: uv2di = uv2di(0, 0x1DB710641);                                     /* P'(x) << 1 */

    /*
     * Load the initial CRC value.
     *
     * The CRC value is loaded into the rightmost word of the
     * vector register and is later XORed with the LSB portion
     * of the loaded input data.
     */
    let mut v0: uv2di = crc as uv2di;

    /* Load a 64-byte data chunk and XOR with CRC */
    let mut v1: uv2di = load_le2be(buf);
    let mut v2: uv2di = load_le2be(buf.add(16));
    let mut v3: uv2di = load_le2be(buf.add(32));
    let mut v4: uv2di = load_le2be(buf.add(48));

    v1 ^= v0;
    buf = buf.add(64);
    len -= 64;

    while len >= 64 {
        /* Load the next 64-byte data chunk */
        let part1: uv16qi = load_le2be(buf);
        let part2: uv16qi = load_le2be(buf.add(16));
        let part3: uv16qi = load_le2be(buf.add(32));
        let part4: uv16qi = load_le2be(buf.add(48));

        /*
         * Perform a GF(2) multiplication of the doublewords in V1 with
         * the R1 and R2 reduction constants in V0.  The intermediate result
         * is then folded (accumulated) with the next data chunk in PART1 and
         * stored in V1. Repeat this step for the register contents
         * in V2, V3, and V4 respectively.
         */
        v1 = vec_gfmsum_accum_128(r2r1, v1, part1);
        v2 = vec_gfmsum_accum_128(r2r1, v2, part2);
        v3 = vec_gfmsum_accum_128(r2r1, v3, part3);
        v4 = vec_gfmsum_accum_128(r2r1, v4, part4);

        buf = buf.add(64);
        len -= 64;
    }

    /*
     * Fold V1 to V4 into a single 128-bit value in V1.  Multiply V1 with R3
     * and R4 and accumulating the next 128-bit chunk until a single 128-bit
     * value remains.
     */
    v1 = vec_gfmsum_accum_128(r4r3, v1, v2);
    v1 = vec_gfmsum_accum_128(r4r3, v1, v3);
    v1 = vec_gfmsum_accum_128(r4r3, v1, v4);

    while len >= 16 {
        /* Load next data chunk */
        v2 = load_le2be(buf);

        /* Fold next data chunk */
        v1 = vec_gfmsum_accum_128(r4r3, v1, v2);

        buf = buf.add(16);
        len -= 16;
    }

    /*
     * Prepare V0 for the next GF(2) multiplication: shift V0 by 8 bytes
     * to move R4 into the rightmost doubleword and set the leftmost
     * doubleword to 0x1.
     */
    v0 = r4r3 >> 64;
    v0 |= uv2di(1, 0);

    /*
     * Compute GF(2) product of V1 and V0.  The rightmost doubleword
     * of V1 is multiplied with R4.  The leftmost doubleword of V1 is
     * multiplied by 0x1 and is then XORed with rightmost product.
     * Implicitly, the intermediate leftmost product becomes padded
     */
    v1 = vec_gfmsum_128(v0, v1);

    /*
     * Now do the final 32-bit fold by multiplying the rightmost word
     * in V1 with R5 and XOR the result with the remaining bits in V1.
     *
     * To achieve this by a single VGFMAG, right shift V1 by a word
     * and store the result in V2 which is then accumulated.  Use the
     * vector unpack instruction to load the rightmost half of the
     * doubleword into the rightmost doubleword element of V1; the other
     * half is loaded in the leftmost doubleword.
     * The vector register with CONST_R5 contains the R5 constant in the
     * rightmost doubleword and the leftmost doubleword is zero to ignore
     * the leftmost product of V1.
     */
    v2 = v1 >> 32;
    v1 = vec_unpackl(v1);  /* Split rightmost doubleword */
    v1 = vec_gfmsum_accum_128(r5, v1, v2);

    /*
     * Apply a Barret reduction to compute the final 32-bit CRC value.
     *
     * The input values to the Barret reduction are the degree-63 polynomial
     * in V1 (R(x)), degree-32 generator polynomial, and the reduction
     * constant u.  The Barret reduction result is the CRC value of R(x) mod
     * P(x).
     *
     * The Barret reduction algorithm is defined as:
     *
     *    1. T1(x) = floor( R(x) / x^32 ) GF2MUL u
     *    2. T2(x) = floor( T1(x) / x^32 ) GF2MUL P(x)
     *    3. C(x)  = R(x) XOR T2(x) mod x^32
     *
     *  Note: The leftmost doubleword of vector register containing
     *  CONST_RU_POLY is zero and, thus, the intermediate GF(2) product
     *  is zero and does not contribute to the final result.
     */

    /* T1(x) = floor( R(x) / x^32 ) GF2MUL u */
    v2 = vec_unpackl(v1);
    v2 = vec_gfmsum_128(ru_poly, v2);

    /*
     * Compute the GF(2) product of the CRC polynomial with T1(x) in
     * V2 and XOR the intermediate result, T2(x), with the value in V1.
     * The final result is stored in word element 2 of V2.
     */
    v2 = vec_unpackl(v2);
    v2 = vec_gfmsum_accum_128(crc_poly, v2, v1);

    (v2 >> 32) as u32
}

const VX_MIN_LEN: usize = 64;
const VX_ALIGNMENT: usize = 16;
const VX_ALIGN_MASK: usize = VX_ALIGNMENT - 1;

pub unsafe fn crc32_s390_vx(mut crc: u32, mut buf: *const c_uchar, mut len: usize) -> u32 {
    let prealign: usize;
    let aligned: usize;
    let remaining: usize;

    if len < VX_MIN_LEN + VX_ALIGN_MASK {
        return crc32_braid(crc, buf, len);
    }

    if buf as usize & VX_ALIGN_MASK != 0 {
        prealign = VX_ALIGNMENT - (buf as usize & VX_ALIGN_MASK);
        len -= prealign;
        crc = crc32_braid(crc, buf, prealign);
        buf = buf.add(prealign);
    }
    aligned = len & !VX_ALIGN_MASK;
    remaining = len & VX_ALIGN_MASK;

    crc = crc32_le_vgfm_16(crc ^ 0xffffffff, buf, aligned) ^ 0xffffffff;

    if remaining != 0 {
        crc = crc32_braid(crc, buf.add(aligned), remaining);
    }

    crc
}

pub unsafe fn crc32_copy_s390_vx(mut crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    crc = crc32_s390_vx(crc, src, len);
    copy_nonoverlapping(src, dst, len);
    crc
}
