/* dfltcc_deflate.rs - IBM Z DEFLATE CONVERSION CALL compression support. */

/*
   Use the following commands to build zlib-ng with DFLTCC compression support:

        $ ./configure --with-dfltcc-deflate
   or

        $ cmake -DWITH_DFLTCC_DEFLATE=1 .

   and then

        $ make
*/

use crate::deflate::block_state::*;
use crate::deflate::*;
pub(crate) use crate::dfltcc_common::*;
use crate::dfltcc_detail::*;
use crate::trees::bi_reverse;
use crate::trees_emit::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint, c_void};
use core::ptr::{copy, copy_nonoverlapping, null_mut};

#[repr(C)]
struct dfltcc_deflate_state {
    common: dfltcc_state,
    level_mask: u16,               /* Levels on which to use DFLTCC */
    block_size: u32,               /* New block each X bytes */
    block_threshold: usize,        /* New block after total_in > X */
    dht_threshold: u32,            /* New block only if avail_in >= X */
}

macro_rules! GET_DFLTCC_DEFLATE_STATE {
    ($state:expr) => { GET_DFLTCC_STATE!($state) as *mut dfltcc_deflate_state };
}

macro_rules! ZALLOC_DEFLATE_STATE {
    ($strm:expr) => { dfltcc_alloc_deflate_state($strm) as *mut deflate_state };
}
pub(crate) use ZALLOC_DEFLATE_STATE;

macro_rules! ZCOPY_DEFLATE_STATE {
    ($dst:expr, $src:expr) => { dfltcc_copy_deflate_state($dst as *mut core::ffi::c_void, $src as *const core::ffi::c_void) };
}
pub(crate) use ZCOPY_DEFLATE_STATE;

macro_rules! DEFLATE_SET_DICTIONARY_HOOK {
    ($strm:expr, $dict:expr, $dict_len:expr) => {
        if dfltcc_can_deflate($strm) {
            return dfltcc_deflate_set_dictionary($strm, $dict, $dict_len);
        }
    };
}
pub(crate) use DEFLATE_SET_DICTIONARY_HOOK;

macro_rules! DEFLATE_GET_DICTIONARY_HOOK {
    ($strm:expr, $dict:expr, $dict_len:expr) => {
        if dfltcc_can_deflate($strm) {
            return dfltcc_deflate_get_dictionary($strm, $dict, $dict_len);
        }
    };
}
pub(crate) use DEFLATE_GET_DICTIONARY_HOOK;

macro_rules! DEFLATE_RESET_KEEP_HOOK {
    ($strm:expr) => { dfltcc_reset_deflate_state($strm) };
}
pub(crate) use DEFLATE_RESET_KEEP_HOOK;

macro_rules! DEFLATE_PARAMS_HOOK {
    ($strm:expr, $level:expr, $strategy:expr, $hook_flush:expr) => {
        let err: c_int = dfltcc_deflate_params($strm, $level, $strategy, $hook_flush);
        if err == Z_STREAM_ERROR {
            return err;
        }
    };
}
pub(crate) use DEFLATE_PARAMS_HOOK;

macro_rules! DEFLATE_DONE {
    ($strm:expr, $flush:expr) => { dfltcc_deflate_done($strm, $flush) };
}
pub(crate) use DEFLATE_DONE;

macro_rules! DEFLATE_BOUND_ADJUST_COMPLEN {
    ($strm:expr, $complen:expr, $source_len:expr) => {
        if dfltcc_can_deflate($strm) {
            $complen = DEFLATE_BOUND_COMPLEN!($source_len);
        }
    };
}
pub(crate) use DEFLATE_BOUND_ADJUST_COMPLEN;

macro_rules! DEFLATE_NEED_CONSERVATIVE_BOUND {
    ($strm:expr) => { dfltcc_can_deflate($strm) };
}
pub(crate) use DEFLATE_NEED_CONSERVATIVE_BOUND;

