/* test_compress.rs - Test compress() and uncompress() using hello world string */

use crate::test_shared::*;
use std::ffi::{CStr, c_char, c_int};
use z::zbuild::z_uintmax_t;
use z::zlib::*;

unsafe extern "C" {
    fn strcpy(dst: *mut c_char, src: *const c_char) -> *mut c_char;
}

#[test]
fn compress_basic() {
    unsafe {
        let (mut compr, mut uncompr): ([u8; 128], [u8; 128]) = ([0; 128], [0; 128]);
        let (mut compr_len, mut uncompr_len): (z_uintmax_t, z_uintmax_t) = (size_of_val(&compr) as _, size_of_val(&uncompr) as _);
        let mut err: c_int;

        err = compress(compr.as_mut_ptr(), &mut compr_len, hello as *const u8, hello_len as _);
        assert_eq!(err, Z_OK);

        strcpy(uncompr.as_mut_ptr() as *mut c_char, c"garbage".as_ptr());

        err = uncompress(uncompr.as_mut_ptr(), &mut uncompr_len, compr.as_ptr(), compr_len);
        assert_eq!(err, Z_OK);

        assert_eq!(CStr::from_ptr(uncompr.as_mut_ptr() as _), CStr::from_ptr(hello));
    }
}
