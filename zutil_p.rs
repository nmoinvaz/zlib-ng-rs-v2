/* zutil_p.rs -- Private inline functions used internally in zlib-ng
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(all(feature = "have_posix_memalign", not(feature = "have_aligned_alloc")))]
use core::ffi::c_int;
use core::ffi::c_void;
#[cfg(all(feature = "have_posix_memalign", not(feature = "have_aligned_alloc")))]
use core::ptr::null_mut;

/* Function to allocate 16 or 64-byte aligned memory */
#[inline]
pub unsafe fn zng_alloc(#[allow(unused_mut)] mut size: usize) -> *mut c_void {
    #[cfg(feature = "have_aligned_alloc")]
    {
        unsafe extern "C" {
            fn aligned_alloc(align: usize, size: usize) -> *mut c_void;
        }
        /* Size must be a multiple of alignment */
        size = size.wrapping_add(64 - 1) & !(64 - 1);
        aligned_alloc(64, size) /* Defined in C11 */
    }
    #[cfg(all(feature = "have_posix_memalign", not(feature = "have_aligned_alloc")))]
    {
        unsafe extern "C" {
            fn posix_memalign(memptr: *mut *mut c_void, align: usize, size: usize) -> c_int;
        }
        let mut ptr: *mut c_void = null_mut();
        if posix_memalign(&mut ptr, 64, size) != 0 { null_mut() } else { ptr }
    }
    #[cfg(all(feature = "have__aligned_malloc", not(any(feature = "have_aligned_alloc", feature = "have_posix_memalign"))))]
    {
        unsafe extern "C" {
            fn _aligned_malloc(size: usize, align: usize) -> *mut c_void;
        }
        /* Fallback: Use MSVC extensions: _aligned_malloc() / _aligned_free() */
        _aligned_malloc(size, 64)
    }
    #[cfg(all(feature = "have_memalign", not(any(feature = "have_aligned_alloc", feature = "have_posix_memalign", feature = "have__aligned_malloc"))))]
    {
        unsafe extern "C" {
            fn memalign(align: usize, size: usize) -> *mut c_void;
        }
        /* Fallback: Use deprecated GNU extension: memalign() */
        memalign(64, size)
    }
    #[cfg(not(any(feature = "have_aligned_alloc", feature = "have_posix_memalign", feature = "have__aligned_malloc", feature = "have_memalign")))]
    {
        unsafe extern "C" {
            fn malloc(size: usize) -> *mut c_void;
        }
        /* Fallback: Use a normal allocation (On macOS, alignment is 16 bytes) */
        /* zlib-ng adjust allocations for [de]compression to be properly aligned */
        malloc(size)
    }
}

/* Function that can free aligned memory */
#[inline]
pub unsafe fn zng_free(ptr: *mut c_void) {
    unsafe extern "C" {
        #[cfg_attr(all(feature = "have__aligned_malloc", not(any(feature = "have_posix_memalign", feature = "have_aligned_alloc"))), link_name = "_aligned_free")]
        fn free(ptr: *mut c_void);
    }
    free(ptr);
}