macro_rules! DEFLATE_HOOK {
    ($strm:expr, $flush:expr, $bstate:expr) => { dfltcc_deflate($strm, $flush, $bstate) };
}
pub(crate) use DEFLATE_HOOK;

macro_rules! DEFLATE_NEED_CHECKSUM {
    ($strm:expr) => { !dfltcc_can_deflate($strm) };
}
pub(crate) use DEFLATE_NEED_CHECKSUM;

macro_rules! DEFLATE_CAN_SET_REPRODUCIBLE {
    ($strm:expr, $reproducible:expr) => { dfltcc_can_set_reproducible($strm, $reproducible) };
}
#[cfg(not(feature = "zlib_compat"))]
pub(crate) use DEFLATE_CAN_SET_REPRODUCIBLE;

pub unsafe fn dfltcc_alloc_deflate_state(strm: *mut z_stream) -> *mut c_void {
    dfltcc_alloc_state(strm, size_of::<deflate_state>() as c_uint, size_of::<dfltcc_deflate_state>() as c_uint)
}

pub unsafe fn dfltcc_reset_deflate_state(strm: *mut z_stream) {
    let state = (*strm).state as *mut deflate_state;
    let dfltcc_state = GET_DFLTCC_DEFLATE_STATE!(state);

    dfltcc_reset_state(&raw mut (*dfltcc_state).common);

    /* Initialize tuning parameters */
    (*dfltcc_state).level_mask = DFLTCC_LEVEL_MASK;
    (*dfltcc_state).block_size = DFLTCC_BLOCK_SIZE;
    (*dfltcc_state).block_threshold = DFLTCC_FIRST_FHT_BLOCK_SIZE;
    (*dfltcc_state).dht_threshold = DFLTCC_DHT_MIN_SAMPLE_SIZE;
}

pub unsafe fn dfltcc_copy_deflate_state(dst: *mut c_void, src: *const c_void) {
    dfltcc_copy_state(dst, src, size_of::<deflate_state>() as c_uint, size_of::<dfltcc_deflate_state>() as c_uint);
}

#[inline]
unsafe fn dfltcc_can_deflate_with_params(strm: *mut z_stream, level: c_int, window_bits: c_uint, strategy: c_int,
                                         reproducible: c_int) -> bool {
    let state = (*strm).state as *mut deflate_state;
    let dfltcc_state = GET_DFLTCC_DEFLATE_STATE!(state);

    /* Unsupported compression settings */
    if ((*dfltcc_state).level_mask & (1 << level)) == 0 {
        return false;
    }
    if window_bits != HB_BITS {
        return false;
    }
    if strategy != Z_FIXED && strategy != Z_DEFAULT_STRATEGY {
        return false;
    }
    if reproducible != 0 {
        return false;
    }

    /* Unsupported hardware */
    if !is_bit_set(&raw const (*dfltcc_state).common.af.fns as *const u8, DFLTCC_GDHT) ||
            !is_bit_set(&raw const (*dfltcc_state).common.af.fns as *const u8, DFLTCC_CMPR) ||
            !is_bit_set(&raw const (*dfltcc_state).common.af.fmts as *const u8, DFLTCC_FMT0) {
        return false;
    }

    true
}

pub unsafe fn dfltcc_can_deflate(strm: *mut z_stream) -> bool {
    let state = (*strm).state as *mut deflate_state;

    dfltcc_can_deflate_with_params(strm, (*state).level, (*state).w_bits, (*state).strategy, (*state).reproducible)
}

#[inline]
unsafe fn dfltcc_gdht(strm: *mut z_stream) {
    let state = (*strm).state as *mut deflate_state;
    let param = &raw mut (*GET_DFLTCC_STATE!(state)).param;
    let mut avail_in: usize = (*strm).avail_in as usize;

    dfltcc(DFLTCC_GDHT, param as *mut c_void, null_mut(), null_mut(), &raw mut (*strm).next_in, &raw mut avail_in, null_mut());
}

