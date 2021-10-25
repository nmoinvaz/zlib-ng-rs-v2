/* dfltcc_inflate.rs - IBM Z DEFLATE CONVERSION CALL decompression support. */

/*
   Use the following commands to build zlib-ng with DFLTCC decompression support:

        $ ./configure --with-dfltcc-inflate
   or

        $ cmake -DWITH_DFLTCC_INFLATE=1 .

   and then

        $ make
*/

pub(crate) use crate::dfltcc_common::*;
use crate::dfltcc_detail::*;
use crate::inflate::inflate_mode::*;
use crate::inflate::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint, c_void};
use core::mem::zeroed;
use core::ptr::copy_nonoverlapping;
use dfltcc_inflate_action::*;

#[derive(Clone, Copy, PartialEq)]
pub enum dfltcc_inflate_action {
    DFLTCC_INFLATE_CONTINUE,
    DFLTCC_INFLATE_BREAK,
    DFLTCC_INFLATE_SOFTWARE,
}

macro_rules! INFLATE_RESET_KEEP_HOOK {
    ($strm:expr) => { dfltcc_reset($strm, size_of::<inflate_state>() as c_uint) };
}
pub(crate) use INFLATE_RESET_KEEP_HOOK;

macro_rules! INFLATE_PRIME_HOOK {
    ($strm:expr, $bits:expr, $value:expr) => {
        if dfltcc_inflate_disable($strm) {
            return Z_STREAM_ERROR;
        }
    };
}
pub(crate) use INFLATE_PRIME_HOOK;

macro_rules! INFLATE_TYPEDO_HOOK {
    ($inf_leave:lifetime, $strm:expr, $flush:expr, $ret:ident) => {
        if dfltcc_can_inflate($strm) {
            RESTORE!();
            let action: dfltcc_inflate_action = dfltcc_inflate($strm, $flush, &mut $ret);
            LOAD!();
            if action == dfltcc_inflate_action::DFLTCC_INFLATE_CONTINUE {
                continue;
            } else if action == dfltcc_inflate_action::DFLTCC_INFLATE_BREAK {
                break $inf_leave;
            }
        }
    };
}
pub(crate) use INFLATE_TYPEDO_HOOK;

macro_rules! INFLATE_NEED_CHECKSUM {
    ($strm:expr) => { !dfltcc_can_inflate($strm) };
}
pub(crate) use INFLATE_NEED_CHECKSUM;

macro_rules! INFLATE_NEED_WINDOW_OUTPUT_FLUSH {
    ($strm:expr) => { !dfltcc_can_inflate($strm) };
}
pub(crate) use INFLATE_NEED_WINDOW_OUTPUT_FLUSH;

macro_rules! INFLATE_MARK_HOOK {
    ($strm:expr) => {
        if dfltcc_was_inflate_used($strm) {
            return -(1 << 16);
        }
    };
}
pub(crate) use INFLATE_MARK_HOOK;

macro_rules! INFLATE_SYNC_POINT_HOOK {
    ($strm:expr) => {
        if dfltcc_was_inflate_used($strm) {
            return Z_STREAM_ERROR;
        }
    };
}
pub(crate) use INFLATE_SYNC_POINT_HOOK;

macro_rules! INFLATE_SET_DICTIONARY_HOOK {
    ($strm:expr, $dict:expr, $dict_len:expr) => {
        if dfltcc_can_inflate($strm) {
            return dfltcc_inflate_set_dictionary($strm, $dict, $dict_len);
        }
    };
}
pub(crate) use INFLATE_SET_DICTIONARY_HOOK;

macro_rules! INFLATE_GET_DICTIONARY_HOOK {
    ($strm:expr, $dict:expr, $dict_len:expr) => {
        if dfltcc_can_inflate($strm) {
            return dfltcc_inflate_get_dictionary($strm, $dict, $dict_len);
        }
    };
}
pub(crate) use INFLATE_GET_DICTIONARY_HOOK;

pub unsafe fn dfltcc_can_inflate(strm: *mut z_stream) -> bool {
    let state = (*strm).state as *mut inflate_state;
    let dfltcc_state = GET_DFLTCC_STATE!(state);

    /* Unsupported compression settings */
    if (*state).wbits != HB_BITS {
        return false;
    }

    /* Unsupported hardware */
    is_bit_set(&raw const (*dfltcc_state).af.fns as *const u8, DFLTCC_XPND) &&
        is_bit_set(&raw const (*dfltcc_state).af.fmts as *const u8, DFLTCC_FMT0)
}

#[inline]
unsafe fn dfltcc_xpnd(strm: *mut z_stream) -> dfltcc_cc {
    let state = (*strm).state as *mut inflate_state;
    let param = &raw mut (*GET_DFLTCC_STATE!(state)).param;
    let mut avail_in: usize = (*strm).avail_in as usize;
    let mut avail_out: usize = (*strm).avail_out as usize;
    let cc: dfltcc_cc;

    cc = dfltcc(DFLTCC_XPND | HBT_CIRCULAR,
                param as *mut c_void, &raw mut (*strm).next_out, &raw mut avail_out,
                &raw mut (*strm).next_in, &raw mut avail_in, (*state).window as *mut c_void);
    (*strm).avail_in = avail_in as u32;
    (*strm).avail_out = avail_out as u32;
    cc
}

