/* test_compress_bound.rs - Test compressBound() with small buffers */

use std::ffi::{c_int, c_void};
use z::zbuild::{z_size_t, z_uintmax_t};
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

const MAX_LENGTH: usize = 32;

unsafe fn estimate(level: i32) {
    let mut estimate_len: z_size_t;
    let uncompressed: *mut u8;
    let mut dest: [u8; 128] = [0; 128];
    let mut err: c_int;

    uncompressed = malloc(MAX_LENGTH) as *mut u8;
    assert!(!uncompressed.is_null());

    /* buffer with values for worst case compression */
    for j in 0..MAX_LENGTH {
        *uncompressed.add(j) = j as u8;
    }

    for i in 0..MAX_LENGTH as z_size_t {
        let mut dest_len: z_uintmax_t = size_of_val(&dest) as z_uintmax_t;

        /* calculate actual output length */
        estimate_len = compressBound(i as z_uintmax_t) as z_size_t;

        err = compress2(dest.as_mut_ptr(), &mut dest_len, uncompressed, i as z_uintmax_t, level);
        assert_eq!(err, Z_OK);
        assert!(estimate_len >= dest_len as z_size_t,
            "level: {}\nlength: {}", level, i);
    }

    free(uncompressed as *mut c_void);
}

#[test]
fn compress_bound_variant_estimate() {
    for level in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9] {
        unsafe { estimate(level) };
    }
}
