/* chunk_128bit_perm_idx_lut.rs - shared SSSE3/NEON/LSX permutation idx lut for use with chunkmemset family of functions.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub use crate::chunk_permute_table::*;

pub static perm_idx_lut: [lut_rem_pair; 13] = [
    pair(0, 1),       /* 3 */
    pair(0, 0),       /* don't care */
    pair(1 * 32, 1),  /* 5 */
    pair(2 * 32, 4),  /* 6 */
    pair(3 * 32, 2),  /* 7 */
    pair(0 * 32, 0),  /* don't care */
    pair(4 * 32, 7),  /* 9 */
    pair(5 * 32, 6),  /* 10 */
    pair(6 * 32, 5),  /* 11 */
    pair(7 * 32, 4),  /* 12 */
    pair(8 * 32, 3),  /* 13 */
    pair(9 * 32, 2),  /* 14 */
    pair(10 * 32, 1), /* 15 */
];
