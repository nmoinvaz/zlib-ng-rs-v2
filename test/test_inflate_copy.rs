/* test_inflate_copy.rs - Test copying inflate stream */

use crate::test_data_p::*;
use std::ffi::{c_int, c_void};
use std::mem::zeroed;
use std::ptr::copy_nonoverlapping;
use z::zconf::{MAX_MEM_LEVEL, MAX_WBITS};
use z::zlib::*;

unsafe extern "C" {
    fn free(ptr: *mut c_void);
}

#[test]
fn copy_back_and_forth() {
    unsafe {
        let (mut d1_stream, mut d2_stream): (z_stream, z_stream) = (zeroed(), zeroed());
        let mut err: c_int;

        err = inflateInit2(&mut d1_stream, MAX_WBITS + 14);
        assert_eq!(err, Z_OK);
        err = inflateCopy(&mut d2_stream, &mut d1_stream);
        assert_eq!(err, Z_OK);
        err = inflateEnd(&mut d1_stream);
        assert_eq!(err, Z_OK);
        err = inflateCopy(&mut d1_stream, &mut d2_stream);
        assert_eq!(err, Z_OK);
        err = inflateEnd(&mut d1_stream);
        assert_eq!(err, Z_OK);
        err = inflateEnd(&mut d2_stream);
        assert_eq!(err, Z_OK);
    }
}

/* Copy an inflate stream halfway through a block, for both fixed (static
 * table) and dynamic (state->codes) blocks, and check that both the original
 * and the copy finish with the right output. */
unsafe fn inflate_copy_midstream(strategy: c_int, expected_btype: c_int) {
    let mut cstrm: z_stream = zeroed();
    let mut d1: z_stream = zeroed();
    let mut d2: z_stream = zeroed();
    let mut r#in: [u8; 4096] = [0; 4096];
    let mut comp: [u8; 8192] = [0; 8192];
    let mut out1: [u8; 4096] = [0; 4096];
    let mut out2: [u8; 4096] = [0; 4096];
    let (comp_len, produced): (u32, u32);

    let r#gen: *mut u8 = gen_text_data(size_of_val(&r#in));
    assert!(!r#gen.is_null());
    copy_nonoverlapping(r#gen, r#in.as_mut_ptr(), size_of_val(&r#in));
    free(r#gen as *mut c_void);

    assert_eq!(deflateInit2(&mut cstrm, Z_BEST_COMPRESSION, Z_DEFLATED, MAX_WBITS, MAX_MEM_LEVEL, strategy), Z_OK);
    cstrm.next_in = r#in.as_ptr();
    cstrm.avail_in = size_of_val(&r#in) as u32;
    cstrm.next_out = comp.as_mut_ptr();
    cstrm.avail_out = size_of_val(&comp) as u32;
    assert_eq!(deflate(&mut cstrm, Z_FINISH), Z_STREAM_END);
    comp_len = cstrm.total_out as u32;
    assert_eq!(deflateEnd(&mut cstrm), Z_OK);

    /* Verify first block type: 1 = fixed Huffman (static table),
     * 2 = dynamic Huffman (state->codes). */
    assert!(comp_len >= 3);
    assert_eq!(((comp[2] >> 1) & 3) as c_int, expected_btype);

    assert_eq!(inflateInit2(&mut d1, MAX_WBITS), Z_OK);
    d1.next_in = comp.as_ptr();
    d1.avail_in = comp_len;
    d1.next_out = out1.as_mut_ptr();
    d1.avail_out = (size_of_val(&out1) / 2) as u32;
    assert_eq!(inflate(&mut d1, Z_NO_FLUSH), Z_OK);
    assert!(d1.total_out > 0);
    assert!((d1.total_out as usize) < size_of_val(&r#in));

    assert_eq!(inflateCopy(&mut d2, &mut d1), Z_OK);
    produced = d1.total_out as u32;
    copy_nonoverlapping(out1.as_ptr(), out2.as_mut_ptr(), produced as usize);

    d1.avail_out = (size_of_val(&out1) - produced as usize) as u32;
    assert_eq!(inflate(&mut d1, Z_FINISH), Z_STREAM_END);
    assert_eq!(d1.total_out as usize, size_of_val(&r#in));
    assert_eq!(inflateEnd(&mut d1), Z_OK);

    /* The copy must not depend on the original anymore. */
    d2.next_out = out2.as_mut_ptr().add(produced as usize);
    d2.avail_out = (size_of_val(&out2) - produced as usize) as u32;
    assert_eq!(inflate(&mut d2, Z_FINISH), Z_STREAM_END);
    assert_eq!(d2.total_out as usize, size_of_val(&r#in));
    assert_eq!(inflateEnd(&mut d2), Z_OK);

    assert!(r#in == out1);
    assert!(r#in == out2);
}

#[test]
fn copy_midstream_fixed() {
    unsafe {
        inflate_copy_midstream(Z_FIXED, 1);
    }
}

#[test]
fn copy_midstream_dynamic() {
    unsafe {
        inflate_copy_midstream(Z_DEFAULT_STRATEGY, 2);
    }
}
