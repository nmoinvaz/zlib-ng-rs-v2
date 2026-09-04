use crate::deflate::*;
use crate::trees_tbl::*;
#[cfg(feature = "zlib_debug")]
use crate::zutil::*;
use core::ffi::{c_int, c_uint};

/* Bit buffer and deflate code stderr tracing */
#[cfg(feature = "zlib_debug")]
macro_rules! trace_bits {
    ($s:expr, $value:expr, $length:expr) => {
        Tracevv!(" l {:2} v {:4x} ", $length, $value);
        Assert!($length > 0 && $length <= BIT_BUF_SIZE, c"invalid length");
    };
}
#[cfg(feature = "zlib_debug")]
macro_rules! trace_code {
    ($s:expr, $c:expr) => {
        if z_verbose > 2 {
            eprint!("\ncd {:3} ", $c);
        }
    };
}
#[cfg(not(feature = "zlib_debug"))]
macro_rules! trace_bits {
    ($s:expr, $value:expr, $length:expr) => {};
}
#[cfg(not(feature = "zlib_debug"))]
macro_rules! trace_code {
    ($s:expr, $c:expr) => {};
}
pub(crate) use trace_bits;
#[cfg(feature = "zlib_debug")]
pub(crate) use trace_code;

/* If not enough room in bi_buf, use (valid) bits from bi_buf and
 * (64 - bi_valid) bits from value, leaving (width - (64-bi_valid))
 * unused bits in value.
 */
macro_rules! send_bits {
    ($s:expr, $t_val:expr, $t_len:expr, $bi_buf:expr, $bi_valid:expr) => {{
        Assert!($bi_valid as u32 <= 64, c"Too many bits in bi_valid");
        let val: u64 = $t_val as u64;
        let len: u32 = $t_len as u32;
        let mut total_bits: u32 = $bi_valid as u32 + len;
        $crate::trees_emit::trace_bits!($s, val, len);
        $crate::deflate::sent_bits_add!($s, len);

        /* Unconditionally shift and merge values into the buffer */
        $bi_buf |= val << $bi_valid;

        /* Check if the 64-bit boundary was crossed */
        if total_bits >= 64 {
            total_bits -= 64;
            put_uint64($s, $bi_buf);

            /* Secure shift: prevent Undefined Behavior when bi_valid is 0 */
            /* If bi_valid is 0, we shift by 0 (via the mask) and overwrite bi_buf completely */
            $bi_buf = (val >> 1) >> (!$bi_valid & 63);
        }
        $bi_valid = total_bits as _;
    }};
}
pub(crate) use send_bits;

/* Merge bits into the bit buffer without flushing. The caller must guarantee room,
 * i.e. bi_valid + len <= 64. Pair with send_bits_flush, which leaves at most 7 bits. */
macro_rules! send_bits_merge {
    ($s:expr, $t_val:expr, $t_len:expr, $bi_buf:expr, $bi_valid:expr) => {{
        Assert!($bi_valid + $t_len as u32 <= 64, c"bit buffer overflow");
        $crate::trees_emit::trace_bits!($s, $t_val as u64, $t_len as u32);
        $crate::deflate::sent_bits_add!($s, $t_len);
        $bi_buf |= ($t_val as u64) << $bi_valid;
        $bi_valid += $t_len as u32;
    }};
}
pub(crate) use send_bits_merge;

/* Store the bit buffer unconditionally and consume its complete bytes, leaving at most
 * 7 valid bits. The unconditional 8-byte store reaches up to 7 bytes past the logical
 * output position, which the pending buffer layout must reserve room for
 * (see PENDING_BUF_PAD in deflate.rs). */
macro_rules! send_bits_flush {
    ($s:expr, $bi_buf:expr, $bi_valid:expr, $pending:expr) => {{
        $crate::zmemory::zng_memwrite_8((*$s).pending_buf.add($pending as usize), Z_U64_TO_LE!($bi_buf));
        $pending += $bi_valid >> 3;
        $bi_buf >>= $bi_valid & !7;
        $bi_valid &= 7;
    }};
}
pub(crate) use send_bits_flush;

