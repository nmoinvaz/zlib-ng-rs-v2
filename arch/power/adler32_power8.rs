/* Adler32 for POWER8 using VSX instructions.
 * Copyright (C) 2020 IBM Corporation
 * Author: Rogerio Alves <rcardoso@linux.ibm.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * Calculate adler32 checksum for 16 bytes at once using POWER8+ VSX (vector)
 * instructions.
 *
 * If adler32 do 1 byte at time on the first iteration s1 is s1_0 (_n means
 * iteration n) is the initial value of adler - at start  _0 is 1 unless
 * adler initial value is different than 1. So s1_1 = s1_0 + c[0] after
 * the first calculation. For the iteration s1_2 = s1_1 + c[1] and so on.
 * Hence, for iteration N, s1_N = s1_(N-1) + c[N] is the value of s1 on
 * after iteration N.
 *
 * Therefore, for s2 and iteration N, s2_N = s2_0 + N*s1_N + N*c[0] +
 * N-1*c[1] + ... + c[N]
 *
 * In a more general way:
 *
 * s1_N = s1_0 + sum(i=1 to N)c[i]
 * s2_N = s2_0 + N*s1 + sum (i=1 to N)(N-i+1)*c[i]
 *
 * Where s1_N, s2_N are the values for s1, s2 after N iterations. So if we
 * can process N-bit at time we can do this at once.
 *
 * Since VSX can support 16-bit vector instructions, we can process
 * 16-bit at time using N = 16 we have:
 *
 * s1 = s1_16 = s1_(16-1) + c[16] = s1_0 + sum(i=1 to 16)c[i]
 * s2 = s2_16 = s2_0 + 16*s1 + sum(i=1 to 16)(16-i+1)*c[i]
 *
 * After the first iteration we calculate the adler32 checksum for 16 bytes.
 *
 * For more background about adler32 please check the RFC:
 * https://www.ietf.org/rfc/rfc1950.txt
 */

use crate::adler32_p::*;
use crate::zutil::*;
use core::arch::asm;
use core::ffi::{c_int, c_uchar};

macro_rules! DO1 {
    ($s1:ident, $s2:ident, $buf:ident, $i:expr) => {
        $s1 += *$buf.add($i) as u32;
        $s2 += $s1;
    };
}
macro_rules! DO2 {
    ($s1:ident, $s2:ident, $buf:ident, $i:expr) => { DO1!($s1, $s2, $buf, $i); DO1!($s1, $s2, $buf, $i + 1); };
}
macro_rules! DO4 {
    ($s1:ident, $s2:ident, $buf:ident, $i:expr) => { DO2!($s1, $s2, $buf, $i); DO2!($s1, $s2, $buf, $i + 2); };
}
macro_rules! DO8 {
    ($s1:ident, $s2:ident, $buf:ident, $i:expr) => { DO4!($s1, $s2, $buf, $i); DO4!($s1, $s2, $buf, $i + 4); };
}
macro_rules! DO16 {
    ($s1:ident, $s2:ident, $buf:ident) => { DO8!($s1, $s2, $buf, 0); DO8!($s1, $s2, $buf, 8); };
}

type vector = [u32; 4];

fn vec_add(a: vector, b: vector) -> vector {
    core::array::from_fn(|i| a[i].wrapping_add(b[i]))
}

fn vec_and(a: vector, b: vector) -> vector {
    core::array::from_fn(|i| a[i] & b[i])
}

/* Vector across sum unsigned int (saturate).  */
#[inline]
fn vec_sumsu(mut a: vector, mut b: vector) -> vector {
    b = [a[2], a[3], a[0], a[1]];
    b = vec_add(b, a);
    a = [b[1], b[2], b[3], b[0]];
    a = vec_add(a, b);

    a
}

