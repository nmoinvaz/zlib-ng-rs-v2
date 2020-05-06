use crate::deflate::*;
use crate::trees::*;
use crate::trees_p::*;
#[cfg(feature = "zlib_debug")]
use crate::zutil::*;
use core::ffi::{c_int, c_uint};

/* Bit buffer and deflate code stderr tracing */
#[cfg(feature = "zlib_debug")]
macro_rules! send_bits_trace {
    ($s:expr, $value:expr, $length:expr) => {
        Tracevv!(" l {:2} v {:4x} ", $length, $value);
        Assert!($length > 0 && $length <= BIT_BUF_SIZE, c"invalid length");
    };
}
#[cfg(feature = "zlib_debug")]
macro_rules! send_code_trace {
    ($s:expr, $c:expr) => {
        if z_verbose > 2 {
            eprint!("\ncd {:3} ", $c);
        }
    };
}
#[cfg(not(feature = "zlib_debug"))]
macro_rules! send_bits_trace {
    ($s:expr, $value:expr, $length:expr) => {};
}
#[cfg(not(feature = "zlib_debug"))]
macro_rules! send_code_trace {
    ($s:expr, $c:expr) => {};
}
pub(crate) use send_bits_trace;
#[cfg(feature = "zlib_debug")]
pub(crate) use send_code_trace;

/* If not enough room in bi_buf, use (valid) bits from bi_buf and
 * (64 - bi_valid) bits from value, leaving (width - (64-bi_valid))
 * unused bits in value.
 */
macro_rules! send_bits {
    ($s:expr, $t_val:expr, $t_len:expr, $bi_buf:expr, $bi_valid:expr) => {{
        let val: u64 = $t_val as u64;
        let len: u32 = $t_len as u32;
        let total_bits: u32 = $bi_valid as u32 + len;
        $crate::trees_emit::send_bits_trace!($s, val, len);
        $crate::deflate::sent_bits_add!($s, len);
        if total_bits < BIT_BUF_SIZE {
            $bi_buf |= val << $bi_valid;
            $bi_valid = total_bits as _;
        } else if $bi_valid as u32 == BIT_BUF_SIZE {
            put_uint64($s, $bi_buf);
            $bi_buf = val;
            $bi_valid = len as _;
        } else {
            $bi_buf |= val << $bi_valid;
            put_uint64($s, $bi_buf);
            $bi_buf = val >> (BIT_BUF_SIZE - $bi_valid as u32);
            $bi_valid = (total_bits - BIT_BUF_SIZE) as _;
        }
    }};
}
pub(crate) use send_bits;

/* Send a code of the given tree. c and tree must not have side effects */
#[cfg(feature = "zlib_debug")]
macro_rules! send_code {
    ($s:expr, $c:expr, $tree:expr, $bi_buf:expr, $bi_valid:expr) => {
        $crate::trees_emit::send_code_trace!($s, $c);
        send_bits!($s, (*$tree.add($c as usize)).fc.code, (*$tree.add($c as usize)).dl.len, $bi_buf, $bi_valid);
    };
}
#[cfg(not(feature = "zlib_debug"))]
macro_rules! send_code {
    ($s:expr, $c:expr, $tree:expr, $bi_buf:expr, $bi_valid:expr) => {
        send_bits!($s, (*$tree.add($c as usize)).fc.code, (*$tree.add($c as usize)).dl.len, $bi_buf, $bi_valid)
    };
}
pub(crate) use send_code;

/* ===========================================================================
 * Flush the bit buffer, keeping at most 7 bits in it.
 */
pub unsafe fn bi_flush(s: *mut deflate_state) {
    if (*s).bi_valid == 64 {
        put_uint64(s, (*s).bi_buf);
        (*s).bi_buf = 0;
        (*s).bi_valid = 0;
    } else {
        if (*s).bi_valid >= 32 {
            put_uint32(s, (*s).bi_buf as u32);
            (*s).bi_buf >>= 32;
            (*s).bi_valid -= 32;
        }
        if (*s).bi_valid >= 16 {
            put_short(s, (*s).bi_buf as u16);
            (*s).bi_buf >>= 16;
            (*s).bi_valid -= 16;
        }
        if (*s).bi_valid >= 8 {
            put_byte!(s, (*s).bi_buf);
            (*s).bi_buf >>= 8;
            (*s).bi_valid -= 8;
        }
    }
}

/* ===========================================================================
 * Flush the bit buffer and align the output on a byte boundary
 */
pub unsafe fn bi_windup(s: *mut deflate_state) {
    if (*s).bi_valid > 56 {
        put_uint64(s, (*s).bi_buf);
    } else {
        if (*s).bi_valid > 24 {
            put_uint32(s, (*s).bi_buf as u32);
            (*s).bi_buf >>= 32;
            (*s).bi_valid -= 32;
        }
        if (*s).bi_valid > 8 {
            put_short(s, (*s).bi_buf as u16);
            (*s).bi_buf >>= 16;
            (*s).bi_valid -= 16;
        }
        if (*s).bi_valid > 0 {
            put_byte!(s, (*s).bi_buf);
        }
    }
    (*s).bi_buf = 0;
    (*s).bi_valid = 0;
}

/* ===========================================================================
 * Emit literal code
 */
