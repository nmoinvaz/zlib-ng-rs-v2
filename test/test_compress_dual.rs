/* test_compress_dual.rs - Test linking against both zlib and zlib-ng */

use crate::test_shared::*;
use std::ffi::{CStr, c_char, c_int, c_uchar, c_ulong};

const Z_OK: c_int = 0;

#[link(name = "z")]
unsafe extern "C" {
    fn compress(dest: *mut c_uchar, destLen: *mut c_ulong, source: *const c_uchar, sourceLen: c_ulong) -> c_int;
    fn uncompress(dest: *mut c_uchar, destLen: *mut c_ulong, source: *const c_uchar, sourceLen: c_ulong) -> c_int;
}

unsafe extern "C" {
    fn strcpy(dst: *mut c_char, src: *const c_char) -> *mut c_char;
}

#[test]
fn compress_basic_zlib() {
    unsafe {
        let (mut compr, mut uncompr): ([u8; 128], [u8; 128]) = ([0; 128], [0; 128]);
        let (mut compr_len, mut uncompr_len): (c_ulong, c_ulong) = (size_of_val(&compr) as _, size_of_val(&uncompr) as _);
        let mut err: c_int;

        err = compress(compr.as_mut_ptr(), &mut compr_len, hello as *const c_uchar, hello_len as _);
        assert_eq!(err, Z_OK);

        strcpy(uncompr.as_mut_ptr() as *mut c_char, c"garbage".as_ptr());

        err = uncompress(uncompr.as_mut_ptr(), &mut uncompr_len, compr.as_ptr(), compr_len);
        assert_eq!(err, Z_OK);

        assert_eq!(CStr::from_ptr(uncompr.as_mut_ptr() as _), CStr::from_ptr(hello));
    }
}
