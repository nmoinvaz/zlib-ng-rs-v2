/* zutil_p.rs -- Private inline functions used internally in zlib-ng
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "have_posix_memalign")]
use core::ffi::c_int;
use core::ffi::c_void;
#[cfg(feature = "have_posix_memalign")]
use core::ptr::null_mut;

/* Function to allocate 16 or 64-byte aligned memory */
#[inline]
pub unsafe fn zng_alloc(size: usize) -> *mut c_void {
    #[cfg(feature = "have_posix_memalign")]
    {
        unsafe extern "C" {
            fn posix_memalign(memptr: *mut *mut c_void, align: usize, size: usize) -> c_int;
        }
        let mut ptr: *mut c_void = null_mut();
        if posix_memalign(&mut ptr, 64, size) != 0 { null_mut() } else { ptr }
    }
    #[cfg(all(windows, not(feature = "have_posix_memalign")))]
    {
        unsafe extern "C" {
            fn _aligned_malloc(size: usize, align: usize) -> *mut c_void;
        }
        _aligned_malloc(size, 64)
    }
    #[cfg(all(target_vendor = "apple", not(feature = "have_posix_memalign")))]
    {
        unsafe extern "C" {
            fn malloc(size: usize) -> *mut c_void;
        }
        malloc(size) /* MacOS always aligns to 16 bytes */
    }
    #[cfg(all(feature = "have_aligned_alloc", not(any(feature = "have_posix_memalign", windows, target_vendor = "apple"))))]
    {
        unsafe extern "C" {
            fn aligned_alloc(align: usize, size: usize) -> *mut c_void;
        }
        aligned_alloc(64, size)
    }
    #[cfg(not(any(feature = "have_posix_memalign", windows, target_vendor = "apple", feature = "have_aligned_alloc")))]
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
