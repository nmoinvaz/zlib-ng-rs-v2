/* zutil_p.rs -- Private inline functions used internally in zlib-ng
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use core::ffi::c_void;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

// Zlib-ng's default alloc/free implementation, used unless
// application supplies its own alloc/free functions.
#[inline]
pub unsafe fn zng_alloc(size: usize) -> *mut c_void {
    malloc(size)
}

#[inline]
pub unsafe fn zng_free(ptr: *mut c_void) {
    free(ptr);
}