pub unsafe fn dfltcc_inflate(strm: *mut z_stream, flush: c_int, ret: *mut c_int) -> dfltcc_inflate_action {
    let state = (*strm).state as *mut inflate_state;
    let dfltcc_state = GET_DFLTCC_STATE!(state);
    let param = &raw mut (*dfltcc_state).param;
    let mut cc: dfltcc_cc;

    if flush == Z_BLOCK || flush == Z_TREES {
        /* DFLTCC does not support stopping on block boundaries */
        if dfltcc_inflate_disable(strm) {
            *ret = Z_STREAM_ERROR;
            return DFLTCC_INFLATE_BREAK;
        } else {
            return DFLTCC_INFLATE_SOFTWARE;
        }
    }

    if (*state).last != 0 {
        if (*state).bits != 0 {
            (*strm).next_in = (*strm).next_in.add(1);
            (*strm).avail_in -= 1;
            (*state).bits = 0;
        }
        (*state).mode = CHECK;
        return DFLTCC_INFLATE_CONTINUE;
    }

    if (*strm).avail_in == 0 && (*param).cf() == 0 {
        return DFLTCC_INFLATE_BREAK;
    }

    if inflate_ensure_window(state) != 0 {
        (*state).mode = MEM;
        return DFLTCC_INFLATE_CONTINUE;
    }

    /* Translate stream to parameter block */
    (*param).set_cvt(if (*state).flags != 0 { CVT_CRC32 } else { CVT_ADLER32 });
    (*param).set_sbb((*state).bits);
    if (*param).hl != 0 {
        (*param).set_nt(0); /* Honor history for the first block */
    }
    (*param).cv = if (*state).flags != 0 { ZSWAP32!((*state).check) } else { (*state).check as u32 };

    /* Inflate */
    loop {
        cc = dfltcc_xpnd(strm);
        if cc != DFLTCC_CC_AGAIN {
            break;
        }
    }

    /* Translate parameter block to stream */
    (*strm).msg = oesc_msg(&raw mut (*dfltcc_state).msg, (*param).oesc());
    (*state).last = (cc == DFLTCC_CC_OK) as c_int;
    (*state).bits = (*param).sbb();
    (*state).check = (if (*state).flags != 0 { ZSWAP32!((*param).cv) } else { (*param).cv }) as _;
    if cc == DFLTCC_CC_OP2_CORRUPT && (*param).oesc() != 0 {
        /* Report an error if stream is corrupted */
        (*state).mode = BAD;
        return DFLTCC_INFLATE_CONTINUE;
    }
    (*state).mode = TYPEDO;
    /* Break if operands are exhausted, otherwise continue looping */
    if cc == DFLTCC_CC_OP1_TOO_SHORT || cc == DFLTCC_CC_OP2_TOO_SHORT {
        DFLTCC_INFLATE_BREAK
    } else {
        DFLTCC_INFLATE_CONTINUE
    }
}

pub unsafe fn dfltcc_was_inflate_used(strm: *mut z_stream) -> bool {
    let state = (*strm).state as *mut inflate_state;
    let param = &raw mut (*GET_DFLTCC_STATE!(state)).param;

    (*param).nt() == 0
}

pub unsafe fn dfltcc_inflate_disable(strm: *mut z_stream) -> bool {
    let state = (*strm).state as *mut inflate_state;
    let dfltcc_state = GET_DFLTCC_STATE!(state);
    let param = &raw mut (*dfltcc_state).param;
    let mut count: c_uint = 0;

    if !dfltcc_can_inflate(strm) {
        return false;
    }
    if dfltcc_was_inflate_used(strm) {
        /* DFLTCC has already decompressed some data. Since there is not
         * enough information to resume decompression in software, the call
         * must fail.
         */
        return true;
    }
    /* DFLTCC was not used yet - decompress in software */
    (*dfltcc_state).af = zeroed();
    /* Convert window from hardware to software format. Use its second part as scratch space. */
    dfltcc_get_history(param, (*state).window, (*state).window.wrapping_add((*state).wsize as usize), &raw mut count);
    (*state).whave = count;
    (*state).wnext = 0;
    copy_nonoverlapping((*state).window.wrapping_add((*state).wsize as usize),
                        (*state).window.wrapping_add((*state).wsize as usize).wrapping_sub((*state).whave as usize), (*state).whave as usize);
    false
}

pub unsafe fn dfltcc_inflate_set_dictionary(strm: *mut z_stream, dictionary: *const c_uchar, dict_length: c_uint) -> c_int {
    let state = (*strm).state as *mut inflate_state;
    let dfltcc_state = GET_DFLTCC_STATE!(state);
    let param = &raw mut (*dfltcc_state).param;

    dfltcc_append_history(param, (*state).window, dictionary, dict_length);
    (*state).havedict = 1;
    Z_OK
}

pub unsafe fn dfltcc_inflate_get_dictionary(strm: *mut z_stream, dictionary: *mut c_uchar, dict_length: *mut c_uint) -> c_int {
    let state = (*strm).state as *mut inflate_state;
    let dfltcc_state = GET_DFLTCC_STATE!(state);
    let param = &raw mut (*dfltcc_state).param;

    dfltcc_get_history(param, (*state).window, dictionary, dict_length);
    Z_OK
}