#[inline]
unsafe fn dfltcc_cmpr(strm: *mut z_stream) -> dfltcc_cc {
    let state = (*strm).state as *mut deflate_state;
    let param = &raw mut (*GET_DFLTCC_STATE!(state)).param;
    let mut avail_in: usize = (*strm).avail_in as usize;
    let mut avail_out: usize = (*strm).avail_out as usize;
    let cc: dfltcc_cc;

    cc = dfltcc(DFLTCC_CMPR | HBT_CIRCULAR,
                param as *mut c_void, &raw mut (*strm).next_out, &raw mut avail_out,
                &raw mut (*strm).next_in, &raw mut avail_in, (*state).window as *mut c_void);
    (*strm).total_in = ((*strm).total_in as usize + ((*strm).avail_in as usize - avail_in)) as _;
    (*strm).total_out = ((*strm).total_out as usize + ((*strm).avail_out as usize - avail_out)) as _;
    (*strm).avail_in = avail_in as u32;
    (*strm).avail_out = avail_out as u32;
    cc
}

#[inline]
unsafe fn send_eobs(strm: *mut z_stream, param: *const dfltcc_param_v0) {
    let state = (*strm).state as *mut deflate_state;

    send_bits!(state, bi_reverse((*param).eobs() >> (15 - (*param).eobl()), (*param).eobl() as c_int) as c_int, (*param).eobl() as c_int, (*state).bi_buf, (*state).bi_valid);
    flush_pending(strm);
    if (*state).pending != 0 {
        /* The remaining data is located in pending_out[0:pending]. If someone
         * calls put_byte() - this might happen in deflate() - the byte will be
         * placed into pending_buf[pending], which is incorrect. Move the
         * remaining data to the beginning of pending_buf so that put_byte() is
         * usable again.
         */
        copy((*state).pending_out, (*state).pending_buf, (*state).pending as usize);
        (*state).pending_out = (*state).pending_buf;
    }
    #[cfg(feature = "zlib_debug")]
    {
        (*state).compressed_len += (*param).eobl() as core::ffi::c_ulong;
    }
}

