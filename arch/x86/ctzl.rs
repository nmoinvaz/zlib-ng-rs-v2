use core::ffi::c_ulong;

/* ctzl
 *  - For 0, the result is undefined
 *  - On the x86 architecture, it is typically implemented using BSF
 *  - the equivalent intrinsic on MSC is _BitScanForward
 *
 * _tzcnt_u32
 *  - For 0, the result is the size of the operand
 *  - On processors that do not support TZCNT, the instruction byte encoding is executed as BSF. In this case the result for 0
 *    is undefined.
 *  - Performance:
 *    + AMD: The reciprocal throughput for TZCNT is 2 vs 3 for BSF
 *    + Intel: On modern Intel CPUs (Haswell), the performance of TZCNT is equivalent to BSF
 *    Reference: http://www.agner.org/optimize/instruction_tables.pdf
*/
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline(always)]
pub unsafe fn ctzl(value: c_ulong) -> c_ulong {
    #[cfg(target_arch = "x86")]
    use core::arch::x86::_tzcnt_u32;
    #[cfg(target_arch = "x86_64")]
    use core::arch::x86_64::_tzcnt_u32;
    _tzcnt_u32(value)
}
#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
#[inline(always)]
pub unsafe fn ctzl(value: c_ulong) -> c_ulong {
    value.trailing_zeros() as c_ulong
}
