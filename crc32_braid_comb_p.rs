use crate::crc32_braid_p::POLY;
use crate::zconf::z_off64_t;
use core::ffi::c_uint;

/*
  Return a(x) multiplied by b(x) modulo p(x), where p(x) is the CRC polynomial,
  reflected. For speed, this requires that a not be zero.
 */
pub fn multmodp(a: u32, mut b: u32) -> u32 {
    let (mut m, mut p): (u32, u32);

    m = 1 << 31;
    p = 0;
    loop {
        if a & m != 0 {
            p ^= b;
            if a & (m - 1) == 0 {
                break;
            }
        }
        m >>= 1;
        b = if b & 1 != 0 { (b >> 1) ^ POLY } else { b >> 1 };
    }
    p
}

/*
  Return x^(n * 2^k) modulo p(x). Requires that x2n_table[] has been
  initialized.
 */
pub fn x2nmodp(mut n: z_off64_t, mut k: c_uint, x2n_table: &[u32; 32]) -> u32 {
    let mut p: u32;

    p = 1 << 31; /* x^0 == 1 */
    while n != 0 {
        if n & 1 != 0 {
            p = multmodp(x2n_table[(k & 31) as usize], p);
        }
        n >>= 1;
        k = k.wrapping_add(1);
    }
    p
}