pub unsafe fn dfltcc_deflate(strm: *mut z_stream, flush: c_int, result: *mut block_state) -> bool {
    let state = (*strm).state as *mut deflate_state;
    let dfltcc_state = GET_DFLTCC_DEFLATE_STATE!(state);
    let param = &raw mut (*dfltcc_state).common.param;
    let mut masked_avail_in: c_uint;
    let mut cc: dfltcc_cc;
    let mut need_empty_block: bool;
    let mut soft_bcc: bool;
    let mut no_flush: bool;

    if !dfltcc_can_deflate(strm) {
        /* Clear history. */
        if flush == Z_FULL_FLUSH {
            (*param).hl = 0;
        }
        return false;
    }

    loop {
        masked_avail_in = 0;
        soft_bcc = false;
        no_flush = flush == Z_NO_FLUSH;

        /* No input data. Return, except when Continuation Flag is set, which means
         * that DFLTCC has buffered some output in the parameter block and needs to
         * be called again in order to flush it.
         */
        if (*strm).avail_in == 0 && (*param).cf() == 0 {
            /* A block is still open, and the hardware does not support closing
             * blocks without adding data. Thus, close it manually.
             */
            if !no_flush && (*param).bcf() != 0 {
                send_eobs(strm, param);
                (*param).set_bcf(0);
            }
            /* Let one of deflate_* functions write a trailing empty block. */
            if flush == Z_FINISH {
                return false;
            }
            /* Clear history. */
            if flush == Z_FULL_FLUSH {
                (*param).hl = 0;
            }
            /* Trigger block post-processing if necessary. */
            *result = if no_flush { need_more } else { block_done };
            return true;
        }

        /* There is an open non-BFINAL block, we are not going to close it just
         * yet, we have compressed more than DFLTCC_BLOCK_SIZE bytes and we see
         * more than DFLTCC_DHT_MIN_SAMPLE_SIZE bytes. Open a new block with a new
         * DHT in order to adapt to a possibly changed input data distribution.
         */
        if (*param).bcf() != 0 && no_flush &&
                (*strm).total_in as usize > (*dfltcc_state).block_threshold &&
                (*strm).avail_in >= (*dfltcc_state).dht_threshold {
            if (*param).cf() != 0 {
                /* We need to flush the DFLTCC buffer before writing the
                 * End-of-block Symbol. Mask the input data and proceed as usual.
                 */
                masked_avail_in += (*strm).avail_in;
                (*strm).avail_in = 0;
                no_flush = false;
            } else {
                /* DFLTCC buffer is empty, so we can manually write the
                 * End-of-block Symbol right away.
                 */
                send_eobs(strm, param);
                (*param).set_bcf(0);
                (*dfltcc_state).block_threshold = (*strm).total_in as usize + (*dfltcc_state).block_size as usize;
            }
        }

        /* No space for compressed data. If we proceed, dfltcc_cmpr() will return
         * DFLTCC_CC_OP1_TOO_SHORT without buffering header bits, but we will still
         * set BCF=1, which is wrong. Avoid complications and return early.
         */
        if (*strm).avail_out == 0 {
            *result = need_more;
            return true;
        }

        /* The caller gave us too much data. Pass only one block worth of
         * uncompressed data to DFLTCC and mask the rest, so that on the next
         * iteration we start a new block.
         */
        if no_flush && (*strm).avail_in > (*dfltcc_state).block_size {
            masked_avail_in += (*strm).avail_in - (*dfltcc_state).block_size;
            (*strm).avail_in = (*dfltcc_state).block_size;
        }

        /* When we have an open non-BFINAL deflate block and caller indicates that
         * the stream is ending, we need to close an open deflate block and open a
         * BFINAL one.
         */
        need_empty_block = flush == Z_FINISH && (*param).bcf() != 0 && (*param).bhf() == 0;

        /* Translate stream to parameter block */
        (*param).set_cvt(if (*state).wrap == 2 { CVT_CRC32 } else { CVT_ADLER32 });
        if !no_flush {
            /* We need to close a block. Always do this in software - when there is
             * no input data, the hardware will not honor BCC. */
            soft_bcc = true;
        }
        if flush == Z_FINISH && (*param).bcf() == 0 {
            /* We are about to open a BFINAL block, set Block Header Final bit
             * until the stream ends.
             */
            (*param).set_bhf(1);
        }
        /* DFLTCC-CMPR will write to next_out, so make sure that buffers with
         * higher precedence are empty.
         */
        Assert!((*state).pending == 0, c"There must be no pending bytes");
        Assert!((*state).bi_valid < 8, c"There must be less than 8 pending bits");
        (*param).set_sbb((*state).bi_valid as u32);
        if (*param).sbb() > 0 {
            *(*strm).next_out = (*state).bi_buf as c_uchar;
        }
        /* Honor history and check value */
        (*param).set_nt(0);
        (*param).cv = if (*state).wrap == 2 { ZSWAP32!((*state).crc_fold.value) } else { (*strm).adler as u32 };

        /* When opening a block, choose a Huffman-Table Type */
        if (*param).bcf() == 0 {
            if (*state).strategy == Z_FIXED || ((*strm).total_in == 0 && (*dfltcc_state).block_threshold > 0) {
                (*param).set_htt(HTT_FIXED);
            } else {
                (*param).set_htt(HTT_DYNAMIC);
                dfltcc_gdht(strm);
            }
        }

        /* Deflate */
        loop {
            cc = dfltcc_cmpr(strm);
            if (*strm).avail_in < 4096 && masked_avail_in > 0 {
                /* We are about to call DFLTCC with a small input buffer, which is
                 * inefficient. Since there is masked data, there will be at least
                 * one more DFLTCC call, so skip the current one and make the next
                 * one handle more data.
                 */
                break;
            }
            if cc != DFLTCC_CC_AGAIN {
                break;
            }
        }

        /* Translate parameter block to stream */
        (*strm).msg = oesc_msg(&raw mut (*dfltcc_state).common.msg, (*param).oesc());
        (*state).bi_valid = (*param).sbb() as _;
        if (*state).bi_valid == 0 {
            (*state).bi_buf = 0; /* Avoid accessing next_out */
        } else {
            (*state).bi_buf = (*(*strm).next_out as u64) & ((1 << (*state).bi_valid) - 1);
        }
        if (*state).wrap == 2 {
            (*state).crc_fold.value = ZSWAP32!((*param).cv);
        } else {
            (*strm).adler = (*param).cv as _;
        }

        /* Unmask the input data */
        (*strm).avail_in += masked_avail_in;
        masked_avail_in = 0;

        /* If we encounter an error, it means there is a bug in DFLTCC call */
        Assert!(cc != DFLTCC_CC_OP2_CORRUPT || (*param).oesc() == 0, c"BUG");

        /* Update Block-Continuation Flag. It will be used to check whether to call
         * GDHT the next time.
         */
        if cc == DFLTCC_CC_OK {
            if soft_bcc {
                send_eobs(strm, param);
                (*param).set_bcf(0);
                (*dfltcc_state).block_threshold = (*strm).total_in as usize + (*dfltcc_state).block_size as usize;
            } else {
                (*param).set_bcf(1);
            }
            if flush == Z_FINISH {
                if need_empty_block {
                    /* Make the current deflate() call also close the stream */
                    return false;
                } else {
                    bi_windup(state);
                    *result = finish_done;
                }
            } else {
                if flush == Z_FULL_FLUSH {
                    (*param).hl = 0; /* Clear history */
                }
                *result = if flush == Z_NO_FLUSH { need_more } else { block_done };
            }
        } else {
            (*param).set_bcf(1);
            *result = need_more;
        }
        if !((*strm).avail_in != 0 && (*strm).avail_out != 0) {
            break; /* deflate() must use all input or all output */
        }
    }
    true
}

