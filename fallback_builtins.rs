/* Count trailing zeros (CTZ) functions with portable fallback.
 *
 * Predicate: Input must be non-zero. The result is undefined for zero input because
 * BSF and TZCNT have different behavior for zero. TZCNT returns operand size for zero
 * and BSF leaves destination undefined. */

#[inline(always)]
pub unsafe fn zng_ctz32(value: u32) -> u32 {
    Assert!(value != 0, c"Invalid input value: 0");
    /* tzcnt falls back to bsf on cpus without BMI1, and is equal or faster on all x86 cpus. */
    #[cfg(all(target_env = "msvc", feature = "x86_features", target_arch = "x86"))]
    return core::arch::x86::_tzcnt_u32(value);
    #[cfg(all(target_env = "msvc", feature = "x86_features", target_arch = "x86_64"))]
    return core::arch::x86_64::_tzcnt_u32(value);
    #[cfg(not(all(target_env = "msvc", feature = "x86_features")))]
    value.trailing_zeros()
}

#[inline(always)]
pub unsafe fn zng_ctz64(value: u64) -> u32 {
    Assert!(value != 0, c"Invalid input value: 0");
    /* tzcnt falls back to bsf on cpus without BMI1, and is equal or faster on all x86 cpus. */
    #[cfg(all(target_env = "msvc", feature = "x86_features", target_arch = "x86_64"))]
    return core::arch::x86_64::_tzcnt_u64(value) as u32;
    #[cfg(all(target_env = "msvc", not(target_pointer_width = "64")))]
    {
        /* De Bruijn CTZ for 64-bit values */
        static debruijn_ctz64: [u8; 64] = [
            63, 0, 1, 52, 2, 6, 53, 26, 3, 37, 40, 7, 33, 54, 47, 27,
            61, 4, 38, 45, 43, 41, 21, 8, 23, 34, 58, 55, 48, 17, 28, 10,
            62, 51, 5, 25, 36, 39, 32, 46, 60, 44, 42, 20, 22, 57, 16, 9,
            50, 24, 35, 31, 59, 19, 56, 15, 49, 30, 18, 14, 29, 13, 12, 11,
        ];
        let lsb: u64 = value & (!value).wrapping_add(1);
        return debruijn_ctz64[(lsb.wrapping_mul(0x045FBAC7992A70DA) >> 58) as usize] as u32;
    }
    #[cfg(not(all(target_env = "msvc", any(not(target_pointer_width = "64"), all(feature = "x86_features", target_arch = "x86_64")))))]
    value.trailing_zeros()
}

/* Count leading zeros (CLZ) functions with portable fallback.
 *
 * Predicate: Input must be non-zero. The result is undefined for zero input because
 * __builtin_clz, BSR, and LZCNT all have undefined/different behavior for zero. LZCNT
 * returns operand size for zero, BSR leaves destination undefined, and __builtin_clz
 * is explicitly undefined per GCC/Clang docs. */

#[inline(always)]
pub unsafe fn zng_clz32(value: u32) -> u32 {
    Assert!(value != 0, c"Invalid input value: 0");
    value.leading_zeros()
}

#[inline(always)]
pub unsafe fn zng_clz64(value: u64) -> u32 {
    Assert!(value != 0, c"Invalid input value: 0");
    value.leading_zeros()
}

/* Byte-position of the first differing byte in a native-endian XOR diff,
 * using CTZ on little-endian and CLZ on big-endian to avoid a byte-swap. */
#[allow(dead_code)]
#[inline(always)]
pub unsafe fn zng_first_diff_byte32(diff: u32) -> u32 {
    if cfg!(target_endian = "big") { zng_clz32(diff) / 8 } else { zng_ctz32(diff) / 8 }
}

#[inline(always)]
pub unsafe fn zng_first_diff_byte64(diff: u64) -> u32 {
    if cfg!(target_endian = "big") { zng_clz64(diff) / 8 } else { zng_ctz64(diff) / 8 }
}

/* Builds a mask of the first n bytes (1..8) so an XOR diff can be tested for
 * a leading n-byte match with a single AND. */
#[inline(always)]
pub const fn zng_first_bytes_mask64(n: u32) -> u64 {
    if cfg!(target_endian = "big") {
        u64::MAX << ((8 - n) * 8)
    } else {
        u64::MAX >> ((8 - n) * 8)
    }
}

#[inline(always)]
pub fn zng_bitreverse16(value: u16) -> u16 {
    #[cfg(not(target_env = "msvc"))]
    return value.reverse_bits();
    #[cfg(target_env = "msvc")]
    {
        /* Bit reversal for 8-bit values using multiplication method */
        macro_rules! bitrev8 {
            ($value:expr) => {
                (((($value) as u8 as u64 * 0x80200802) & 0x0884422110).wrapping_mul(0x0101010101) >> 32) as u8
            };
        }
        /* General purpose bit reversal for 16-bit values */
        bitrev8!(value >> 8) as u16 | (bitrev8!(value) as u16) << 8
    }
}
