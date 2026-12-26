pub const GF2_DIM: usize = 32; /* dimension of GF(2) vectors (length of CRC) */


#[inline]
pub unsafe fn gf2_matrix_times(mut mat: *const u32, mut vec: u32) -> u32 {
    let mut sum: u32 = 0;
    while vec != 0 {
        if vec & 1 != 0 {
            sum ^= *mat;
        }
        vec >>= 1;
        mat = mat.add(1);
    }
    sum
}
