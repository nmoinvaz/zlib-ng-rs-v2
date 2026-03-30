/* chunk_256bit_perm_idx_lut.rs - shared AVX512/AVX2/LASX permutation idx lut for use with chunkmemset family of functions.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
pub use crate::chunk_permute_table::*;

/* Populate don't cares so that this is a direct lookup (with some indirection into the permute table), because dist can
 * never be 0 - 2, we'll start with an offset, subtracting 3 from the input */
pub static perm_idx_lut: [lut_rem_pair; 29] = [
    pair(0, 2),                 /* 3 */
    pair(0, 0),                 /* don't care */
    pair(1 * 32, 2),            /* 5 */
    pair(2 * 32, 2),            /* 6 */
    pair(3 * 32, 4),            /* 7 */
    pair(0 * 32, 0),            /* don't care */
    pair(4 * 32, 5),            /* 9 */
    pair(5 * 32, 22),           /* 10 */
    pair(6 * 32, 21),           /* 11 */
    pair(7 * 32, 20),           /* 12 */
    pair(8 * 32, 6),            /* 13 */
    pair(9 * 32, 4),            /* 14 */
    pair(10 * 32, 2),           /* 15 */
    pair(0 * 32, 0),            /* don't care */
    pair(11 * 32, 15),          /* 17 */
    pair(11 * 32 + 16, 14),     /* 18 */
    pair(11 * 32 + 16 * 2, 13), /* 19 */
    pair(11 * 32 + 16 * 3, 12), /* 20 */
    pair(11 * 32 + 16 * 4, 11), /* 21 */
    pair(11 * 32 + 16 * 5, 10), /* 22 */
    pair(11 * 32 + 16 * 6, 9),  /* 23 */
    pair(11 * 32 + 16 * 7, 8),  /* 24 */
    pair(11 * 32 + 16 * 8, 7),  /* 25 */
    pair(11 * 32 + 16 * 9, 6),  /* 26 */
    pair(11 * 32 + 16 * 10, 5), /* 27 */
    pair(11 * 32 + 16 * 11, 4), /* 28 */
    pair(11 * 32 + 16 * 12, 3), /* 29 */
    pair(11 * 32 + 16 * 13, 2), /* 30 */
    pair(11 * 32 + 16 * 14, 1)  /* 31 */
];

pub static half_rem_vals: [u16; 13] = [
    1, 0, 1, 4, 2, 0, 7, 6, 5, 4, 3, 2, 1
];
