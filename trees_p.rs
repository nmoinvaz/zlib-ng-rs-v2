use crate::deflate::*;
use core::ffi::{c_int, c_uchar};

/* Constants */

pub const DIST_CODE_LEN: usize = 512;
/* see definition of array dist_code in trees.rs */

pub const MAX_BL_BITS: usize = 7;
/* Bit length codes must not exceed MAX_BL_BITS bits */

pub const REP_3_6: usize = 16;
/* repeat previous bit length 3-6 times (2 bits of repeat count) */

pub const REPZ_3_10: usize = 17;
/* repeat a zero length 3-10 times  (3 bits of repeat count) */

pub const REPZ_11_138: usize = 18;
/* repeat a zero length 11-138 times  (7 bits of repeat count) */

pub static extra_lbits: [c_int; LENGTH_CODES] /* extra bits for each length code */
    = [0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,5,5,5,5,0];

pub static extra_dbits: [c_int; D_CODES] /* extra bits for each distance code */
    = [0,0,0,0,1,1,2,2,3,3,4,4,5,5,6,6,7,7,8,8,9,9,10,10,11,11,12,12,13,13];

pub static extra_blbits: [c_int; BL_CODES] /* extra bits for each bit length code */
    = [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,2,3,7];

pub static bl_order: [c_uchar; BL_CODES]
    = [16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15];
 /* The lengths of the bit length codes are sent in order of decreasing
  * probability, to avoid transmitting the lengths for unused bit length codes.
  */
