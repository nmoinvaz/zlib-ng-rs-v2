/* inflate_p.rs -- Private inline functions and macros shared with more than one deflate method
 *
 */

use crate::zmemory::*;
use core::ptr::copy_nonoverlapping;
#[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
use core::ffi::c_uint;

/* Architecture-specific hooks. */
#[cfg(feature = "s390_dfltcc_inflate")]
pub(crate) use crate::dfltcc_inflate::*;
/* DFLTCC instructions require window to be page-aligned */
#[cfg(feature = "s390_dfltcc_inflate")]
macro_rules! PAD_WINDOW {
    ($bpos:expr) => { PAD_4096!($bpos) };
}
#[cfg(feature = "s390_dfltcc_inflate")]
pub const WINDOW_PAD_SIZE: usize = 4096;
#[cfg(feature = "s390_dfltcc_inflate")]
macro_rules! HINT_ALIGNED_WINDOW {
    ($p:expr) => { HINT_ALIGNED_4096!($p) };
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! PAD_WINDOW {
    ($bpos:expr) => { PAD_64!($bpos) };
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub const WINDOW_PAD_SIZE: usize = 64;
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! HINT_ALIGNED_WINDOW {
    ($p:expr) => { HINT_ALIGNED_64!($p) };
}
pub(crate) use {HINT_ALIGNED_WINDOW, PAD_WINDOW};
/* Adjust the window size for the arch-specific inflate code. */
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! INFLATE_ADJUST_WINDOW_SIZE {
    ($n:expr) => { $n };
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use INFLATE_ADJUST_WINDOW_SIZE;
/* Invoked at the end of inflateResetKeep(). Useful for initializing arch-specific extension blocks. */
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! INFLATE_RESET_KEEP_HOOK {
    ($strm:expr) => {};
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use INFLATE_RESET_KEEP_HOOK;
/* Invoked at the beginning of inflatePrime(). Useful for updating arch-specific buffers. */
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! INFLATE_PRIME_HOOK {
    ($strm:expr, $bits:expr, $value:expr) => {};
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use INFLATE_PRIME_HOOK;
/* Invoked at the beginning of each block. Useful for plugging arch-specific inflation code. */
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! INFLATE_TYPEDO_HOOK {
    ($inf_leave:lifetime, $strm:expr, $flush:expr, $ret:ident) => {};
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use INFLATE_TYPEDO_HOOK;
/* Returns whether zlib-ng should compute a checksum. Set to 0 if arch-specific inflation code already does that. */
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! INFLATE_NEED_CHECKSUM {
    ($strm:expr) => { true };
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use INFLATE_NEED_CHECKSUM;
/* Returns whether zlib-ng should update a window. Set to 0 if arch-specific inflation code already does that. */
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! INFLATE_NEED_UPDATEWINDOW {
    ($strm:expr) => { true };
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use INFLATE_NEED_UPDATEWINDOW;
/* Invoked at the beginning of inflateMark(). Useful for updating arch-specific pointers and offsets. */
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! INFLATE_MARK_HOOK {
    ($strm:expr) => {};
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use INFLATE_MARK_HOOK;
/* Invoked at the beginning of inflateSyncPoint(). Useful for performing arch-specific state checks. */
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! INFLATE_SYNC_POINT_HOOK {
    ($strm:expr) => {};
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use INFLATE_SYNC_POINT_HOOK;
/* Invoked at the beginning of inflateSetDictionary(). Useful for checking arch-specific window data. */
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! INFLATE_SET_DICTIONARY_HOOK {
    ($strm:expr, $dict:expr, $dict_len:expr) => {};
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use INFLATE_SET_DICTIONARY_HOOK;
/* Invoked at the beginning of inflateGetDictionary(). Useful for adjusting arch-specific window data. */
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! INFLATE_GET_DICTIONARY_HOOK {
    ($strm:expr, $dict:expr, $dict_len:expr) => {};
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use INFLATE_GET_DICTIONARY_HOOK;

/*
 *   Macros shared by inflate() and inflateBack()
 */

/* check macros for header crc */
#[cfg(not(feature = "no_gzip"))]
macro_rules! CRC_DO1_B {
    ($c:expr, $b:expr) => {
        $c = crate::crc32_braid_tbl::crc_table[(($c ^ ($b) as u32) & 0xff) as usize] ^ ($c >> 8)
    };
}
#[cfg(not(feature = "no_gzip"))]
pub(crate) use CRC_DO1_B;

#[cfg(not(feature = "no_gzip"))]
macro_rules! CRC2 {
    ($check:expr, $word:expr) => {
        let mut crc: u32 = !($check as u32);
        CRC_DO1_B!(crc, $word);
        CRC_DO1_B!(crc, ($word) >> 8);
        $check = !crc as c_ulong;
    };
}
#[cfg(not(feature = "no_gzip"))]
pub(crate) use CRC2;

#[cfg(not(feature = "no_gzip"))]
macro_rules! CRC4 {
    ($check:expr, $word:expr) => {
        let mut crc: u32 = !($check as u32);
        CRC_DO1_B!(crc, $word);
        CRC_DO1_B!(crc, ($word) >> 8);
        CRC_DO1_B!(crc, ($word) >> 16);
        CRC_DO1_B!(crc, ($word) >> 24);
        $check = !crc as c_ulong;
    };
}
#[cfg(not(feature = "no_gzip"))]
pub(crate) use CRC4;

/* Compiler optimization for bit accumulator on x86 architectures */
#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
pub type bits_t = u8;
#[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
pub type bits_t = c_uint;

/* Defines LOAD!() and RESTORE!() for the local variables of a function. */
macro_rules! state_macros {
    ($strm:ident, $state:ident, $next:ident, $put:ident, $have:ident, $left:ident, $hold:ident, $bits:ident) => {
        /* Load registers with state in inflate() for speed */
        macro_rules! LOAD {
            () => {
                $put = (*$strm).next_out;
                $left = (*$strm).avail_out;
                $next = (*$strm).next_in;
                $have = (*$strm).avail_in;
                $hold = (*$state).hold;
                $bits = (*$state).bits as bits_t;
            };
        }

        /* Restore state from registers in inflate() */
        macro_rules! RESTORE {
            () => {
                (*$strm).next_out = $put;
                (*$strm).avail_out = $left;
                (*$strm).next_in = $next;
                (*$strm).avail_in = $have;
                (*$state).hold = $hold;
                (*$state).bits = $bits as c_uint;
            };
        }
    };
}
pub(crate) use state_macros;

/* Defines the macros for a bit accumulator in local variables. The first argument is a dollar sign. */
/* Refill to have at least 56 bits in the bit accumulator */
macro_rules! REFILL {
    ($in:ident, $hold:ident, $bits:ident) => {
        $hold |= load_64_bits($in, $bits as u32);
        $in = $in.add(((63 ^ $bits) >> 3) as usize);
        $bits |= 56;
    };
}
pub(crate) use REFILL;

macro_rules! bit_macros {
    ($d:tt, $hold:ident, $bits:ident) => {
        /* Clear the input bit accumulator */
        macro_rules! INITBITS {
            () => {
                $hold = 0;
                $bits = 0;
            };
        }

        /* Ensure that there is at least n bits in the bit accumulator.  If there is
           not enough available input to do that, then return from inflate()/inflateBack(). */
        macro_rules! NEEDBITS {
            ($d n:expr) => {
                let u: c_uint = ($d n) as c_uint;
                while $bits < u as bits_t {
                    PULLBYTE!();
                }
            };
        }

        /* Return the low n bits of the bit accumulator (n < 16) */
        macro_rules! BITS {
            ($d n:expr) => {
                ($hold & ((1 << ($d n)) - 1))
            };
        }

        /* Remove n bits from the bit accumulator */
        macro_rules! DROPBITS {
            ($d n:expr) => {
                let u: c_uint = ($d n) as c_uint;
                $hold >>= u;
                $bits -= u as bits_t;
            };
        }

        /* Remove zero to seven bits as needed to go to a byte boundary */
        macro_rules! BYTEBITS {
            () => {
                $hold >>= $bits & 7;
                $bits -= $bits & 7;
            };
        }
    };
}
pub(crate) use bit_macros;

/* Set mode=BAD and prepare error message */
macro_rules! SET_BAD {
    ($state:expr, $strm:expr, $errmsg:expr) => {
        (*$state).mode = BAD;
        (*$strm).msg = $errmsg.as_ptr();
    };
}
pub(crate) use SET_BAD;

/* Huffman code table entry format for length/distance codes (op & 16 set):
 *   bits = code_bits + extra_bits (combined for single-shift decode)
 *   op   = 16 | code_bits
 *   val  = base value
 *
 * For literals (op == 0): bits = code_bits, val = literal byte
 */

/* Extract code size from a Huffman table entry */
macro_rules! CODE_BITS {
    ($here:expr) => {
        (if $here.op & 16 != 0 { $here.op & 15 } else { $here.bits }) as c_uint
    };
}

/* Extract extra bits count from a length/distance code entry */
macro_rules! CODE_EXTRA {
    ($here:expr) => {
        (if $here.op & 16 != 0 { $here.bits - ($here.op & 15) } else { 0 }) as c_uint
    };
}

/* Extract extra bits value from saved bit accumulator */
macro_rules! EXTRA_BITS {
    ($old:expr, $here:expr, $op:expr) => {
        ($old & ((1u64 << $here.bits) - 1)) >> ($op & MAX_BITS as c_uint)
    };
}

/* Build combined op field: preserves extra if not len/dist, else combines with code_bits */
macro_rules! COMBINE_OP {
    ($extra:expr, $code_bits:expr) => {
        (if $extra & 16 != 0 { $code_bits as c_uint | 16 } else { $extra }) as c_uchar
    };
}

/* Build combined bits field: code_bits + extra_bits from extra's low nibble for len/dist codes,
   else code_bits alone, so that an invalid code is reported once its own bits are available */
macro_rules! COMBINE_BITS {
    ($code_bits:expr, $extra:expr) => {
        (if $extra & 16 != 0 { $code_bits as c_uint + ($extra & 15) } else { $code_bits as c_uint }) as c_uchar
    };
}
pub(crate) use {CODE_BITS, CODE_EXTRA, COMBINE_BITS, COMBINE_OP, EXTRA_BITS};

/* Trace macros for debugging */
macro_rules! TRACE_LITERAL {
    ($val:expr) => {
        Tracecv!($val >= 0x20 && $val < 0x7f, "inflate:         literal '{}'\n", $val as u8 as char);
        Tracecv!($val < 0x20 || $val >= 0x7f, "inflate:         literal 0x{:02x}\n", $val);
    };
}
macro_rules! TRACE_LENGTH {
    ($len:expr) => {
        Tracevv!("inflate:         length {}\n", $len);
    };
}
macro_rules! TRACE_DISTANCE {
    ($dist:expr) => {
        Tracevv!("inflate:         distance {}\n", $dist);
    };
}
macro_rules! TRACE_END_OF_BLOCK {
    () => {
        Tracevv!("inflate:         end of block\n");
    };
}
pub(crate) use {TRACE_DISTANCE, TRACE_END_OF_BLOCK, TRACE_LENGTH, TRACE_LITERAL};

/* inflate_fast() executes at most two 8-byte refill reads per iteration: the
   first at the input position validated by the loop bound (advancing at most
   7 bytes), the second therefore ending at most 15 bytes past that position.
   The refill before the loop reads at the entry position and advances exactly
   7 bytes (entry guarantees bits < 8), so the first iteration stays within
   the same bound. */
pub const INFLATE_FAST_MIN_HAVE: u32 = 15;
pub const INFLATE_FAST_MIN_LEFT: u32 = 260; /* max output per token (258) + 2 */
pub const INFLATE_FAST_MIN_SAFE: u32 = 3; /* max unchecked literal writes per iteration */

/* Load 64 bits from IN and place the bytes at offset BITS in the result. */
#[inline(always)]
pub unsafe fn load_64_bits(r#in: *const u8, bits: u32) -> u64 {
    let chunk: u64 = zng_memread_8(r#in);
    Z_U64_FROM_LE!(chunk) << bits
}

/* Behave like chunkcopy, but avoid writing beyond of legal output. */
/* Inlining chunkcopy_safe into inflate_fast's safe variant helps small output buffers,
   but only clang on 64-bit ARM needs the hint. GCC already inlines it, and on x86-64
   inlining nearly doubles the safe variant for no gain. */
#[cfg_attr(target_arch = "aarch64", inline(always))]
#[cfg_attr(not(target_arch = "aarch64"), inline)]
pub unsafe fn chunkcopy_safe(mut out: *mut u8, mut from: *mut u8, mut len: usize, safe: *mut u8) -> *mut u8 {
    let safelen: usize = (safe as usize).wrapping_sub(out as usize);
    len = MIN!(len, safelen);
    let olap_src: bool = from >= out && from < out.wrapping_add(len);
    let olap_dst: bool = out >= from && out < from.wrapping_add(len);
    let mut tocopy: usize;

    /* For all cases without overlap, memcpy is ideal */
    if !(olap_src || olap_dst) {
        copy_nonoverlapping(from, out, len);
        return out.wrapping_add(len);
    }

    /* Complete overlap: Source == destination */
    if out == from {
        return out.wrapping_add(len);
    }

    /* We are emulating a self-modifying copy loop here. To do this in a way that doesn't produce undefined behavior,
     * we have to get a bit clever. First if the overlap is such that src falls between dst and dst+len, we can do the
     * initial bulk memcpy of the nonoverlapping region. Then, we can leverage the size of this to determine the safest
     * atomic memcpy size we can pick such that we have non-overlapping regions. This effectively becomes a safe look
     * behind or lookahead distance. */
    let non_olap_size: usize = ABS!((from as isize).wrapping_sub(out as isize)) as usize;

    /* So this doesn't give use a worst case scenario of function calls in a loop,
     * we want to instead break this down into copy blocks of fixed lengths
     *
     * TODO: The memcpy calls aren't inlined on architectures with strict memory alignment
     */
    while len != 0 {
        tocopy = MIN!(non_olap_size, len);
        len -= tocopy;

        while tocopy >= 16 {
            copy_nonoverlapping(from, out, 16);
            out = out.add(16);
            from = from.add(16);
            tocopy -= 16;
        }

        if tocopy >= 8 {
            copy_nonoverlapping(from, out, 8);
            out = out.add(8);
            from = from.add(8);
            tocopy -= 8;
        }

        if tocopy >= 4 {
            copy_nonoverlapping(from, out, 4);
            out = out.add(4);
            from = from.add(4);
            tocopy -= 4;
        }

        while tocopy != 0 {
            tocopy -= 1;
            *out = *from;
            out = out.add(1);
            from = from.add(1);
        }
    }

    out
}
