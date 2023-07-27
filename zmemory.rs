/* zmemory.rs -- Private inline functions used internally in zlib-ng
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[inline(always)]
pub unsafe fn zng_memread_2(ptr: *const u8) -> u16 {
    (ptr as *const u16).read_unaligned()
}

#[inline(always)]
pub unsafe fn zng_memread_4(ptr: *const u8) -> u32 {
    (ptr as *const u32).read_unaligned()
}

#[inline(always)]
pub unsafe fn zng_memread_8(ptr: *const u8) -> u64 {
    (ptr as *const u64).read_unaligned()
}

#[inline(always)]
pub unsafe fn zng_memwrite_2(ptr: *mut u8, val: u16) {
    (ptr as *mut u16).write_unaligned(val);
}

#[inline(always)]
pub unsafe fn zng_memwrite_4(ptr: *mut u8, val: u32) {
    (ptr as *mut u32).write_unaligned(val);
}

#[inline(always)]
pub unsafe fn zng_memwrite_8(ptr: *mut u8, val: u64) {
    (ptr as *mut u64).write_unaligned(val);
}

/* Use zng_memread_* instead of memcmp to avoid older compilers not converting memcmp
   calls to unaligned comparisons when unaligned access is supported. */
#[inline(always)]
pub unsafe fn zng_memcmp_2(src0: *const u8, src1: *const u8) -> i32 {
    (zng_memread_2(src0) != zng_memread_2(src1)) as i32
}

#[inline(always)]
pub unsafe fn zng_memcmp_4(src0: *const u8, src1: *const u8) -> i32 {
    (zng_memread_4(src0) != zng_memread_4(src1)) as i32
}

#[inline(always)]
pub unsafe fn zng_memcmp_8(src0: *const u8, src1: *const u8) -> i32 {
    (zng_memread_8(src0) != zng_memread_8(src1)) as i32
}