/*
   Switching between hardware and software compression.

   DFLTCC does not support all zlib settings, e.g. generation of non-compressed
   blocks or alternative window sizes. When such settings are applied on the
   fly with deflateParams, we need to convert between hardware and software
   window formats.
*/
unsafe fn dfltcc_was_deflate_used(strm: *mut z_stream) -> bool {
    let state = (*strm).state as *mut deflate_state;
    let param = &raw mut (*GET_DFLTCC_STATE!(state)).param;

    (*strm).total_in > 0 || (*param).nt() == 0 || (*param).hl > 0
}

pub unsafe fn dfltcc_deflate_params(strm: *mut z_stream, level: c_int, strategy: c_int, flush: *mut c_int) -> c_int {
    let state = (*strm).state as *mut deflate_state;
    let could_deflate = dfltcc_can_deflate(strm);
    let can_deflate = dfltcc_can_deflate_with_params(strm, level, (*state).w_bits, strategy, (*state).reproducible);

    if can_deflate == could_deflate {
        /* We continue to work in the same mode - no changes needed */
        return Z_OK;
    }

    if !dfltcc_was_deflate_used(strm) {
        /* DFLTCC was not used yet - no changes needed */
        return Z_OK;
    }

    /* For now, do not convert between window formats - simply get rid of the old data instead */
    *flush = Z_FULL_FLUSH;
    Z_OK
}

