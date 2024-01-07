/* zutil_p.rs -- Private inline functions used internally in zlib-ng
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(all(feature = "have_posix_memalign", not(feature = "have_aligned_alloc")))]
use core::ffi::c_int;
use core::ffi::c_void;
use core::ptr::copy_nonoverlapping;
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
    #[cfg(all(windows, not(any(feature = "have_aligned_alloc", feature = "have_posix_memalign"))))]
    {
        unsafe extern "C" {
            fn _aligned_malloc(size: usize, align: usize) -> *mut c_void;
        }
        _aligned_malloc(size, 64)
    }
    #[cfg(all(target_vendor = "apple", not(any(feature = "have_aligned_alloc", feature = "have_posix_memalign"))))]
    {
        unsafe extern "C" {
            fn malloc(size: usize) -> *mut c_void;
        }
        /* Fallback for when posix_memalign and aligned_alloc are not available.
         * On macOS, it always aligns to 16 bytes. */
        malloc(size)
    }
    #[cfg(not(any(feature = "have_aligned_alloc", feature = "have_posix_memalign", windows, target_vendor = "apple")))]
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

/* Use memcpy instead of memcmp to avoid older compilers not converting memcmp calls to
   unaligned comparisons when unaligned access is supported. */
#[inline]
pub unsafe fn zng_memcmp_2(src0: *const u8, src1: *const u8) -> i32 {
    let mut src0_cmp: u16 = 0;
    let mut src1_cmp: u16 = 0;

    copy_nonoverlapping(src0, &raw mut src0_cmp as *mut u8, size_of_val(&src0_cmp));
    copy_nonoverlapping(src1, &raw mut src1_cmp as *mut u8, size_of_val(&src1_cmp));

    (src0_cmp != src1_cmp) as i32
}

#[inline]
pub unsafe fn zng_memcmp_4(src0: *const u8, src1: *const u8) -> i32 {
    let mut src0_cmp: u32 = 0;
    let mut src1_cmp: u32 = 0;

    copy_nonoverlapping(src0, &raw mut src0_cmp as *mut u8, size_of_val(&src0_cmp));
    copy_nonoverlapping(src1, &raw mut src1_cmp as *mut u8, size_of_val(&src1_cmp));

    (src0_cmp != src1_cmp) as i32
}

#[inline]
pub unsafe fn zng_memcmp_8(src0: *const u8, src1: *const u8) -> i32 {
    let mut src0_cmp: u64 = 0;
    let mut src1_cmp: u64 = 0;

    copy_nonoverlapping(src0, &raw mut src0_cmp as *mut u8, size_of_val(&src0_cmp));
    copy_nonoverlapping(src1, &raw mut src1_cmp as *mut u8, size_of_val(&src1_cmp));

    (src0_cmp != src1_cmp) as i32
}
