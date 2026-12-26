/* test_crc32_combine.rs - Verify crc32_combine() / crc32_combine_gen() / crc32_combine_op() */

use z::zconf::z_off_t;
use z::zlib::*;

/* crc32_combine_gen() returns a zero operator for a negative length. crc32_combine_op() must return
 * for it instead of looping in multmodp(). */
#[test]
fn combine_op_zero() {
    unsafe {
        let op: u32 = crc32_combine_gen(-1) as u32;
        assert_eq!(op, 0);
        assert_eq!(crc32_combine_op(0x12345678, 0x9abcdef0, op as _), 0);
    }
}

/* crc32_combine() equals crc32_combine_op() with the operator from crc32_combine_gen(). */
#[test]
fn combine_gen_op() {
    unsafe {
        let lens: [z_off_t; 8] = [0, 1, 2, 7, 128, 4096, 65536, 0x7fffffff];
        for i in 0..lens.len() {
            let combined: u32 = crc32_combine(0x12345678, 0x9abcdef0, lens[i] as _) as u32;
            let op: u32 = crc32_combine_gen(lens[i] as _) as u32;
            assert_eq!(crc32_combine_op(0x12345678, 0x9abcdef0, op as _) as u32, combined);
        }
    }
}
