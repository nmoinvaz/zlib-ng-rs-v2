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
use dfltcc_inflate_action::*;

#[derive(Clone, Copy, PartialEq)]
pub enum dfltcc_inflate_action {
    DFLTCC_INFLATE_CONTINUE,
    DFLTCC_INFLATE_BREAK,
    DFLTCC_INFLATE_SOFTWARE,
}

macro_rules! INFLATE_RESET_KEEP_HOOK {
    ($state:expr) => { unsafe { dfltcc_reset_inflate_state($state) } };
}
pub(crate) use INFLATE_RESET_KEEP_HOOK;

macro_rules! INFLATE_PRIME_HOOK {
    ($state:expr, $bits:expr, $value:expr) => {
        if unsafe { dfltcc_inflate_disable($state) } {
            return Z_STREAM_ERROR;
        }
    };
}
pub(crate) use INFLATE_PRIME_HOOK;

macro_rules! INFLATE_TYPEDO_HOOK {
    ($inf_leave:lifetime, $strm:expr, $state:expr, $input:expr, $output:expr, $flush:expr, $ret:ident) => {
        if unsafe { dfltcc_can_inflate($state) } {
            RESTORE!();
            let action: dfltcc_inflate_action = unsafe { dfltcc_inflate($strm, $state, $flush, &mut $ret) };
            LOAD!();
            /* This read and wrote through the pointers of the stream */
            $input.take($input.have() - $strm.avail_in);
            unsafe { $output.wrote($output.left() - $strm.avail_out) };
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
    ($state:expr) => { !unsafe { dfltcc_can_inflate($state) } };
}
pub(crate) use INFLATE_NEED_CHECKSUM;

macro_rules! INFLATE_NEED_UPDATEWINDOW {
    ($state:expr) => { !unsafe { dfltcc_can_inflate($state) } };
}
pub(crate) use INFLATE_NEED_UPDATEWINDOW;

macro_rules! INFLATE_MARK_HOOK {
    ($state:expr) => {
        if unsafe { dfltcc_was_inflate_used($state) } {
            return -(1 << 16);
        }
    };
}
pub(crate) use INFLATE_MARK_HOOK;

macro_rules! INFLATE_SYNC_POINT_HOOK {
    ($state:expr) => {
        if unsafe { dfltcc_was_inflate_used($state) } {
            return Z_STREAM_ERROR;
        }
    };
}
pub(crate) use INFLATE_SYNC_POINT_HOOK;

macro_rules! INFLATE_SET_DICTIONARY_HOOK {
    ($state:expr, $dict:expr, $dict_len:expr) => {
        if unsafe { dfltcc_can_inflate($state) } {
            return unsafe { dfltcc_inflate_set_dictionary($state, $dict, $dict_len) };
        }
    };
}
pub(crate) use INFLATE_SET_DICTIONARY_HOOK;

macro_rules! INFLATE_GET_DICTIONARY_HOOK {
    ($state:expr, $dict:expr, $dict_len:expr) => {
        if unsafe { dfltcc_can_inflate($state) } {
            return unsafe { dfltcc_inflate_get_dictionary($state, $dict, $dict_len) };
        }
    };
}
pub(crate) use INFLATE_GET_DICTIONARY_HOOK;

macro_rules! INFLATE_ADJUST_WINDOW_SIZE {
    ($n:expr) => { MAX!($n, HB_SIZE as _) };
}
pub(crate) use INFLATE_ADJUST_WINDOW_SIZE;

pub unsafe fn dfltcc_reset_inflate_state(state: &mut inflate_state) {
    dfltcc_reset_state(&raw mut state.arch.common);
}

pub unsafe fn dfltcc_can_inflate(state: &mut inflate_state) -> bool {
    let dfltcc_state = &raw mut state.arch.common;

    if dfltcc_enabled == 0 {
        return false;
    }

    /* Unsupported hardware */
    is_bit_set(&raw const (*dfltcc_state).af.fns as *const u8, DFLTCC_XPND) &&
        is_bit_set(&raw const (*dfltcc_state).af.fmts as *const u8, DFLTCC_FMT0)
}

#[inline]
unsafe fn dfltcc_xpnd(strm: &mut z_stream, state: &mut inflate_state) -> dfltcc_cc {
    let param = &raw mut state.arch.common.param;
    let mut avail_in: usize = strm.avail_in as usize;
    let mut avail_out: usize = strm.avail_out as usize;
    let cc: dfltcc_cc;

    cc = dfltcc(DFLTCC_XPND | HBT_CIRCULAR,
                param as *mut c_void, &raw mut strm.next_out, &raw mut avail_out,
                &raw mut strm.next_in, &raw mut avail_in, state.window.data() as *mut c_void);
    strm.avail_in = avail_in as u32;
    strm.avail_out = avail_out as u32;
    cc
}

pub unsafe fn dfltcc_inflate(strm: &mut z_stream, state: &mut inflate_state, flush: c_int, ret: *mut c_int) -> dfltcc_inflate_action {
    let dfltcc_state = &raw mut state.arch.common;
    let param = &raw mut (*dfltcc_state).param;
    let mut cc: dfltcc_cc;

    if flush == Z_BLOCK || flush == Z_TREES {
        /* DFLTCC does not support stopping on block boundaries */
        if dfltcc_inflate_disable(state) {
            *ret = Z_STREAM_ERROR;
            return DFLTCC_INFLATE_BREAK;
        } else {
            return DFLTCC_INFLATE_SOFTWARE;
        }
    }

    if state.last != 0 {
        if state.bits != 0 {
            strm.next_in = strm.next_in.add(1);
            strm.avail_in -= 1;
            state.bits = 0;
        }
        state.mode = CHECK;
        return DFLTCC_INFLATE_CONTINUE;
    }

    if strm.avail_in == 0 && (*param).cf() == 0 {
        return DFLTCC_INFLATE_BREAK;
    }

    /* if window not in use yet, initialize */
    if state.wsize == 0 {
        state.wsize = 1 << state.wbits;
    }

    /* Translate stream to parameter block */
    (*param).set_cvt(if state.wrap & 4 != 0 && state.flags != 0 { CVT_CRC32 } else { CVT_ADLER32 });
    (*param).set_sbb(state.bits);
    if (*param).hl != 0 {
        (*param).set_nt(0); /* Honor history for the first block */
    }
    if state.wrap & 4 != 0 {
        (*param).cv = if state.flags != 0 { ZSWAP32!(state.check) } else { state.check as u32 };
    }

    /* Inflate */
    loop {
        cc = dfltcc_xpnd(strm, state);
        if cc != DFLTCC_CC_AGAIN {
            break;
        }
    }

    /* Translate parameter block to stream */
    strm.msg = oesc_msg(&raw mut (*dfltcc_state).msg, (*param).oesc());
    state.last = (cc == DFLTCC_CC_OK) as c_int;
    state.bits = (*param).sbb();
    if state.wrap & 4 != 0 {
        state.check = (if state.flags != 0 { ZSWAP32!((*param).cv) } else { (*param).cv }) as _;
        strm.adler = state.check as _;
    }
    if cc == DFLTCC_CC_OP2_CORRUPT && (*param).oesc() != 0 {
        /* Report an error if stream is corrupted */
        state.mode = BAD;
        return DFLTCC_INFLATE_CONTINUE;
    }
    state.mode = TYPEDO;
    /* Break if operands are exhausted, otherwise continue looping */
    if cc == DFLTCC_CC_OP1_TOO_SHORT || cc == DFLTCC_CC_OP2_TOO_SHORT {
        DFLTCC_INFLATE_BREAK
    } else {
        DFLTCC_INFLATE_CONTINUE
    }
}

pub unsafe fn dfltcc_was_inflate_used(state: &mut inflate_state) -> bool {
    state.arch.common.param.nt() == 0
}

/*
   Rotates a circular buffer.
   The implementation is based on https://cplusplus.com/reference/algorithm/rotate/
 */
unsafe fn rotate(mut start: *mut c_uchar, mut pivot: *mut c_uchar, end: *mut c_uchar) {
    let mut p: *mut c_uchar = pivot;
    let mut tmp: c_uchar;

    while p != start {
        tmp = *start;
        *start = *p;
        *p = tmp;

        start = start.add(1);
        p = p.add(1);

        if p == end {
            p = pivot;
        } else if start == pivot {
            pivot = p;
        }
    }
}

pub unsafe fn dfltcc_inflate_disable(state: &mut inflate_state) -> bool {
    let dfltcc_state = &raw mut state.arch.common;
    let param = &raw mut (*dfltcc_state).param;

    if !dfltcc_can_inflate(state) {
        return false;
    }
    if dfltcc_was_inflate_used(state) {
        /* DFLTCC has already decompressed some data. Since there is not
         * enough information to resume decompression in software, the call
         * must fail.
         */
        return true;
    }
    /* DFLTCC was not used yet - decompress in software */
    (*dfltcc_state).af = zeroed();
    /* Convert the window from the hardware to the software format */
    let window: *mut c_uchar = state.window.data();
    rotate(window, window.wrapping_add((*param).ho() as usize), window.wrapping_add(HB_SIZE));
    state.window.wrote((*param).hl as u32);
    state.wnext = MIN!((*param).hl as u32, state.wsize);
    state.whave = state.wnext;
    false
}

/*
   Preloading history.
*/
pub unsafe fn dfltcc_inflate_set_dictionary(state: &mut inflate_state,
                                            dictionary: *const c_uchar, dict_length: c_uint) -> c_int {
    let param = &raw mut state.arch.common.param;

    /* if window not in use yet, initialize */
    if state.wsize == 0 {
        state.wsize = 1 << state.wbits;
    }

    append_history(param, state.window.data(), dictionary, dict_length);
    state.havedict = 1;
    Z_OK
}

pub unsafe fn dfltcc_inflate_get_dictionary(state: &mut inflate_state,
                                            dictionary: *mut c_uchar, dict_length: *mut c_uint) -> c_int {
    let param = &raw mut state.arch.common.param;

    if !dictionary.is_null() && !state.window.data().is_null() {
        get_history(param, state.window.data(), dictionary);
    }
    if !dict_length.is_null() {
        *dict_length = (*param).hl as c_uint;
    }
    Z_OK
}
