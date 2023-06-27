/* inflate_p.rs -- Private inline functions and macros shared with more than one deflate method
 *
 */

use core::ptr::copy_nonoverlapping;

/* Architecture-specific hooks. */
#[cfg(feature = "s390_dfltcc_inflate")]
pub(crate) use crate::dfltcc_inflate::*;
/* Memory management for the inflate state. Useful for allocating arch-specific extension blocks. */
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! ZALLOC_INFLATE_STATE {
    ($strm:expr) => { ZALLOC!($strm, 1, size_of::<inflate_state>()) as *mut inflate_state };
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use ZALLOC_INFLATE_STATE;
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! ZFREE_STATE {
    ($strm:expr, $addr:expr) => { ZFREE!($strm, $addr) };
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use ZFREE_STATE;
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! ZCOPY_INFLATE_STATE {
    ($dst:expr, $src:expr) => { copy_nonoverlapping($src as *const c_uchar, $dst as *mut c_uchar, size_of::<inflate_state>()) };
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use ZCOPY_INFLATE_STATE;
/* Memory management for the window. Useful for allocation the aligned window. */
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! ZALLOC_WINDOW {
    ($strm:expr, $items:expr, $size:expr) => { ZALLOC!($strm, $items, $size) };
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use ZALLOC_WINDOW;
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! ZCOPY_WINDOW {
    ($dest:expr, $src:expr, $n:expr) => { copy_nonoverlapping($src, $dest, $n) };
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use ZCOPY_WINDOW;
#[cfg(not(feature = "s390_dfltcc_inflate"))]
macro_rules! ZFREE_WINDOW {
    ($strm:expr, $addr:expr) => { ZFREE!($strm, $addr) };
}
#[cfg(not(feature = "s390_dfltcc_inflate"))]
pub(crate) use ZFREE_WINDOW;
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

/* check function to use adler32() for zlib or crc32() for gzip */
#[cfg(not(feature = "no_gzip"))]
macro_rules! UPDATE {
    ($state:expr, $check:expr, $buf:expr, $len:expr) => {
        if (*$state).flags != 0 { crc32($check as _, $buf, $len) as c_ulong } else { (functable.get().adler32)($check as u32, $buf, $len as usize) as c_ulong }
    };
}
#[cfg(feature = "no_gzip")]
macro_rules! UPDATE {
    ($state:expr, $check:expr, $buf:expr, $len:expr) => {
        (functable.get().adler32)($check as u32, $buf, $len as usize) as c_ulong
    };
}
#[allow(unused_imports)]
pub(crate) use UPDATE;

/* check macros for header crc */
#[cfg(not(feature = "no_gzip"))]
macro_rules! CRC2 {
    ($hbuf:ident, $check:expr, $word:expr) => {
        $hbuf[0] = ($word) as c_uchar;
        $hbuf[1] = (($word) >> 8) as c_uchar;
        $check = crc32($check as _, $hbuf.as_ptr(), 2) as c_ulong;
    };
}
#[cfg(not(feature = "no_gzip"))]
pub(crate) use CRC2;

#[cfg(not(feature = "no_gzip"))]
macro_rules! CRC4 {
    ($hbuf:ident, $check:expr, $word:expr) => {
        $hbuf[0] = ($word) as c_uchar;
        $hbuf[1] = (($word) >> 8) as c_uchar;
        $hbuf[2] = (($word) >> 16) as c_uchar;
        $hbuf[3] = (($word) >> 24) as c_uchar;
        $check = crc32($check as _, $hbuf.as_ptr(), 4) as c_ulong;
    };
}
#[cfg(not(feature = "no_gzip"))]
pub(crate) use CRC4;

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
                $bits = (*$state).bits;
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
                (*$state).bits = $bits;
            };
        }
    };
}
pub(crate) use state_macros;

/* Defines the macros for a bit accumulator in local variables. The first argument is a dollar sign. */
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
                while $bits < ($d n) as c_uint {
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
                $hold >>= $d n;
                $bits -= ($d n) as c_uint;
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

pub const INFLATE_FAST_MIN_HAVE: u32 = 15;
pub const INFLATE_FAST_MIN_LEFT: u32 = 260;

/* Load 64 bits from IN and place the bytes at offset BITS in the result. */
#[inline(always)]
pub unsafe fn load_64_bits(r#in: *const u8, bits: u32) -> u64 {
    let mut chunk: u64 = 0;
    copy_nonoverlapping(r#in, &raw mut chunk as *mut u8, size_of_val(&chunk));

    if cfg!(target_endian = "little") {
        chunk << bits
    } else {
        ZSWAP64!(chunk) << bits
    }
}

/* Behave like chunkcopy, but avoid writing beyond of legal output. */
#[inline]
pub unsafe fn chunkcopy_safe(mut out: *mut u8, mut from: *mut u8, mut len: u64, safe: *mut u8) -> *mut u8 {
    let safelen: u64 = (safe as isize).wrapping_sub(out as isize).wrapping_add(1) as u64;
    len = MIN!(len, safelen);
    let olap_src: bool = from >= out && from < out.wrapping_add(len as usize);
    let olap_dst: bool = out >= from && out < from.wrapping_add(len as usize);
    let mut tocopy: u64;

    /* For all cases without overlap, memcpy is ideal */
    if !(olap_src || olap_dst) {
        copy_nonoverlapping(from, out, len as usize);
        return out.wrapping_add(len as usize);
    }

    /* Complete overlap: Source == destination */
    if out == from {
        return out.wrapping_add(len as usize);
    }

    /* We are emulating a self-modifying copy loop here. To do this in a way that doesn't produce undefined behavior,
     * we have to get a bit clever. First if the overlap is such that src falls between dst and dst+len, we can do the
     * initial bulk memcpy of the nonoverlapping region. Then, we can leverage the size of this to determine the safest
     * atomic memcpy size we can pick such that we have non-overlapping regions. This effectively becomes a safe look
     * behind or lookahead distance. */
    let non_olap_size: u64 = (from as usize).abs_diff(out as usize) as u64;

    copy_nonoverlapping(from, out, non_olap_size as usize);
    out = out.add(non_olap_size as usize);
    from = from.add(non_olap_size as usize);
    len -= non_olap_size;

    /* So this doesn't give use a worst case scenario of function calls in a loop,
     * we want to instead break this down into copy blocks of fixed lengths */
    while len != 0 {
        tocopy = MIN!(non_olap_size, len);
        len -= tocopy;

        while tocopy >= 32 {
            copy_nonoverlapping(from, out, 32);
            out = out.add(32);
            from = from.add(32);
            tocopy -= 32;
        }

        if tocopy >= 16 {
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

        if tocopy >= 2 {
            copy_nonoverlapping(from, out, 2);
            out = out.add(2);
            from = from.add(2);
            tocopy -= 2;
        }

        if tocopy != 0 {
            *out = *from;
            out = out.add(1);
            from = from.add(1);
        }
    }

    out
}
