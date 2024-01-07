/* test_aligned_alloc.rs - Test zng_alloc_aligned and zng_free_aligned */

use std::ffi::{c_uint, c_void};
use std::ptr::null_mut;
use z::zutil::*;

unsafe extern "C" {
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

unsafe extern "C" fn zng_calloc_unaligned(opaque: *mut c_void, items: c_uint, size: c_uint) -> *mut c_void {
    let mut pointer = calloc(1, (items * size) as usize + 2) as *mut u8;
    if pointer.is_null() {
        return pointer as *mut c_void;
    }
    /* Store whether or not our allocation is aligned */
    *pointer = ((pointer as u64 + 1) % 2 == 0) as u8;
    pointer = pointer.add(1);
    if *pointer != 0 {
        /* Return pointer that is off by one */
        pointer = pointer.add(1);
    }
    pointer as *mut c_void
}

unsafe extern "C" fn zng_cfree_unaligned(opaque: *mut c_void, ptr: *mut c_void) {
    let mut pointer = ptr as *mut u8;
    pointer = pointer.sub(1);
    /* Get whether or not our original memory pointer was aligned */
    if *pointer != 0 {
        /* Return original aligned pointer to free() */
        pointer = pointer.sub(1);
    }
    free(pointer as *mut c_void);
}

#[test]
fn zalloc_aligned_64() {
    unsafe {
        let return_ptr = zng_alloc_aligned(Some(zng_calloc_unaligned), null_mut(), 1, 100, 64);
        assert!(!return_ptr.is_null());
        assert_eq!(return_ptr as isize % 64, 0);
        zng_free_aligned(Some(zng_cfree_unaligned), null_mut(), return_ptr);
    }
}