/* Sum up n chunks of 16 bytes. */
#[inline]
unsafe fn vec_sum_chunks(
    mut buf: *const c_uchar,
    n: c_int,
    vs1: &mut vector,
    vs2: &mut vector,
    vs1_save: &mut vector,
    vsum1: &mut vector,
    vsum2: &mut vector,
) -> *const c_uchar {
    let v_mul: [u8; 16] = [16, 15, 14, 13, 12, 11, 10, 9, 8, 7,
         6, 5, 4, 3, 2, 1];

    asm!(
        "vspltisw 0, 0",
        "lxvd2x 33, 0, {v_mul}",
        "lxvd2x 34, 0, {vs1}",
        "lxvd2x 35, 0, {vs2}",
        "lxvd2x 36, 0, {vs1_save}",
        "mtctr {n}",
        "2:",
        "lxvd2x 37, 0, {buf}",
        "vsum4ubs 6, 5, 0", /* sum(i=1 to 16) buf[i].  */
        /* sum(i=1 to 16) buf[i]*(16-i+1).  */
        "vmsumubm 7, 5, 1, 0",
        /* Save vs1.  */
        "vadduwm 4, 4, 2",
        /* Accumulate the sums.  */
        "vadduwm 2, 6, 2",
        "vadduwm 3, 7, 3",
        "addi {buf}, {buf}, 16",
        "bdnz 2b",
        "stxvd2x 34, 0, {vs1}",
        "stxvd2x 35, 0, {vs2}",
        "stxvd2x 36, 0, {vs1_save}",
        "stxvd2x 38, 0, {vsum1}",
        "stxvd2x 39, 0, {vsum2}",
        v_mul = in(reg) v_mul.as_ptr(),
        vs1 = in(reg) vs1.as_mut_ptr(),
        vs2 = in(reg) vs2.as_mut_ptr(),
        vs1_save = in(reg) vs1_save.as_mut_ptr(),
        vsum1 = in(reg) vsum1.as_mut_ptr(),
        vsum2 = in(reg) vsum2.as_mut_ptr(),
        n = in(reg) n as usize,
        buf = inout(reg_nonzero) buf,
        out("v0") _,
        out("v1") _,
        out("v2") _,
        out("v3") _,
        out("v4") _,
        out("v5") _,
        out("v6") _,
        out("v7") _,
        out("ctr") _,
        options(nostack),
    );
    buf
}

pub unsafe fn adler32_power8(adler: u32, mut buf: *const c_uchar, mut len: usize) -> u32 {
    let mut s1: u32 = adler & 0xffff;
    let mut s2: u32 = (adler >> 16) & 0xffff;

    /* in case user likes doing a byte at a time, keep it fast */
    if UNLIKELY(len == 1) {
        return adler32_len_1(s1, buf, s2);
    }

    /* If buffer is empty or len=0 we need to return adler initial value.  */
    if UNLIKELY(buf.is_null()) {
        return 1;
    }

    /* This is faster than VSX code for len < 64.  */
    if len < 64 {
        while len >= 16 {
            len -= 16;
            DO16!(s1, s2, buf);
            buf = buf.add(16);
        }
    } else {
        /* Use POWER VSX instructions for len >= 64. */
        let v_zeros: vector = [0; 4];
        let vsh: u32 = 4;
        let vmask: vector = [0xffffffff, 0x0, 0x0, 0x0];
        let mut vs1: vector = [0; 4];
        let mut vs2: vector = [0; 4];
        let mut vs1_save: vector = [0; 4];
        let (mut vsum1, mut vsum2): (vector, vector) = (v_zeros, v_zeros);
        let mut n: c_int;

        vs1[0] = s1;
        vs2[0] = s2;

        /* Do length bigger than NMAX in blocks of NMAX size.  */
        while len >= NMAX as usize {
            len -= NMAX as usize;
            n = NMAX as c_int / 16;
            buf = vec_sum_chunks(buf, n, &mut vs1, &mut vs2, &mut vs1_save, &mut vsum1, &mut vsum2);
            /* Once each block of NMAX size.  */
            vs1 = vec_sumsu(vs1, vsum1);
            vs1_save = vs1_save.map(|x| x << vsh); /* 16*vs1_save.  */
            vs2 = vec_add(vs1_save, vs2);
            vs2 = vec_sumsu(vs2, vsum2);

            /* vs1[0] = (s1_i + sum(i=1 to 16)buf[i]) mod 65521.  */
            vs1[0] = vs1[0] % BASE;
            /* vs2[0] = s2_i + 16*s1_save +
               sum(i=1 to 16)(16-i+1)*buf[i] mod 65521.  */
            vs2[0] = vs2[0] % BASE;

            vs1 = vec_and(vs1, vmask);
            vs2 = vec_and(vs2, vmask);
            vs1_save = v_zeros;
        }

        /* len is less than NMAX one modulo is needed.  */
        if len >= 16 {
            n = (len / 16) as c_int;
            len %= 16;
            buf = vec_sum_chunks(buf, n, &mut vs1, &mut vs2, &mut vs1_save, &mut vsum1, &mut vsum2);
            /* Since the size will be always less than NMAX we do this once.  */
            vs1 = vec_sumsu(vs1, vsum1);
            vs1_save = vs1_save.map(|x| x << vsh); /* 16*vs1_save.  */
            vs2 = vec_add(vs1_save, vs2);
            vs2 = vec_sumsu(vs2, vsum2);
        }
        /* Copy result back to s1, s2 (mod 65521).  */
        s1 = vs1[0] % BASE;
        s2 = vs2[0] % BASE;
    }

    /* Process tail (len < 16).and return  */
    adler32_len_16(s1, buf, len, s2)
}