pub unsafe fn dfltcc_deflate_done(strm: *mut z_stream, flush: c_int) -> bool {
    let state = (*strm).state as *mut deflate_state;
    let dfltcc_state = GET_DFLTCC_STATE!(state);
    let param = &raw mut (*dfltcc_state).param;

    /* When deflate(Z_FULL_FLUSH) is called with small avail_out, it might
     * close the block without resetting the compression state. Detect this
     * situation and return that deflation is not done.
     */
    if flush == Z_FULL_FLUSH && (*strm).avail_out == 0 {
        return false;
    }

    /* Return that deflation is not done if DFLTCC is used and either it
     * buffered some data (Continuation Flag is set), or has not written EOBS
     * yet (Block-Continuation Flag is set).
     */
    !dfltcc_can_deflate(strm) || ((*param).cf() == 0 && (*param).bcf() == 0)
}

pub unsafe fn dfltcc_can_set_reproducible(strm: *mut z_stream, reproducible: c_int) -> bool {
    let state = (*strm).state as *mut deflate_state;

    reproducible != (*state).reproducible && !dfltcc_was_deflate_used(strm)
}

/*
   Preloading history.
*/
unsafe fn append_history(param: *mut dfltcc_param_v0, history: *mut c_uchar, mut buf: *const c_uchar, mut count: c_uint) {
    let offset: usize;
    let mut n: usize;

    /* Do not use more than 32K */
    if count as usize > HB_SIZE {
        buf = buf.add(count as usize - HB_SIZE);
        count = HB_SIZE as c_uint;
    }
    offset = ((*param).ho() as usize + (*param).hl as usize) % HB_SIZE;
    if offset + count as usize <= HB_SIZE {
        /* Circular history buffer does not wrap - copy one chunk */
        copy_nonoverlapping(buf, history.add(offset), count as usize);
    } else {
        /* Circular history buffer wraps - copy two chunks */
        n = HB_SIZE - offset;
        copy_nonoverlapping(buf, history.add(offset), n);
        copy_nonoverlapping(buf.add(n), history, count as usize - n);
    }
    n = (*param).hl as usize + count as usize;
    if n <= HB_SIZE {
        /* All history fits into buffer - no need to discard anything */
        (*param).hl = n as u16;
    } else {
        /* History does not fit into buffer - discard extra bytes */
        (*param).set_ho((((*param).ho() as usize + (n - HB_SIZE)) % HB_SIZE) as u16);
        (*param).hl = HB_SIZE as u16;
    }
}

pub unsafe fn dfltcc_deflate_set_dictionary(strm: *mut z_stream,
                                            dictionary: *const c_uchar, dict_length: c_uint) -> c_int {
    let state = (*strm).state as *mut deflate_state;
    let dfltcc_state = GET_DFLTCC_STATE!(state);
    let param = &raw mut (*dfltcc_state).param;

    append_history(param, (*state).window, dictionary, dict_length);
    (*state).strstart = 1; /* Add FDICT to zlib header */
    (*state).block_start = (*state).strstart as _; /* Make deflate_stored happy */
    Z_OK
}

pub unsafe fn dfltcc_deflate_get_dictionary(strm: *mut z_stream, dictionary: *mut c_uchar, dict_length: *mut c_uint) -> c_int {
    let state = (*strm).state as *mut deflate_state;
    let dfltcc_state = GET_DFLTCC_STATE!(state);
    let param = &raw mut (*dfltcc_state).param;
    let (ho, hl) = ((*param).ho() as usize, (*param).hl as usize);

    if !dictionary.is_null() {
        if ho + hl <= HB_SIZE {
            /* Circular history buffer does not wrap - copy one chunk */
            copy_nonoverlapping((*state).window.add(ho), dictionary, hl);
        } else {
            /* Circular history buffer wraps - copy two chunks */
            copy_nonoverlapping((*state).window.add(ho), dictionary, HB_SIZE - ho);
            copy_nonoverlapping((*state).window, dictionary.add(HB_SIZE - ho), ho + hl - HB_SIZE);
        }
    }
    if !dict_length.is_null() {
        *dict_length = (*param).hl as c_uint;
    }
    Z_OK
}