/* Send a code of the given tree. c and tree must not have side effects */
#[cfg(feature = "zlib_debug")]
macro_rules! send_code {
    ($s:expr, $c:expr, $tree:expr, $bi_buf:expr, $bi_valid:expr) => {
        $crate::trees_emit::trace_code!($s, $c);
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

/* Merge a code of the given tree without flushing. c and tree must not have side effects */
#[cfg(feature = "zlib_debug")]
macro_rules! send_code_merge {
    ($s:expr, $c:expr, $tree:expr, $bi_buf:expr, $bi_valid:expr) => {
        $crate::trees_emit::trace_code!($s, $c);
        $crate::trees_emit::send_bits_merge!($s, (*$tree.add($c as usize)).fc.code, (*$tree.add($c as usize)).dl.len, $bi_buf, $bi_valid);
    };
}
#[cfg(not(feature = "zlib_debug"))]
macro_rules! send_code_merge {
    ($s:expr, $c:expr, $tree:expr, $bi_buf:expr, $bi_valid:expr) => {
        $crate::trees_emit::send_bits_merge!($s, (*$tree.add($c as usize)).fc.code, (*$tree.add($c as usize)).dl.len, $bi_buf, $bi_valid)
    };
}
pub(crate) use send_code_merge;

/* ===========================================================================
 * Flush the bit buffer and align the output on a byte boundary
 */
#[inline]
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
    (*s).bi_used = (((*s).bi_valid - 1) & 7) + 1;
    (*s).bi_buf = 0;
    (*s).bi_valid = 0;
}

/* ===========================================================================
 * Emit literal code
 */
#[inline(always)]
pub unsafe fn zng_emit_lit(s: *mut deflate_state, ltree: *const ct_data, c: c_uint, bi_buf: &mut u64, bi_valid: &mut u32) {
    send_code!(s, c, ltree, *bi_buf, *bi_valid);
    Tracecv!(((c & 0xff) as u8).is_ascii_graphic(), " '{}' ", c as u8 as char);
}

/* ===========================================================================
 * Assemble a match's length code + extra bits + distance code + extra bits into
 * a single bit string, at most 48 bits. Returns the bits, length via *bits_len.
 */
#[inline(always)]
pub unsafe fn zng_assemble_dist(s: *mut deflate_state, ltree: *const ct_data, dtree: *const ct_data, lc: u32, mut dist: u32, bits_len: &mut u32) -> u64 {
    let mut match_bits: u64;
    let mut match_bits_len: u32;
    let mut mask_ext: u32;  // Contains both mask and extra, can safely be used directly as mask
                            // due to extra bits being outside the range of lc and dist data.
    let c: u32;
    let mut extra: u32;
    let mut code: u8;

    /* 1. Process Length Code */
    code = zng_length_code[lc as usize];
    c = code as u32 + LITERALS as u32 + 1;
    Assert!(c < L_CODES as u32, c"bad l_code");
    trace_code!(s, c);

    /*    Send length code, len is the match length - STD_MIN_MATCH */
    match_bits = (*ltree.add(c as usize)).fc.code as u64;
    match_bits_len = (*ltree.add(c as usize)).dl.len as u32;

    /* 2. Get extra bits count and mask */
    mask_ext = lmask_extra[code as usize] as u32;
    extra = mask_ext >> 8;

    /*    Send length extra bits */
    match_bits |= ((lc & mask_ext) as u64) << match_bits_len;
    match_bits_len += extra;

    /* 3. Process Distance Code */
    dist -= 1; /* dist is now the match distance - 1 */
    code = d_code!(dist);
    Assert!((code as usize) < D_CODES, c"bad d_code");
    trace_code!(s, code);

    /*    Send distance code */
    match_bits |= ((*dtree.add(code as usize)).fc.code as u64) << match_bits_len;
    match_bits_len += (*dtree.add(code as usize)).dl.len as u32;

    /* 4. Get extra bits count and mask */
    mask_ext = dmask_extra[code as usize];
    extra = mask_ext >> 16;

    /*    Send dist extra bits */
    match_bits |= ((dist & mask_ext) as u64) << match_bits_len;
    match_bits_len += extra;

    Z_UNUSED!(s);
    *bits_len = match_bits_len;
    match_bits
}

/* ===========================================================================
 * Emit match distance/length code
 */
#[inline]
pub unsafe fn zng_emit_dist(s: *mut deflate_state, ltree: *const ct_data, dtree: *const ct_data, lc: u32, dist: u32, bi_buf: &mut u64, bi_valid: &mut u32) -> u32 {
    let mut match_bits_len: u32 = 0;
    let match_bits: u64 = zng_assemble_dist(s, ltree, dtree, lc, dist, &mut match_bits_len);

    send_bits!(s, match_bits, match_bits_len, *bi_buf, *bi_valid);

    match_bits_len
}

/* ===========================================================================
 * Emit end block
 */
#[inline]
pub unsafe fn zng_emit_end_block(s: *mut deflate_state, ltree: *const ct_data, last: c_int, bi_buf: &mut u64, bi_valid: &mut u32) {
    send_code!(s, END_BLOCK, ltree, *bi_buf, *bi_valid);
    Tracev!("\n+++ Emit End Block: Last: {} Pending: {} Total Out: {}\n",
        last, (*s).pending, (*(*s).strm).total_out);
}

/* ===========================================================================
 * Emit literal and count bits
 */
#[inline]
pub unsafe fn zng_tr_emit_lit(s: *mut deflate_state, ltree: *const ct_data, c: c_uint) {
    let mut bi_buf: u64 = (*s).bi_buf;
    let mut bi_valid: u32 = (*s).bi_valid as u32;
    zng_emit_lit(s, ltree, c, &mut bi_buf, &mut bi_valid);
    (*s).bi_buf = bi_buf;
    (*s).bi_valid = bi_valid as c_int;
    cmpr_bits_add!(s, (*ltree.add(c as usize)).dl.len);
}

/* ===========================================================================
 * Emit match and count bits
 */
#[inline]
pub unsafe fn zng_tr_emit_dist(s: *mut deflate_state, ltree: *const ct_data, dtree: *const ct_data, lc: u32, dist: u32) {
    let mut bi_buf: u64 = (*s).bi_buf;
    let mut bi_valid: u32 = (*s).bi_valid as u32;
    let bits: u32 = zng_emit_dist(s, ltree, dtree, lc, dist, &mut bi_buf, &mut bi_valid);
    (*s).bi_buf = bi_buf;
    (*s).bi_valid = bi_valid as c_int;
    cmpr_bits_add!(s, bits);
}

/* ===========================================================================
 * Emit start of block
 */
#[inline]
pub unsafe fn zng_tr_emit_tree(s: *mut deflate_state, r#type: c_int, last: c_int) {
    let mut bi_valid: u32 = (*s).bi_valid as u32;
    let mut bi_buf: u64 = (*s).bi_buf;
    let header_bits: u32 = ((r#type << 1) + last) as u32;
    send_bits!(s, header_bits, 3, bi_buf, bi_valid);
    cmpr_bits_add!(s, 3);
    (*s).bi_valid = bi_valid as c_int;
    (*s).bi_buf = bi_buf;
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
    let mut bi_buf: u64 = (*s).bi_buf;
    let mut bi_valid: u32 = (*s).bi_valid as u32;
    zng_emit_end_block(s, ltree, last, &mut bi_buf, &mut bi_valid);
    (*s).bi_buf = bi_buf;
    (*s).bi_valid = bi_valid as c_int;
    cmpr_bits_add!(s, 7);
    if last != 0 {
        zng_tr_emit_align(s);
    }
}