#[inline]
pub unsafe fn zng_emit_lit(s: *mut deflate_state, ltree: *const ct_data, c: c_uint) -> u32 {
    let mut bi_valid: u32 = (*s).bi_valid as u32;
    let mut bi_buf: u64 = (*s).bi_buf;

    send_code!(s, c, ltree, bi_buf, bi_valid);

    (*s).bi_valid = bi_valid as c_int;
    (*s).bi_buf = bi_buf;

    Tracecv!((c as u8).is_ascii_graphic(), " '{}' ", c as u8 as char);

    (*ltree.add(c as usize)).dl.len as u32
}

/* ===========================================================================
 * Emit match distance/length code
 */
#[inline]
pub unsafe fn zng_emit_dist(s: *mut deflate_state, ltree: *const ct_data, dtree: *const ct_data, mut lc: u32, mut dist: u32) -> u32 {
    let c: u32;
    let mut extra: u32;
    let mut code: u8;
    let mut match_bits: u64;
    let mut match_bits_len: u32;
    let mut bi_valid: u32 = (*s).bi_valid as u32;
    let mut bi_buf: u64 = (*s).bi_buf;

    /* Send the length code, len is the match length - MIN_MATCH */
    code = zng_length_code[lc as usize];
    c = code as u32 + LITERALS as u32 + 1;
    Assert!(c < L_CODES as u32, c"bad l_code");
    send_code_trace!(s, c);

    match_bits = (*ltree.add(c as usize)).fc.code as u64;
    match_bits_len = (*ltree.add(c as usize)).dl.len as u32;
    extra = extra_lbits[code as usize] as u32;
    if extra != 0 {
        lc -= base_length[code as usize] as u32;
        match_bits |= (lc as u64) << match_bits_len;
        match_bits_len += extra;
    }

    dist -= 1; /* dist is now the match distance - 1 */
    code = d_code!(dist);
    Assert!((code as usize) < D_CODES, c"bad d_code");
    send_code_trace!(s, code);

    /* Send the distance code */
    match_bits |= (((*dtree.add(code as usize)).fc.code as c_int) << match_bits_len) as u64;
    match_bits_len += (*dtree.add(code as usize)).dl.len as u32;
    extra = extra_dbits[code as usize] as u32;
    if extra != 0 {
        dist -= base_dist[code as usize] as u32;
        match_bits |= (dist as u64) << match_bits_len;
        match_bits_len += extra;
    }

    send_bits!(s, match_bits, match_bits_len, bi_buf, bi_valid);

    (*s).bi_valid = bi_valid as c_int;
    (*s).bi_buf = bi_buf;

    match_bits_len
}

/* ===========================================================================
 * Emit end block
 */
#[inline]
pub unsafe fn zng_emit_end_block(s: *mut deflate_state, ltree: *const ct_data, last: c_int) {
    let mut bi_valid: u32 = (*s).bi_valid as u32;
    let mut bi_buf: u64 = (*s).bi_buf;
    send_code!(s, END_BLOCK, ltree, bi_buf, bi_valid);
    (*s).bi_valid = bi_valid as c_int;
    (*s).bi_buf = bi_buf;
    (*s).block_open = 0;
    Tracev!("\n+++ Emit End Block: Last: {} Pending: {} Total Out: {}\n",
        last, (*s).pending, (*(*s).strm).total_out);
}

/* ===========================================================================
 * Emit literal and count bits
 */
#[inline]
pub unsafe fn zng_tr_emit_lit(s: *mut deflate_state, ltree: *const ct_data, c: c_uint) {
    cmpr_bits_add!(s, zng_emit_lit(s, ltree, c));
}

/* ===========================================================================
 * Emit match and count bits
 */
#[inline]
pub unsafe fn zng_tr_emit_dist(s: *mut deflate_state, ltree: *const ct_data, dtree: *const ct_data, lc: u32, dist: u32) {
    cmpr_bits_add!(s, zng_emit_dist(s, ltree, dtree, lc, dist));
}

/* ===========================================================================
 * Emit start of block
 */
#[inline]
pub unsafe fn zng_tr_emit_tree(s: *mut deflate_state, r#type: c_int, last: c_int) {
    let mut bi_valid: u32 = (*s).bi_valid as u32;
    let mut bi_buf: u64 = (*s).bi_buf;
    send_bits!(s, (r#type << 1) + last, 3, bi_buf, bi_valid);
    cmpr_bits_add!(s, 3);
    (*s).bi_valid = bi_valid as c_int;
    (*s).bi_buf = bi_buf;
    (*s).block_open = 1;
    Tracev!("\n--- Emit Tree: Last: {}\n", last);
}

/* ===========================================================================
 * Align bit buffer on a byte boundary and count bits
 */
#[inline]
pub unsafe fn zng_tr_emit_align(s: *mut deflate_state) {
    bi_windup(s); /* align on byte boundary */
    sent_bits_align!(s);
}

/* ===========================================================================
 * Emit an end block and align bit buffer if last block
 */
#[inline]
pub unsafe fn zng_tr_emit_end_block(s: *mut deflate_state, ltree: *const ct_data, last: c_int) {
    zng_emit_end_block(s, ltree, last);
    cmpr_bits_add!(s, 7);
    if last != 0 {
        zng_tr_emit_align(s);
    }
}
