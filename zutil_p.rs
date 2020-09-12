/* zutil_p.rs -- Private inline functions used internally in zlib-ng
 *
 */

use core::ffi::c_void;

/* Function to allocate 16 or 64-byte aligned memory */
#[inline]
pub unsafe fn zng_alloc(size: usize) -> *mut c_void {
    #[cfg(windows)]
    {
        unsafe extern "C" {
            fn _aligned_malloc(size: usize, align: usize) -> *mut c_void;
        }
        _aligned_malloc(size, 64)
    }
    #[cfg(target_vendor = "apple")]
    {
        unsafe extern "C" {
            fn malloc(size: usize) -> *mut c_void;
        }
        malloc(size) /* MacOS always aligns to 16 bytes */
    }
    #[cfg(not(any(windows, target_vendor = "apple")))]
    {
        unsafe extern "C" {
            fn memalign(align: usize, size: usize) -> *mut c_void;
        }
        memalign(64, size)
    }
}

/* Function that can free aligned memory */
#[inline]
pub unsafe fn zng_free(ptr: *mut c_void) {
    unsafe extern "C" {
        #[cfg_attr(windows, link_name = "_aligned_free")]
        fn free(ptr: *mut c_void);
    }
    free(ptr);
}
