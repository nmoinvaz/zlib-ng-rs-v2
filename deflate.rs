/* deflate.rs -- internal compression state
 * Copyright (C) 1995-2016 Jean-loup Gailly
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

/* @(#) $Id$ */

#[cfg(feature = "arm_getauxval")]
use crate::arm::arm_check_features;
#[cfg(feature = "x86_pclmulqdq_crc")]
use crate::crc32::crc_finalize;
use crate::crc32::{copy_with_crc, crc_reset};
use crate::deflate_fast::deflate_fast;
#[cfg(not(feature = "no_medium_strategy"))]
use crate::deflate_medium::deflate_medium;
use crate::deflate_p::*;
use crate::functable::*;
#[cfg(feature = "x86_quick_strategy")]
use crate::deflate_quick::deflate_quick;
use crate::deflate_slow::deflate_slow;
#[cfg(feature = "s390_dfltcc_deflate")]
use crate::dfltcc_deflate::*;
use crate::trees::*;
#[cfg(feature = "x86_cpuid")]
use crate::x86::*;
use crate::zutil::*;
use core::ffi::{CStr, c_char, c_int, c_long, c_uchar, c_uint, c_ulong};
#[cfg(not(feature = "zlib_compat"))]
use core::ptr::null_mut;
use core::ptr::{copy_nonoverlapping, write_bytes};

/* define the no_gzip feature when compiling if you want to disable gzip header and
   trailer creation by deflate().  no_gzip would be used to avoid linking in
   the crc code when it is not needed.  For shared libraries, gzip encoding
   should be left enabled. */

/* ===========================================================================
 * Internal compression state.
 */

pub const LENGTH_CODES: usize = 29;
/* number of length codes, not counting the special END_BLOCK code */

pub const LITERALS: usize = 256;
/* number of literal bytes 0..255 */

pub const L_CODES: usize = LITERALS + 1 + LENGTH_CODES;
/* number of Literal or Length codes, including the END_BLOCK code */

pub const D_CODES: usize = 30;
/* number of distance codes */

pub const BL_CODES: usize = 19;
/* number of codes used to transfer the bit lengths */

pub const HEAP_SIZE: usize = 2 * L_CODES + 1;
/* maximum heap size */

pub const MAX_BITS: usize = 15;
/* All codes must not exceed MAX_BITS bits */

pub const BIT_BUF_SIZE: u32 = 32;
/* size of bit buffer in bi_buf */

pub const END_BLOCK: usize = 256;
/* end of block literal code */

pub const INIT_STATE: c_int = 42;    /* zlib header -> BUSY_STATE */
pub const GZIP_STATE: c_int = 57;    /* gzip header -> BUSY_STATE | EXTRA_STATE */
pub const EXTRA_STATE: c_int = 69;   /* gzip extra block -> NAME_STATE */
pub const NAME_STATE: c_int = 73;    /* gzip file name -> COMMENT_STATE */
pub const COMMENT_STATE: c_int = 91; /* gzip comment -> HCRC_STATE */
pub const HCRC_STATE: c_int = 103;   /* gzip header CRC -> BUSY_STATE */
pub const BUSY_STATE: c_int = 113;   /* deflate -> FINISH_STATE */
pub const FINISH_STATE: c_int = 666; /* stream complete */
/* Stream status */


/* Data structure describing a single value and its code string. */
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ct_data {
    pub fc: ct_data_fc,
    pub dl: ct_data_dl,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union ct_data_fc {
    pub freq: u16, /* frequency count */
    pub code: u16, /* bit string */
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union ct_data_dl {
    pub dad: u16, /* father node in Huffman tree */
    pub len: u16, /* length of bit string */
}

#[repr(C)]
pub struct tree_desc {
    pub dyn_tree: *mut ct_data,           /* the dynamic tree */
    pub max_code: c_int,                  /* largest code with non zero frequency */
    pub stat_desc: *const static_tree_desc, /* the corresponding static tree */
}

pub type Pos = u16;
pub type IPos = c_uint;
/* A Pos is an index in the character window. We use short instead of int to
 * save space in the various tables. IPos is used only for parameter passing.
 */

#[repr(C)]
pub struct deflate_state {
    pub strm: *mut z_stream,    /* pointer back to this zlib stream */
    pub status: c_int,          /* as the name implies */
    pub pending_buf: *mut c_uchar, /* output still pending */
    pub pending_buf_size: c_ulong, /* size of pending_buf */
    pub pending_out: *mut c_uchar, /* next pending byte to output to the stream */
    pub pending: u32,           /* nb of bytes in the pending buffer */
    pub wrap: c_int,            /* bit 0 true for zlib, bit 1 true for gzip */
    pub gzhead: gz_headerp,     /* gzip header information to write */
    pub gzindex: u32,           /* where in extra, name, or comment */
    pub method: c_uchar,           /* can only be DEFLATED */
    pub last_flush: c_int,      /* value of flush param for previous deflate call */

    #[cfg(feature = "x86_pclmulqdq_crc")]
    pub crc0: [c_uint; 4 * 5],

                /* used by deflate.rs: */

    pub w_size: c_uint,         /* LZ77 window size (32K by default) */
    pub w_bits: c_uint,         /* log2(w_size)  (8..16) */
    pub w_mask: c_uint,         /* w_size - 1 */

    pub window: *mut c_uchar,
    /* Sliding window. Input bytes are read into the second half of the window,
     * and move to the first half later to keep a dictionary of at least wSize
     * bytes. With this organization, matches are limited to a distance of
     * wSize-MAX_MATCH bytes, but this ensures that IO is always
     * performed with a length multiple of the block size. Also, it limits
     * the window size to 64K, which is quite useful on MSDOS.
     * To do: use the user input buffer as sliding window.
     */

    pub window_size: c_ulong,
    /* Actual size of window: 2*wSize, except when the user input buffer
     * is directly used as sliding window.
     */

    pub prev: *mut Pos,
    /* Link to older string with same hash index. To limit the size of this
     * array to 64K, this link is maintained only for the last 32K strings.
     * An index in this array is thus a window index modulo 32K.
     */

    pub head: *mut Pos, /* Heads of the hash chains or NIL. */

    pub ins_h: c_uint,   /* hash index of string to be inserted */
    pub hash_size: c_uint, /* number of elements in hash table */
    pub hash_bits: c_uint, /* log2(hash_size) */
    pub hash_mask: c_uint, /* hash_size-1 */

    #[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
    pub hash_shift: c_uint,
    /* Number of bits by which ins_h must be shifted at each input
     * step. It must be such that after MIN_MATCH steps, the oldest
     * byte no longer takes part in the hash key, that is:
     *   hash_shift * MIN_MATCH >= hash_bits
     */

    pub block_start: c_long,
    /* Window position at the beginning of the current output block. Gets
     * negative when the window is moved backwards.
     */

    pub match_length: c_uint,   /* length of best match */
    pub prev_match: IPos,       /* previous match */
    pub match_available: c_int, /* set if previous match exists */
    pub strstart: c_uint,       /* start of string to insert */
    pub match_start: c_uint,    /* start of matching string */
    pub lookahead: c_uint,      /* number of valid bytes ahead in window */

    pub prev_length: c_uint,
    /* Length of the best match at previous step. Matches not greater than this
     * are discarded. This is used in the lazy match evaluation.
     */

    pub max_chain_length: c_uint,
    /* To speed up deflation, hash chains are never searched beyond this
     * length.  A higher limit improves compression ratio but degrades the
     * speed.
     */

    pub max_lazy_match: c_uint,
    /* Attempt to find a better match only when the current match is strictly
     * smaller than this value. This mechanism is used only for compression
     * levels >= 4.
     */

    pub level: c_int,    /* compression level (1..9) */
    pub strategy: c_int, /* favor or force Huffman coding*/

    pub good_match: c_uint,
    /* Use a faster search when the previous match is longer than this */

    pub nice_match: c_int, /* Stop searching when current match exceeds this */

                /* used by trees.rs: */

    pub dyn_ltree: [ct_data; HEAP_SIZE],       /* literal and length tree */
    pub dyn_dtree: [ct_data; 2 * D_CODES + 1], /* distance tree */
    pub bl_tree: [ct_data; 2 * BL_CODES + 1],  /* Huffman tree for bit lengths */

    pub l_desc: tree_desc,  /* desc. for literal tree */
    pub d_desc: tree_desc,  /* desc. for distance tree */
    pub bl_desc: tree_desc, /* desc. for bit length tree */

    pub bl_count: [u16; MAX_BITS + 1],
    /* number of codes at each bit length for an optimal tree */

    pub heap: [c_int; 2 * L_CODES + 1], /* heap used to build the Huffman trees */
    pub heap_len: c_int,                /* number of elements in the heap */
    pub heap_max: c_int,                /* element of largest frequency */
    /* The sons of heap[n] are heap[2*n] and heap[2*n+1]. heap[0] is not used.
     * The same heap array is used to build all trees.
     */

    pub depth: [c_uchar; 2 * L_CODES + 1],
    /* Depth of each subtree used as tie breaker for trees of equal frequency
     */

    pub sym_buf: *mut c_uchar, /* buffer for distances and literals/lengths */

    pub lit_bufsize: c_uint,
    /* Size of match buffer for literals/lengths.  There are 4 reasons for
     * limiting lit_bufsize to 64K:
     *   - frequencies can be kept in 16 bit counters
     *   - if compression is not successful for the first block, all input
     *     data is still in the window so we can still emit a stored block even
     *     when input comes from standard input.  (This can also be done for
     *     all blocks if lit_bufsize is not greater than 32K.)
     *   - if compression is not successful for a file smaller than 64K, we can
     *     even emit a stored file instead of a stored block (saving 5 bytes).
     *     This is applicable only for zip (not gzip or zlib).
     *   - creating new Huffman trees less frequently may not provide fast
     *     adaptation to changes in the input data statistics. (Take for
     *     example a binary file with poorly compressible code followed by
     *     a highly compressible string table.) Smaller buffer sizes give
     *     fast adaptation but have of course the overhead of transmitting
     *     trees more frequently.
     *   - I can't count above 4
     */

    pub sym_next: c_uint, /* running index in sym_buf */
    pub sym_end: c_uint,  /* symbol table full when sym_next reaches this */

    pub opt_len: c_ulong,    /* bit length of current block with optimal trees */
    pub static_len: c_ulong, /* bit length of current block with static trees */
    pub matches: c_uint,     /* number of string matches in current block */
    pub insert: c_uint,      /* bytes at end of window left to insert */

    #[cfg(feature = "zlib_debug")]
    pub compressed_len: c_ulong, /* total bit length of compressed file mod 2^32 */
    #[cfg(feature = "zlib_debug")]
    pub bits_sent: c_ulong, /* bit length of compressed data sent mod 2^32 */

    pub bi_buf: u32,
    /* Output buffer. bits are inserted starting at the bottom (least
     * significant bits).
     */
    pub bi_valid: c_int,
    /* Number of valid bits in bi_buf.  All bits above the last valid bit
     * are always zero.
     */

    pub high_water: c_ulong,
    /* High water mark offset in window for initialized bytes -- bytes above
     * this are set to zero in order to avoid memory check warnings when
     * longest match routines access bytes past the input.  This is then
     * updated to the new high water mark.
     */
    pub block_open: c_int,
    /* Whether or not a block is currently open for the QUICK deflation scheme.
     * This is set to 1 if there is an active block, or 0 if the block was just
     * closed.
     */
    pub reproducible: c_int,
    /* Whether reproducible compression results are required.
     */
}

impl deflate_state {
    pub fn max_insert_length(&self) -> c_uint {
        self.max_lazy_match
    }
    /* Insert new strings in the hash table only if the match length is not
     * greater than this length. This saves time but degrades compression.
     * max_insert_length is used only for compression levels <= 3.
     */
}

#[derive(Clone, Copy, PartialEq)]
pub enum block_state {
    need_more,      /* block not completed, need more input or more output */
    block_done,     /* block flush performed */
    finish_started, /* finish started, need only more output at next deflate */
    finish_done,    /* finish done, accept no more input or output */
}

/* Output a byte on the stream.
 * IN assertion: there is enough room in pending_buf.
 */
macro_rules! put_byte {
    ($s:expr, $c:expr) => {
        let c = $c as core::ffi::c_uchar;
        let pending = (*$s).pending;
        (*$s).pending += 1;
        *(*$s).pending_buf.add(pending as usize) = c;
    };
}
pub(crate) use put_byte;

/* ===========================================================================
 * Output a short LSB first on the stream.
 * IN assertion: there is enough room in pending_buf.
 */
#[inline]
pub unsafe fn put_short(s: *mut deflate_state, w: u16) {
    #[cfg(feature = "unaligned_ok")]
    {
        ((*s).pending_buf.add((*s).pending as usize) as *mut u16).write_unaligned(w);
        (*s).pending += 2;
    }
    #[cfg(not(feature = "unaligned_ok"))]
    {
        put_byte!(s, w & 0xff);
        put_byte!(s, (w >> 8) & 0xff);
    }
}

/* ===========================================================================
 * Output a short MSB first on the stream.
 * IN assertion: there is enough room in pending_buf.
 */
#[inline]
pub unsafe fn put_short_msb(s: *mut deflate_state, w: u16) {
    put_byte!(s, (w >> 8) & 0xff);
    put_byte!(s, w & 0xff);
}

/* ===========================================================================
 * Output a 32-bit unsigned int LSB first on the stream.
 * IN assertion: there is enough room in pending_buf.
 */
#[inline]
pub unsafe fn put_uint32(s: *mut deflate_state, dw: u32) {
    #[cfg(feature = "unaligned_ok")]
    {
        ((*s).pending_buf.add((*s).pending as usize) as *mut u32).write_unaligned(dw);
        (*s).pending += 4;
    }
    #[cfg(not(feature = "unaligned_ok"))]
    {
        put_byte!(s, dw & 0xff);
        put_byte!(s, (dw >> 8) & 0xff);
        put_byte!(s, (dw >> 16) & 0xff);
        put_byte!(s, (dw >> 24) & 0xff);
    }
}

/* ===========================================================================
 * Output a 32-bit unsigned int MSB first on the stream.
 * IN assertion: there is enough room in pending_buf.
 */
#[inline]
pub unsafe fn put_uint32_msb(s: *mut deflate_state, dw: u32) {
    #[cfg(feature = "unaligned_ok")]
    {
        ((*s).pending_buf.add((*s).pending as usize) as *mut u32).write_unaligned(ZSWAP32!(dw));
        (*s).pending += 4;
    }
    #[cfg(not(feature = "unaligned_ok"))]
    {
        put_byte!(s, (dw >> 24) & 0xff);
        put_byte!(s, (dw >> 16) & 0xff);
        put_byte!(s, (dw >> 8) & 0xff);
        put_byte!(s, dw & 0xff);
    }
}


pub const MIN_LOOKAHEAD: c_uint = MAX_MATCH + MIN_MATCH + 1;
/* Minimum amount of lookahead, except at the end of the input file.
 * See deflate.rs for comments about the MIN_MATCH+1.
 */

macro_rules! MAX_DIST {
    ($s:expr) => {
        ((*$s).w_size - $crate::deflate::MIN_LOOKAHEAD)
    };
}
pub(crate) use MAX_DIST;
/* In order to simplify the code, particularly on 16 bit machines, match
 * distances are limited to MAX_DIST instead of WSIZE.
 */

pub const WIN_INIT: c_uint = MAX_MATCH;
/* Number of bytes after end of data in window to initialize in order to avoid
   memory checker errors from longest match routines */

macro_rules! d_code {
    ($dist:expr) => {
        if $dist < 256 { zng_dist_code[$dist as usize] } else { zng_dist_code[256 + ($dist >> 7) as usize] }
    };
}
pub(crate) use d_code;
/* Mapping from a distance to a distance code. dist is the distance - 1 and
 * must not have side effects. zng_dist_code[256] and zng_dist_code[257] are never
 * used.
 */

/* Inline versions of _tr_tally for speed: */

#[cfg(not(feature = "zlib_debug"))]
macro_rules! zng_tr_tally_lit {
    ($s:expr, $c:expr, $flush:ident) => {{
        let cc: core::ffi::c_uchar = $c;
        let sym_next = (*$s).sym_next;
        (*$s).sym_next += 1;
        *(*$s).sym_buf.add(sym_next as usize) = 0;
        let sym_next = (*$s).sym_next;
        (*$s).sym_next += 1;
        *(*$s).sym_buf.add(sym_next as usize) = 0;
        let sym_next = (*$s).sym_next;
        (*$s).sym_next += 1;
        *(*$s).sym_buf.add(sym_next as usize) = cc;
        (*$s).dyn_ltree[cc as usize].fc.freq += 1;
        $flush = ((*$s).sym_next == (*$s).sym_end) as c_int;
    }};
}
#[cfg(not(feature = "zlib_debug"))]
macro_rules! zng_tr_tally_dist {
    ($s:expr, $distance:expr, $length:expr, $flush:ident) => {{
        let len: core::ffi::c_uchar = $length as core::ffi::c_uchar;
        let mut dist: core::ffi::c_uint = $distance as core::ffi::c_uint;
        let sym_next = (*$s).sym_next;
        (*$s).sym_next += 1;
        *(*$s).sym_buf.add(sym_next as usize) = dist as core::ffi::c_uchar;
        let sym_next = (*$s).sym_next;
        (*$s).sym_next += 1;
        *(*$s).sym_buf.add(sym_next as usize) = (dist >> 8) as core::ffi::c_uchar;
        let sym_next = (*$s).sym_next;
        (*$s).sym_next += 1;
        *(*$s).sym_buf.add(sym_next as usize) = len;
        dist = dist.wrapping_sub(1);
        (*$s).dyn_ltree[zng_length_code[len as usize] as usize + LITERALS + 1].fc.freq += 1;
        (*$s).dyn_dtree[d_code!(dist) as usize].fc.freq += 1;
        $flush = ((*$s).sym_next == (*$s).sym_end) as c_int;
    }};
}
#[cfg(feature = "zlib_debug")]
macro_rules! zng_tr_tally_lit {
    ($s:expr, $c:expr, $flush:ident) => { $flush = zng_tr_tally($s, 0, $c as core::ffi::c_uint) };
}
#[cfg(feature = "zlib_debug")]
macro_rules! zng_tr_tally_dist {
    ($s:expr, $distance:expr, $length:expr, $flush:ident) => { $flush = zng_tr_tally($s, $distance, $length) };
}

pub(crate) use {zng_tr_tally_dist, zng_tr_tally_lit};

/* ===========================================================================
 * Update a hash value with the given input byte
 * IN  assertion: all calls to to UPDATE_HASH are made with consecutive
 *    input characters, so that a running hash key can be computed from the
 *    previous key instead of complete recalculation each time.
 */

#[cfg(feature = "not_tweak_compiler")]
pub const TRIGGER_LEVEL: c_int = 6;
#[cfg(not(feature = "not_tweak_compiler"))]
pub const TRIGGER_LEVEL: c_int = 5;

#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
macro_rules! UPDATE_HASH {
    ($s:expr, $h:expr, $i:expr) => {{
        let i: c_uint = $i;
        let window = |n: c_uint| *(*$s).window.add(i.wrapping_add(n) as usize) as c_uint;
        if (*$s).level < TRIGGER_LEVEL {
            $h = (3483 * window(0) +
                  23081 * window(1) +
                  6954 * window(2) +
                  20947 * window(3)) & (*$s).hash_mask;
        } else {
            $h = (25881 * window(0) +
                  24674 * window(1) +
                  25811 * window(2)) & (*$s).hash_mask;
        }
    }};
}
#[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
macro_rules! UPDATE_HASH {
    ($s:expr, $h:expr, $i:expr) => {
        $h = (($h << (*$s).hash_shift) ^
            *(*$s).window.add(($i).wrapping_add($crate::zutil::MIN_MATCH - 1) as usize) as c_uint) & (*$s).hash_mask
    };
}
pub(crate) use UPDATE_HASH;

#[cfg(feature = "zlib_debug")]
macro_rules! send_code {
    ($s:expr, $c:expr, $tree:expr, $bit_buf:expr, $bits_valid:expr) => {
        if z_verbose > 2 {
            eprint!("\ncd {:3} ", $c);
        }
        send_bits!($s, (*$tree.add($c as usize)).fc.code as c_int, (*$tree.add($c as usize)).dl.len as c_int, $bit_buf, $bits_valid);
    };
}
#[cfg(not(feature = "zlib_debug"))]
/* Send a code of the given tree. c and tree must not have side effects */
macro_rules! send_code {
    ($s:expr, $c:expr, $tree:expr, $bit_buf:expr, $bits_valid:expr) => {
        send_bits!($s, (*$tree.add($c as usize)).fc.code as c_int, (*$tree.add($c as usize)).dl.len as c_int, $bit_buf, $bits_valid)
    };
}
pub(crate) use send_code;


#[cfg(feature = "zlib_debug")]
macro_rules! send_debug_trace {
    ($s:expr, $value:expr, $length:expr) => {
        Tracevv!(" l {:2} v {:4x} ", $length, $value);
        Assert!($length > 0 && $length <= BIT_BUF_SIZE, c"invalid length");
        (*$s).bits_sent += $length as core::ffi::c_ulong;
    };
}
#[cfg(not(feature = "zlib_debug"))]
macro_rules! send_debug_trace {
    ($s:expr, $value:expr, $length:expr) => {};
}
pub(crate) use send_debug_trace;

/* If not enough room in bit_buf, use (valid) bits from bit_buf and
 * (32 - bit_valid) bits from value, leaving (width - (32-bit_valid))
 * unused bits in value.
 */
macro_rules! send_bits {
    ($s:expr, $t_val:expr, $t_len:expr, $bit_buf:expr, $bits_valid:expr) => {{
        let val: u32 = $t_val as u32;
        let len: u32 = $t_len as u32;
        let total_bits: u32 = $bits_valid as u32 + len;
        $crate::deflate::send_debug_trace!($s, val, len);
        if total_bits < BIT_BUF_SIZE {
            $bit_buf |= val << $bits_valid;
            $bits_valid = total_bits as _;
        } else if $bits_valid as u32 == BIT_BUF_SIZE {
            put_uint32($s, $bit_buf);
            $bit_buf = val;
            $bits_valid = len as _;
        } else {
            $bit_buf |= val << $bits_valid;
            put_uint32($s, $bit_buf);
            $bit_buf = val >> (BIT_BUF_SIZE - $bits_valid as u32);
            $bits_valid = (total_bits - BIT_BUF_SIZE) as _;
        }
    }};
}
pub(crate) use send_bits;

/* deflate.rs -- compress data using the deflation algorithm
 * Copyright (C) 1995-2016 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/*
 *  ALGORITHM
 *
 *      The "deflation" process depends on being able to identify portions
 *      of the input text which are identical to earlier input (within a
 *      sliding window trailing behind the input currently being processed).
 *
 *      The most straightforward technique turns out to be the fastest for
 *      most input files: try all possible matches and select the longest.
 *      The key feature of this algorithm is that insertions into the string
 *      dictionary are very simple and thus fast, and deletions are avoided
 *      completely. Insertions are performed at each input character, whereas
 *      string matches are performed only when the previous match ends. So it
 *      is preferable to spend more time in matches to allow very fast string
 *      insertions and avoid deletions. The matching algorithm for small
 *      strings is inspired from that of Rabin & Karp. A brute force approach
 *      is used to find longer strings when a small match has been found.
 *      A similar algorithm is used in comic (by Jan-Mark Wams) and freeze
 *      (by Leonid Broukhis).
 *         A previous version of this file used a more sophisticated algorithm
 *      (by Fiala and Greene) which is guaranteed to run in linear amortized
 *      time, but has a larger average cost, uses more memory and is patented.
 *      However the F&G algorithm may be faster for some highly redundant
 *      files if the parameter max_chain_length (described below) is too large.
 *
 *  ACKNOWLEDGEMENTS
 *
 *      The idea of lazy evaluation of matches is due to Jan-Mark Wams, and
 *      I found it in 'freeze' written by Leonid Broukhis.
 *      Thanks to many people for bug reports and testing.
 *
 *  REFERENCES
 *
 *      Deutsch, L.P.,"DEFLATE Compressed Data Format Specification".
 *      Available in http://tools.ietf.org/html/rfc1951
 *
 *      A description of the Rabin and Karp algorithm is given in the book
 *         "Algorithms" by R. Sedgewick, Addison-Wesley, p252.
 *
 *      Fiala,E.R., and Greene,D.H.
 *         Data Compression with Finite Windows, Comm.ACM, 32,4 (1989) 490-595
 *
 */

/* @(#) $Id$ */

#[used]
pub static zng_deflate_copyright: [u8; 71] = *b" deflate 1.2.11.f Copyright 1995-2016 Jean-loup Gailly and Mark Adler \0";
/*
  If you use the zlib library in a product, an acknowledgment is welcome
  in the documentation of your product. If for some reason you cannot
  include such an acknowledgment, I would appreciate that you keep this
  copyright string in the executable of your product.
 */

/* ===========================================================================
 *  Architecture-specific hooks.
 */
#[cfg(not(feature = "s390_dfltcc_deflate"))]
#[macro_use]
mod hooks {
    /* Memory management for the deflate state. Useful for allocating arch-specific extension blocks. */
    macro_rules! ZALLOC_STATE {
        ($strm:expr, $items:expr, $size:expr) => { ZALLOC!($strm, $items, $size) };
    }
    macro_rules! ZFREE_STATE {
        ($strm:expr, $addr:expr) => { ZFREE!($strm, $addr) };
    }
    macro_rules! ZCOPY_STATE {
        ($dst:expr, $src:expr, $size:expr) => { copy_nonoverlapping($src as *const c_uchar, $dst as *mut c_uchar, $size) };
    }
    /* Memory management for the window. Useful for allocation the aligned window. */
    macro_rules! ZALLOC_WINDOW {
        ($strm:expr, $items:expr, $size:expr) => { ZALLOC!($strm, $items, $size) };
    }
    macro_rules! TRY_FREE_WINDOW {
        ($strm:expr, $addr:expr) => { TRY_FREE!($strm, $addr) };
    }
    /* Invoked at the beginning of deflateSetDictionary(). Useful for checking arch-specific window data. */
    macro_rules! DEFLATE_SET_DICTIONARY_HOOK {
        ($strm:expr, $dict:expr, $dict_len:expr) => {};
    }
    /* Invoked at the beginning of deflateGetDictionary(). Useful for adjusting arch-specific window data. */
    macro_rules! DEFLATE_GET_DICTIONARY_HOOK {
        ($strm:expr, $dict:expr, $dict_len:expr) => {};
    }
    /* Invoked at the end of deflateResetKeep(). Useful for initializing arch-specific extension blocks. */
    macro_rules! DEFLATE_RESET_KEEP_HOOK {
        ($strm:expr) => {};
    }
    /* Invoked at the beginning of deflateParams(). Useful for updating arch-specific compression parameters. */
    macro_rules! DEFLATE_PARAMS_HOOK {
        ($strm:expr, $level:expr, $strategy:expr) => {};
    }
    /* Adjusts the upper bound on compressed data length based on compression parameters and uncompressed data length.
     * Useful when arch-specific deflation code behaves differently than regular zlib-ng algorithms. */
    macro_rules! DEFLATE_BOUND_ADJUST_COMPLEN {
        ($strm:expr, $complen:expr, $sourceLen:expr) => {};
    }
    /* Returns whether an optimistic upper bound on compressed data length should *not* be used.
     * Useful when arch-specific deflation code behaves differently than regular zlib-ng algorithms. */
    macro_rules! DEFLATE_NEED_CONSERVATIVE_BOUND {
        ($strm:expr) => { false };
    }
    /* Invoked for each deflate() call. Useful for plugging arch-specific deflation code. */
    macro_rules! DEFLATE_HOOK {
        ($strm:expr, $flush:expr, $bstate:expr) => { false };
    }
    /* Returns whether zlib-ng should compute a checksum. Set to 0 if arch-specific deflation code already does that. */
    macro_rules! DEFLATE_NEED_CHECKSUM {
        ($strm:expr) => { true };
    }
    /* Returns whether reproducibility parameter can be set to a given value. */
    macro_rules! DEFLATE_CAN_SET_REPRODUCIBLE {
        ($strm:expr, $reproducible:expr) => { true };
    }
}

use block_state::*;

type compress_func = unsafe fn(s: *mut deflate_state, flush: c_int) -> block_state;
/* Compression function. Returns the block state after the call. */

pub const NIL: IPos = 0;
/* Tail of hash chains */

/* Values for max_lazy_match, good_match and max_chain_length, depending on
 * the desired pack level (0..9). The values given below have been tuned to
 * exclude worst case performance for pathological files. Better values may be
 * found for specific files.
 */
struct config {
    good_length: u16, /* reduce lazy search above this match length */
    max_lazy: u16,    /* do not perform lazy search above this match length */
    nice_length: u16, /* quit search above this match length */
    max_chain: u16,
    func: compress_func,
}

const fn config(good_length: u16, max_lazy: u16, nice_length: u16, max_chain: u16, func: compress_func) -> config {
    config { good_length, max_lazy, nice_length, max_chain, func }
}

static configuration_table: [config; 10] = [
/*             good lazy nice chain */
/* 0 */ config(0,    0,  0,    0, deflate_stored),  /* store only */

#[cfg(feature = "x86_quick_strategy")]
/* 1 */ config(4,    4,  8,    4, deflate_quick),
#[cfg(feature = "x86_quick_strategy")]
/* 2 */ config(4,    4,  8,    4, deflate_fast), /* max speed, no lazy matches */
#[cfg(not(feature = "x86_quick_strategy"))]
/* 1 */ config(4,    4,  8,    4, deflate_fast), /* max speed, no lazy matches */
#[cfg(not(feature = "x86_quick_strategy"))]
/* 2 */ config(4,    5, 16,    8, deflate_fast),

/* 3 */ config(4,    6, 32,   32, deflate_fast),

#[cfg(feature = "no_medium_strategy")]
/* 4 */ config(4,    4, 16,   16, deflate_slow),  /* lazy matches */
#[cfg(feature = "no_medium_strategy")]
/* 5 */ config(8,   16, 32,   32, deflate_slow),
#[cfg(feature = "no_medium_strategy")]
/* 6 */ config(8,   16, 128, 128, deflate_slow),
#[cfg(not(feature = "no_medium_strategy"))]
/* 4 */ config(4,    4, 16,   16, deflate_medium),  /* lazy matches */
#[cfg(not(feature = "no_medium_strategy"))]
/* 5 */ config(8,   16, 32,   32, deflate_medium),
#[cfg(not(feature = "no_medium_strategy"))]
/* 6 */ config(8,   16, 128, 128, deflate_medium),

/* 7 */ config(8,   32, 128, 256, deflate_slow),
/* 8 */ config(32, 128, 258, 1024, deflate_slow),
/* 9 */ config(32, 258, 258, 4096, deflate_slow)]; /* max compression */

/* Note: the deflate() code requires max_lazy >= MIN_MATCH and max_chain >= 4
 * For deflate_fast() (levels <= 3) good is ignored and lazy has a different
 * meaning.
 */

/* rank Z_BLOCK between Z_NO_FLUSH and Z_PARTIAL_FLUSH */
macro_rules! RANK {
    ($f:expr) => {
        ($f * 2) - if $f > 4 { 9 } else { 0 }
    };
}

/* ===========================================================================
 * Initialize the hash table (avoiding 64K overflow for 16 bit systems).
 * prev[] will be initialized on the fly.
 */
macro_rules! CLEAR_HASH {
    ($s:expr) => {
        {
            *(*$s).head.add(((*$s).hash_size - 1) as usize) = NIL as Pos;
            write_bytes((*$s).head as *mut c_uchar, 0, ((*$s).hash_size - 1) as usize * size_of::<Pos>());
        }
    };
}

/* ===========================================================================
 * Slide the hash table when sliding the window down (could be avoided with 32
 * bit values at the expense of memory usage). We slide even when level == 0 to
 * keep the hash table consistent if we switch back to level > 0 later.
 */
pub unsafe fn slide_hash_c(s: *mut deflate_state) {
    let mut n: c_uint;
    let mut p: *mut Pos;
    let wsize: c_uint = (*s).w_size;

    n = (*s).hash_size;
    p = (*s).head.add(n as usize);
    #[cfg(feature = "not_tweak_compiler")]
    loop {
        p = p.sub(1);
        let m = *p as c_uint;
        *p = if m >= wsize { m - wsize } else { NIL } as Pos;
        n -= 1;
        if n == 0 {
            break;
        }
    }
    /* As of I make this change, gcc (4.8.*) isn't able to vectorize
     * this hot loop using saturated-subtraction on x86-64 architecture.
     * To avoid this defect, we can change the loop such that
     *    o. the pointer advance forward, and
     *    o. demote the variable 'm' to be local to the loop, and
     *       choose type "Pos" (instead of 'unsigned int') for the
     *       variable to avoid unncessary zero-extension.
     */
    #[cfg(not(feature = "not_tweak_compiler"))]
    {
        let mut q: *mut Pos = p.sub(n as usize);
        for _ in 0..n {
            let m: Pos = *q;
            let t: Pos = wsize as Pos;
            *q = if m >= t { m - t } else { NIL as Pos };
            q = q.add(1);
        }
    }

    n = wsize;
    p = (*s).prev.add(n as usize);
    #[cfg(feature = "not_tweak_compiler")]
    loop {
        p = p.sub(1);
        let m = *p as c_uint;
        *p = if m >= wsize { m - wsize } else { NIL } as Pos;
        /* If n is not on any hash chain, prev[n] is garbage but
         * its value will never be used.
         */
        n -= 1;
        if n == 0 {
            break;
        }
    }
    #[cfg(not(feature = "not_tweak_compiler"))]
    {
        let mut q: *mut Pos = p.sub(n as usize);
        for _ in 0..n {
            let m: Pos = *q;
            let t: Pos = wsize as Pos;
            *q = if m >= t { m - t } else { NIL as Pos };
            q = q.add(1);
        }
    }
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_deflateInit_"))]
pub unsafe extern "C" fn deflateInit_(
    strm: *mut z_stream,
    level: c_int,
    version: *const c_char,
    stream_size: c_int,
) -> c_int {
    deflateInit2_(strm, level, Z_DEFLATED, MAX_WBITS, DEF_MEM_LEVEL, Z_DEFAULT_STRATEGY, version, stream_size)
    /* Todo: ignore strm->next_in if we use it as window */
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_deflateInit2_"))]
pub unsafe extern "C" fn deflateInit2_(
    strm: *mut z_stream,
    mut level: c_int,
    method: c_int,
    mut windowBits: c_int,
    memLevel: c_int,
    strategy: c_int,
    version: *const c_char,
    stream_size: c_int,
) -> c_int {
    let window_padding: c_uint = if cfg!(feature = "x86_pclmulqdq_crc") { 8 } else { 0 };
    let s: *mut deflate_state;
    let mut wrap: c_int = 1;
    static my_version: &CStr = crate::PREFIX2!(VERSION);

    #[cfg(feature = "x86_cpuid")]
    x86_check_features();
    #[cfg(feature = "arm_getauxval")]
    arm_check_features();

    if version.is_null() || *version != *my_version.as_ptr() ||
        stream_size != size_of::<z_stream>() as c_int {
        return Z_VERSION_ERROR;
    }
    if strm.is_null() {
        return Z_STREAM_ERROR;
    }

    (*strm).msg = core::ptr::null();
    if (*strm).zalloc.is_none() {
        (*strm).zalloc = Some(zng_calloc);
        (*strm).opaque = core::ptr::null_mut();
    }
    if (*strm).zfree.is_none() {
        (*strm).zfree = Some(zng_cfree);
    }

    if level == Z_DEFAULT_COMPRESSION {
        level = 6;
    }

    if windowBits < 0 { /* suppress zlib wrapper */
        wrap = 0;
        windowBits = windowBits.wrapping_neg();
    } else if cfg!(not(feature = "no_gzip")) && windowBits > 15 {
        wrap = 2; /* write gzip wrapper instead */
        windowBits -= 16;
    }
    if memLevel < 1 || memLevel > MAX_MEM_LEVEL || method != Z_DEFLATED ||
        windowBits < 8 || windowBits > 15 || level < 0 || level > 9 ||
        strategy < 0 || strategy > Z_FIXED || (windowBits == 8 && wrap != 1) {
        return Z_STREAM_ERROR;
    }
    if windowBits == 8 {
        windowBits = 9; /* until 256-byte window bug fixed */
    }

    #[cfg(feature = "x86_quick_strategy")]
    if level == 1 {
        windowBits = 13;
    }

    s = ZALLOC_STATE!(strm, 1, size_of::<deflate_state>()) as *mut deflate_state;
    if s.is_null() {
        return Z_MEM_ERROR;
    }
    (*strm).state = s as *mut internal_state;
    (*s).strm = strm;
    (*s).status = INIT_STATE; /* to pass state test in deflateReset() */

    (*s).wrap = wrap;
    (*s).gzhead = core::ptr::null_mut();
    (*s).w_bits = windowBits as c_uint;
    (*s).w_size = 1 << (*s).w_bits;
    (*s).w_mask = (*s).w_size - 1;

    #[cfg(feature = "x86_sse42_crc_hash")]
    let hash_bits = if x86_cpu_has_sse42 != 0 { 15 } else { memLevel + 7 };
    #[cfg(not(feature = "x86_sse42_crc_hash"))]
    let hash_bits = memLevel + 7;
    (*s).hash_bits = hash_bits as c_uint;

    (*s).hash_size = 1 << (*s).hash_bits;
    (*s).hash_mask = (*s).hash_size - 1;
    #[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
    {
        (*s).hash_shift = ((*s).hash_bits + MIN_MATCH - 1) / MIN_MATCH;
    }

    (*s).window = ZALLOC_WINDOW!(strm, (*s).w_size + window_padding, 2 * size_of::<c_uchar>()) as *mut c_uchar;
    (*s).prev = ZALLOC!(strm, (*s).w_size, size_of::<Pos>()) as *mut Pos;
    core::ptr::write_bytes((*s).prev, 0, (*s).w_size as usize);
    (*s).head = ZALLOC!(strm, (*s).hash_size, size_of::<Pos>()) as *mut Pos;

    (*s).high_water = 0; /* nothing written to s->window yet */

    (*s).lit_bufsize = 1 << (memLevel + 6); /* 16K elements by default */

    /* We overlay pending_buf and sym_buf. This works since the average size
     * for length/distance pairs over any compressed block is assured to be 31
     * bits or less.
     *
     * Analysis: The longest fixed codes are a length code of 8 bits plus 5
     * extra bits, for lengths 131 to 257. The longest fixed distance codes are
     * 5 bits plus 13 extra bits, for distances 16385 to 32768. The longest
     * possible fixed-codes length/distance pair is then 31 bits total.
     *
     * sym_buf starts one-fourth of the way into pending_buf. So there are
     * three bytes in sym_buf for every four bytes in pending_buf. Each symbol
     * in sym_buf is three bytes -- two for the distance and one for the
     * literal/length. As each symbol is consumed, the pointer to the next
     * sym_buf value to read moves forward three bytes. From that symbol, up to
     * 31 bits are written to pending_buf. The closest the written pending_buf
     * bits gets to the next sym_buf symbol to read is just before the last
     * code is written. At that time, 31*(n-2) bits have been written, just
     * after 24*(n-2) bits have been consumed from sym_buf. sym_buf starts at
     * 8*n bits into pending_buf. (Note that the symbol buffer fills when n-1
     * symbols are written.) The closest the writing gets to what is unread is
     * then n+14 bits. Here n is lit_bufsize, which is 16384 by default, and
     * can range from 128 to 32768.
     *
     * Therefore, at a minimum, there are 142 bits of space between what is
     * written and what is read in the overlain buffers, so the symbols cannot
     * be overwritten by the compressed data. That space is actually 139 bits,
     * due to the three-bit fixed-code block header.
     *
     * That covers the case where either Z_FIXED is specified, forcing fixed
     * codes, or when the use of fixed codes is chosen, because that choice
     * results in a smaller compressed block than dynamic codes. That latter
     * condition then assures that the above analysis also covers all dynamic
     * blocks. A dynamic-code block will only be chosen to be emitted if it has
     * fewer bits than a fixed-code block would for the same set of symbols.
     * Therefore its average symbol length is assured to be less than 31. So
     * the compressed data for a dynamic block also cannot overwrite the
     * symbols from which it is being constructed.
     */

    (*s).pending_buf = ZALLOC!(strm, (*s).lit_bufsize, 4) as *mut c_uchar;
    (*s).pending_buf_size = (*s).lit_bufsize as c_ulong * 4;

    if (*s).window.is_null() || (*s).prev.is_null() || (*s).head.is_null() ||
        (*s).pending_buf.is_null() {
        (*s).status = FINISH_STATE;
        (*strm).msg = ERR_MSG!(Z_MEM_ERROR);
        deflateEnd(strm);
        return Z_MEM_ERROR;
    }
    (*s).sym_buf = (*s).pending_buf.add((*s).lit_bufsize as usize);
    (*s).sym_end = ((*s).lit_bufsize - 1) * 3;
    /* We avoid equality with lit_bufsize*3 because of wraparound at 64K
     * on 16 bit machines and because stored blocks are restricted to
     * 64K-1 bytes.
     */

    (*s).level = level;
    (*s).strategy = strategy;
    (*s).method = method as c_uchar;
    (*s).block_open = 0;
    (*s).reproducible = 0;

    deflateReset(strm)
}

/* =========================================================================
 * Check for a valid deflate stream state. Return false if ok, true if not.
 */
unsafe fn deflateStateCheck(strm: *mut z_stream) -> bool {
    let s: *mut deflate_state;
    if strm.is_null() || (*strm).zalloc.is_none() || (*strm).zfree.is_none() {
        return true;
    }
    s = (*strm).state as *mut deflate_state;
    if s.is_null() || (*s).strm != strm || ((*s).status != INIT_STATE &&
                                            !(cfg!(not(feature = "no_gzip")) && (*s).status == GZIP_STATE) &&
                                            (*s).status != EXTRA_STATE &&
                                            (*s).status != NAME_STATE &&
                                            (*s).status != COMMENT_STATE &&
                                            (*s).status != HCRC_STATE &&
                                            (*s).status != BUSY_STATE &&
                                            (*s).status != FINISH_STATE) {
        return true;
    }
    false
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_deflateSetDictionary"))]
pub unsafe extern "C" fn deflateSetDictionary(
    strm: *mut z_stream,
    mut dictionary: *const c_uchar,
    mut dictLength: c_uint,
) -> c_int {
    let s: *mut deflate_state;
    let mut str: c_uint;
    let mut n: c_uint;
    let wrap: c_int;
    let avail: c_uint;
    let next: *const c_uchar;

    if deflateStateCheck(strm) || dictionary.is_null() {
        return Z_STREAM_ERROR;
    }
    s = (*strm).state as *mut deflate_state;
    wrap = (*s).wrap;
    if wrap == 2 || (wrap == 1 && (*s).status != INIT_STATE) || (*s).lookahead != 0 {
        return Z_STREAM_ERROR;
    }

    /* when using zlib wrappers, compute Adler-32 for provided dictionary */
    if wrap == 1 {
        (*strm).adler = (functable.get().adler32)((*strm).adler as u32, dictionary, dictLength as usize) as _;
    }
    DEFLATE_SET_DICTIONARY_HOOK!(strm, dictionary, dictLength); /* hook for IBM Z DFLTCC */
    (*s).wrap = 0;                  /* avoid computing Adler-32 in read_buf */

    /* if dictionary would fill window, just replace the history */
    if dictLength >= (*s).w_size {
        if wrap == 0 {              /* already empty otherwise */
            CLEAR_HASH!(s);
            (*s).strstart = 0;
            (*s).block_start = 0;
            (*s).insert = 0;
        }
        dictionary = dictionary.add((dictLength - (*s).w_size) as usize); /* use the tail */
        dictLength = (*s).w_size;
    }

    /* insert dictionary into window and hash */
    avail = (*strm).avail_in;
    next = (*strm).next_in;
    (*strm).avail_in = dictLength;
    (*strm).next_in = dictionary;
    (functable.get().fill_window)(s);
    while (*s).lookahead >= MIN_MATCH {
        str = (*s).strstart;
        n = (*s).lookahead - (MIN_MATCH - 1);
        (functable.get().insert_string)(s, str as Pos, n);
        (*s).strstart = str + n;
        (*s).lookahead = MIN_MATCH - 1;
        (functable.get().fill_window)(s);
    }
    (*s).strstart += (*s).lookahead;
    (*s).block_start = (*s).strstart as c_long;
    (*s).insert = (*s).lookahead;
    (*s).lookahead = 0;
    (*s).prev_length = MIN_MATCH - 1;
    (*s).match_length = (*s).prev_length;
    (*s).match_available = 0;
    (*strm).next_in = next;
    (*strm).avail_in = avail;
    (*s).wrap = wrap;
    Z_OK
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_deflateGetDictionary"))]
pub unsafe extern "C" fn deflateGetDictionary(strm: *mut z_stream, dictionary: *mut c_uchar, dictLength: *mut c_uint) -> c_int {
    let s: *mut deflate_state;

    if deflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    DEFLATE_GET_DICTIONARY_HOOK!(strm, dictionary, dictLength); /* hook for IBM Z DFLTCC */
    s = (*strm).state as *mut deflate_state;
    let mut len: c_uint = (*s).strstart + (*s).lookahead;
    if len > (*s).w_size {
        len = (*s).w_size;
    }
    if !dictionary.is_null() && len != 0 {
        copy_nonoverlapping((*s).window.add((*s).strstart as usize).add((*s).lookahead as usize).sub(len as usize), dictionary, len as usize);
    }
    if !dictLength.is_null() {
        *dictLength = len;
    }
    Z_OK
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_deflateResetKeep"))]
pub unsafe extern "C" fn deflateResetKeep(strm: *mut z_stream) -> c_int {
    let s: *mut deflate_state;

    if deflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }

    (*strm).total_out = 0;
    (*strm).total_in = 0;
    (*strm).msg = core::ptr::null(); /* use zfree if we ever allocate msg dynamically */
    (*strm).data_type = Z_UNKNOWN;

    s = (*strm).state as *mut deflate_state;
    (*s).pending = 0;
    (*s).pending_out = (*s).pending_buf;

    if (*s).wrap < 0 {
        (*s).wrap = -(*s).wrap; /* was made negative by deflate(..., Z_FINISH); */
    }
    (*s).status = if cfg!(not(feature = "no_gzip")) && (*s).wrap == 2 {
        GZIP_STATE
    } else {
        INIT_STATE
    };

    if cfg!(not(feature = "no_gzip")) && (*s).wrap == 2 {
        crc_reset(s);
    } else {
        (*strm).adler = (functable.get().adler32)(0, core::ptr::null_mut(), 0) as _;
    }
    (*s).last_flush = -2;

    zng_tr_init(s);

    DEFLATE_RESET_KEEP_HOOK!(strm); /* hook for IBM Z DFLTCC */

    Z_OK
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_deflateReset"))]
pub unsafe extern "C" fn deflateReset(strm: *mut z_stream) -> c_int {
    let ret: c_int;

    ret = deflateResetKeep(strm);
    if ret == Z_OK {
        lm_init((*strm).state as *mut deflate_state);
    }
    ret
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_deflateSetHeader"))]
pub unsafe extern "C" fn deflateSetHeader(strm: *mut z_stream, head: gz_headerp) -> c_int {
    if deflateStateCheck(strm) || (*((*strm).state as *mut deflate_state)).wrap != 2 {
        return Z_STREAM_ERROR;
    }
    (*((*strm).state as *mut deflate_state)).gzhead = head;
    Z_OK
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_deflatePending"))]
pub unsafe extern "C" fn deflatePending(strm: *mut z_stream, pending: *mut u32, bits: *mut c_int) -> c_int {
    if deflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    if !pending.is_null() {
        *pending = (*((*strm).state as *mut deflate_state)).pending;
    }
    if !bits.is_null() {
        *bits = (*((*strm).state as *mut deflate_state)).bi_valid;
    }
    Z_OK
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_deflatePrime"))]
pub unsafe extern "C" fn deflatePrime(strm: *mut z_stream, mut bits: c_int, mut value: c_int) -> c_int {
    let s: *mut deflate_state;
    let mut put: c_int;

    if deflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    s = (*strm).state as *mut deflate_state;
    if bits < 0 || bits > BIT_BUF_SIZE as c_int ||
        (*s).sym_buf < (*s).pending_out.wrapping_add((BIT_BUF_SIZE as usize + 7) >> 3) {
        return Z_BUF_ERROR;
    }
    loop {
        put = BIT_BUF_SIZE as c_int - (*s).bi_valid;
        if put > bits {
            put = bits;
        }
        (*s).bi_buf |= (value & 1i32.wrapping_shl(put as u32).wrapping_sub(1)).wrapping_shl((*s).bi_valid as u32) as u32;
        (*s).bi_valid += put;
        zng_tr_flush_bits(s);
        value = value.wrapping_shr(put as u32);
        bits -= put;
        if bits == 0 {
            break;
        }
    }
    Z_OK
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_deflateParams"))]
pub unsafe extern "C" fn deflateParams(strm: *mut z_stream, mut level: c_int, strategy: c_int) -> c_int {
    let s: *mut deflate_state;
    let func: compress_func;

    if deflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    s = (*strm).state as *mut deflate_state;

    if level == Z_DEFAULT_COMPRESSION {
        level = 6;
    }
    if level < 0 || level > 9 || strategy < 0 || strategy > Z_FIXED {
        return Z_STREAM_ERROR;
    }
    DEFLATE_PARAMS_HOOK!(strm, level, strategy); /* hook for IBM Z DFLTCC */
    func = configuration_table[(*s).level as usize].func;

    if (strategy != (*s).strategy || func as usize != configuration_table[level as usize].func as usize) &&
        (*s).last_flush != -2 {
        /* Flush the last buffer: */
        let err: c_int = deflate(strm, Z_BLOCK);
        if err == Z_STREAM_ERROR {
            return err;
        }
        if (*strm).avail_in != 0 || ((*s).strstart as c_long - (*s).block_start) + (*s).lookahead as c_long != 0 {
            return Z_BUF_ERROR;
        }
    }
    if (*s).level != level {
        if (*s).level == 0 && (*s).matches != 0 {
            if (*s).matches == 1 {
                (functable.get().slide_hash)(s);
            } else {
                CLEAR_HASH!(s);
            }
            (*s).matches = 0;
        }
        (*s).level = level;
        (*s).max_lazy_match = configuration_table[level as usize].max_lazy as c_uint;
        (*s).good_match = configuration_table[level as usize].good_length as c_uint;
        (*s).nice_match = configuration_table[level as usize].nice_length as c_int;
        (*s).max_chain_length = configuration_table[level as usize].max_chain as c_uint;
    }
    (*s).strategy = strategy;
    Z_OK
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_deflateTune"))]
pub unsafe extern "C" fn deflateTune(
    strm: *mut z_stream,
    good_length: c_int,
    max_lazy: c_int,
    nice_length: c_int,
    max_chain: c_int,
) -> c_int {
    let s: *mut deflate_state;

    if deflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    s = (*strm).state as *mut deflate_state;
    (*s).good_match = good_length as c_uint;
    (*s).max_lazy_match = max_lazy as c_uint;
    (*s).nice_match = nice_length;
    (*s).max_chain_length = max_chain as c_uint;
    Z_OK
}

/* =========================================================================
 * For the default windowBits of 15 and memLevel of 8, this function returns
 * a close to exact, as well as small, upper bound on the compressed size.
 * They are coded as constants here for a reason--if the #define's are
 * changed, then this function needs to be changed as well.  The return
 * value for 15 and 8 only works for those exact settings.
 *
 * For any setting other than those defaults for windowBits and memLevel,
 * the value returned is a conservative worst case for the maximum expansion
 * resulting from using fixed blocks instead of stored blocks, which deflate
 * can emit on compressed data for some combinations of the parameters.
 *
 * This function could be more sophisticated to provide closer upper bounds for
 * every combination of windowBits and memLevel.  But even the conservative
 * upper bound of about 14% expansion does not seem onerous for output buffer
 * allocation.
 */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_deflateBound"))]
pub unsafe extern "C" fn deflateBound(strm: *mut z_stream, sourceLen: c_ulong) -> c_ulong {
    let s: *mut deflate_state;
    #[allow(unused_mut)]
    let mut complen: c_ulong;
    #[cfg_attr(feature = "no_gzip", allow(unused_mut))]
    let mut wraplen: c_ulong;

    /* conservative upper bound for compressed data */
    complen = sourceLen.wrapping_add(sourceLen.wrapping_add(7) >> 3)
        .wrapping_add(sourceLen.wrapping_add(63) >> 6).wrapping_add(5);
    DEFLATE_BOUND_ADJUST_COMPLEN!(strm, complen, sourceLen); /* hook for IBM Z DFLTCC */

    /* if can't get parameters, return conservative bound plus zlib wrapper */
    if deflateStateCheck(strm) {
        return complen.wrapping_add(6);
    }

    /* compute wrapper length */
    s = (*strm).state as *mut deflate_state;
    match (*s).wrap {
        0 => {                              /* raw deflate */
            wraplen = 0;
        }
        1 => {                              /* zlib wrapper */
            wraplen = 6 + if (*s).strstart != 0 { 4 } else { 0 };
        }
        #[cfg(not(feature = "no_gzip"))]
        2 => {                              /* gzip wrapper */
            wraplen = 18;
            if !(*s).gzhead.is_null() {     /* user-supplied gzip header */
                let mut str: *mut c_uchar;
                if !(*(*s).gzhead).extra.is_null() {
                    wraplen += (2 as c_uint).wrapping_add((*(*s).gzhead).extra_len) as c_ulong;
                }
                str = (*(*s).gzhead).name;
                if !str.is_null() {
                    loop {
                        wraplen += 1;
                        str = str.add(1);
                        if *str.sub(1) == 0 {
                            break;
                        }
                    }
                }
                str = (*(*s).gzhead).comment;
                if !str.is_null() {
                    loop {
                        wraplen += 1;
                        str = str.add(1);
                        if *str.sub(1) == 0 {
                            break;
                        }
                    }
                }
                if (*(*s).gzhead).hcrc != 0 {
                    wraplen += 2;
                }
            }
        }
        _ => {                              /* for compiler happiness */
            wraplen = 6;
        }
    }

    /* if not default parameters, return conservative bound */
    if DEFLATE_NEED_CONSERVATIVE_BOUND!(strm) || /* hook for IBM Z DFLTCC */
        (*s).w_bits != 15 || (*s).hash_bits != 8 + 7 {
        return complen.wrapping_add(wraplen);
    }

    /* default settings: return tight bound for that case */
    sourceLen.wrapping_add(sourceLen >> 12).wrapping_add(sourceLen >> 14)
        .wrapping_add(sourceLen >> 25).wrapping_add(13 - 6).wrapping_add(wraplen)
}

/* =========================================================================
 * Flush as much pending output as possible. All deflate() output, except for
 * some deflate_stored() output, goes through this function so some
 * applications may wish to modify it to avoid allocating a large
 * strm->next_out buffer and copying into it. (See also read_buf()).
 */
pub unsafe fn flush_pending(strm: *mut z_stream) {
    let mut len: u32;
    let s = (*strm).state as *mut deflate_state;

    zng_tr_flush_bits(s);
    len = (*s).pending;
    if len > (*strm).avail_out {
        len = (*strm).avail_out;
    }
    if len == 0 {
        return;
    }

    copy_nonoverlapping((*s).pending_out, (*strm).next_out, len as usize);
    (*strm).next_out = (*strm).next_out.add(len as usize);
    (*s).pending_out = (*s).pending_out.add(len as usize);
    (*strm).total_out += len as usize;
    (*strm).avail_out -= len;
    (*s).pending -= len;
    if (*s).pending == 0 {
        (*s).pending_out = (*s).pending_buf;
    }
}

/* ===========================================================================
 * Update the header CRC with the bytes s->pending_buf[beg..s->pending - 1].
 */
macro_rules! HCRC_UPDATE {
    ($strm:expr, $s:expr, $beg:expr) => {
        if (*(*$s).gzhead).hcrc != 0 && (*$s).pending > $beg {
            (*$strm).adler = crc32((*$strm).adler as _, (*$s).pending_buf.add($beg as usize),
                                   (*$s).pending - $beg) as _;
        }
    };
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_deflate"))]
pub unsafe extern "C" fn deflate(strm: *mut z_stream, flush: c_int) -> c_int {
    let old_flush: c_int; /* value of flush param for previous deflate call */
    let s: *mut deflate_state;

    if deflateStateCheck(strm) || flush > Z_BLOCK || flush < 0 {
        return Z_STREAM_ERROR;
    }
    s = (*strm).state as *mut deflate_state;

    if (*strm).next_out.is_null() ||
        ((*strm).avail_in != 0 && (*strm).next_in.is_null()) ||
        ((*s).status == FINISH_STATE && flush != Z_FINISH) {
        ERR_RETURN!(strm, Z_STREAM_ERROR);
    }
    if (*strm).avail_out == 0 {
        ERR_RETURN!(strm, Z_BUF_ERROR);
    }

    old_flush = (*s).last_flush;
    (*s).last_flush = flush;

    /* Flush as much pending output as possible */
    if (*s).pending != 0 {
        flush_pending(strm);
        if (*strm).avail_out == 0 {
            /* Since avail_out is 0, deflate will be called again with
             * more output space, but possibly with both pending and
             * avail_in equal to zero. There won't be anything to do,
             * but this is not an error situation so make sure we
             * return OK instead of BUF_ERROR at next call of deflate:
             */
            (*s).last_flush = -1;
            return Z_OK;
        }

        /* Make sure there is something to do and avoid duplicate consecutive
         * flushes. For repeated and useless calls with Z_FINISH, we keep
         * returning Z_STREAM_END instead of Z_BUF_ERROR.
         */
    } else if (*strm).avail_in == 0 && RANK!(flush) <= RANK!(old_flush) && flush != Z_FINISH {
        ERR_RETURN!(strm, Z_BUF_ERROR);
    }

    /* User must not provide more input after the first FINISH: */
    if (*s).status == FINISH_STATE && (*strm).avail_in != 0 {
        ERR_RETURN!(strm, Z_BUF_ERROR);
    }

    /* Write the header */
    if (*s).status == INIT_STATE && (*s).wrap == 0 {
        (*s).status = BUSY_STATE;
    }
    if (*s).status == INIT_STATE {
        /* zlib header */
        let mut header: c_uint = (Z_DEFLATED as c_uint + (((*s).w_bits - 8) << 4)) << 8;
        let level_flags: c_uint;

        if (*s).strategy >= Z_HUFFMAN_ONLY || (*s).level < 2 {
            level_flags = 0;
        } else if (*s).level < 6 {
            level_flags = 1;
        } else if (*s).level == 6 {
            level_flags = 2;
        } else {
            level_flags = 3;
        }
        header |= level_flags << 6;
        if (*s).strstart != 0 {
            header |= PRESET_DICT;
        }
        header += 31 - (header % 31);

        put_short_msb(s, header as u16);

        /* Save the adler32 of the preset dictionary: */
        if (*s).strstart != 0 {
            put_uint32_msb(s, (*strm).adler as u32);
        }
        (*strm).adler = (functable.get().adler32)(0, core::ptr::null_mut(), 0) as _;
        (*s).status = BUSY_STATE;

        /* Compression must start with an empty pending buffer */
        flush_pending(strm);
        if (*s).pending != 0 {
            (*s).last_flush = -1;
            return Z_OK;
        }
    }
    #[cfg(not(feature = "no_gzip"))]
    {
        if (*s).status == GZIP_STATE {
            /* gzip header */
            crc_reset(s);
            put_byte!(s, 31);
            put_byte!(s, 139);
            put_byte!(s, 8);
            if (*s).gzhead.is_null() {
                put_uint32(s, 0);
                put_byte!(s, 0);
                put_byte!(s, if (*s).level == 9 {
                    2
                } else if (*s).strategy >= Z_HUFFMAN_ONLY || (*s).level < 2 {
                    4
                } else {
                    0
                });
                put_byte!(s, OS_CODE);
                (*s).status = BUSY_STATE;

                /* Compression must start with an empty pending buffer */
                flush_pending(strm);
                if (*s).pending != 0 {
                    (*s).last_flush = -1;
                    return Z_OK;
                }
            } else {
                put_byte!(s, ((*(*s).gzhead).text != 0) as c_int +
                             if (*(*s).gzhead).hcrc != 0 { 2 } else { 0 } +
                             if (*(*s).gzhead).extra.is_null() { 0 } else { 4 } +
                             if (*(*s).gzhead).name.is_null() { 0 } else { 8 } +
                             if (*(*s).gzhead).comment.is_null() { 0 } else { 16 });
                put_uint32(s, (*(*s).gzhead).time as u32);
                put_byte!(s, if (*s).level == 9 {
                    2
                } else if (*s).strategy >= Z_HUFFMAN_ONLY || (*s).level < 2 {
                    4
                } else {
                    0
                });
                put_byte!(s, (*(*s).gzhead).os & 0xff);
                if !(*(*s).gzhead).extra.is_null() {
                    put_short(s, (*(*s).gzhead).extra_len as u16);
                }
                if (*(*s).gzhead).hcrc != 0 {
                    (*strm).adler = crc32((*strm).adler as _, (*s).pending_buf, (*s).pending) as _;
                }
                (*s).gzindex = 0;
                (*s).status = EXTRA_STATE;
            }
        }
        if (*s).status == EXTRA_STATE {
            if !(*(*s).gzhead).extra.is_null() {
                let mut beg: u32 = (*s).pending; /* start of bytes to update crc */
                let mut left: u32 = ((*(*s).gzhead).extra_len & 0xffff).wrapping_sub((*s).gzindex);

                while (*s).pending.wrapping_add(left) as c_ulong > (*s).pending_buf_size {
                    let copy: u32 = ((*s).pending_buf_size - (*s).pending as c_ulong) as u32;
                    copy_nonoverlapping((*(*s).gzhead).extra.add((*s).gzindex as usize),
                                        (*s).pending_buf.add((*s).pending as usize), copy as usize);
                    (*s).pending = (*s).pending_buf_size as u32;
                    HCRC_UPDATE!(strm, s, beg);
                    (*s).gzindex += copy;
                    flush_pending(strm);
                    if (*s).pending != 0 {
                        (*s).last_flush = -1;
                        return Z_OK;
                    }
                    beg = 0;
                    left -= copy;
                }
                copy_nonoverlapping((*(*s).gzhead).extra.add((*s).gzindex as usize),
                                    (*s).pending_buf.add((*s).pending as usize), left as usize);
                (*s).pending += left;
                HCRC_UPDATE!(strm, s, beg);
                (*s).gzindex = 0;
            }
            (*s).status = NAME_STATE;
        }
        if (*s).status == NAME_STATE {
            if !(*(*s).gzhead).name.is_null() {
                let mut beg: u32 = (*s).pending; /* start of bytes to update crc */
                let mut val: c_uchar;

                loop {
                    if (*s).pending as c_ulong == (*s).pending_buf_size {
                        HCRC_UPDATE!(strm, s, beg);
                        flush_pending(strm);
                        if (*s).pending != 0 {
                            (*s).last_flush = -1;
                            return Z_OK;
                        }
                        beg = 0;
                    }
                    val = *(*(*s).gzhead).name.add((*s).gzindex as usize);
                    (*s).gzindex += 1;
                    put_byte!(s, val);
                    if val == 0 {
                        break;
                    }
                }
                HCRC_UPDATE!(strm, s, beg);
                (*s).gzindex = 0;
            }
            (*s).status = COMMENT_STATE;
        }
        if (*s).status == COMMENT_STATE {
            if !(*(*s).gzhead).comment.is_null() {
                let mut beg: u32 = (*s).pending; /* start of bytes to update crc */
                let mut val: c_uchar;

                loop {
                    if (*s).pending as c_ulong == (*s).pending_buf_size {
                        HCRC_UPDATE!(strm, s, beg);
                        flush_pending(strm);
                        if (*s).pending != 0 {
                            (*s).last_flush = -1;
                            return Z_OK;
                        }
                        beg = 0;
                    }
                    val = *(*(*s).gzhead).comment.add((*s).gzindex as usize);
                    (*s).gzindex += 1;
                    put_byte!(s, val);
                    if val == 0 {
                        break;
                    }
                }
                HCRC_UPDATE!(strm, s, beg);
            }
            (*s).status = HCRC_STATE;
        }
        if (*s).status == HCRC_STATE {
            if (*(*s).gzhead).hcrc != 0 {
                if (*s).pending as c_ulong + 2 > (*s).pending_buf_size {
                    flush_pending(strm);
                    if (*s).pending != 0 {
                        (*s).last_flush = -1;
                        return Z_OK;
                    }
                }
                put_short(s, (*strm).adler as u16);
                crc_reset(s);
            }
            (*s).status = BUSY_STATE;

            /* Compression must start with an empty pending buffer */
            flush_pending(strm);
            if (*s).pending != 0 {
                (*s).last_flush = -1;
                return Z_OK;
            }
        }
    }

    /* Start a new block or continue the current one.
     */
    if (*strm).avail_in != 0 || (*s).lookahead != 0 ||
        (flush != Z_NO_FLUSH && (*s).status != FINISH_STATE) {
        let mut bstate: block_state = need_more;

        bstate = if DEFLATE_HOOK!(strm, flush, &mut bstate) { /* hook for IBM Z DFLTCC */
            bstate
        } else if (*s).level == 0 {
            deflate_stored(s, flush)
        } else if (*s).strategy == Z_HUFFMAN_ONLY {
            deflate_huff(s, flush)
        } else if (*s).strategy == Z_RLE {
            deflate_rle(s, flush)
        } else {
            #[cfg(feature = "x86_quick_strategy")]
            if (*s).level == 1 && x86_cpu_has_sse42 == 0 {
                deflate_fast(s, flush)
            } else {
                (configuration_table[(*s).level as usize].func)(s, flush)
            }
            #[cfg(not(feature = "x86_quick_strategy"))]
            (configuration_table[(*s).level as usize].func)(s, flush)
        };

        if bstate == finish_started || bstate == finish_done {
            (*s).status = FINISH_STATE;
        }
        if bstate == need_more || bstate == finish_started {
            if (*strm).avail_out == 0 {
                (*s).last_flush = -1; /* avoid BUF_ERROR next call, see above */
            }
            return Z_OK;
            /* If flush != Z_NO_FLUSH && avail_out == 0, the next call
             * of deflate should use the same flush parameter to make sure
             * that the flush is complete. So we don't have to output an
             * empty block here, this will be done at next call. This also
             * ensures that for a very small output buffer, we emit at most
             * one empty block.
             */
        }
        if bstate == block_done {
            if flush == Z_PARTIAL_FLUSH {
                zng_tr_align(s);
            } else if flush != Z_BLOCK { /* FULL_FLUSH or SYNC_FLUSH */
                zng_tr_stored_block(s, core::ptr::null_mut(), 0, 0);
                /* For a full flush, this empty block will be recognized
                 * as a special marker by inflate_sync().
                 */
                if flush == Z_FULL_FLUSH {
                    CLEAR_HASH!(s); /* forget history */
                    if (*s).lookahead == 0 {
                        (*s).strstart = 0;
                        (*s).block_start = 0;
                        (*s).insert = 0;
                    }
                }
            }
            flush_pending(strm);
            if (*strm).avail_out == 0 {
                (*s).last_flush = -1; /* avoid BUF_ERROR at next call, see above */
                return Z_OK;
            }
        }
    }

    if flush != Z_FINISH {
        return Z_OK;
    }
    if (*s).wrap <= 0 {
        return Z_STREAM_END;
    }

    /* Write the trailer */
    if cfg!(not(feature = "no_gzip")) && (*s).wrap == 2 {
        #[cfg(feature = "x86_pclmulqdq_crc")]
        crc_finalize(s);
        put_uint32(s, (*strm).adler as u32);
        put_uint32(s, (*strm).total_in as u32);
    } else {
        put_uint32_msb(s, (*strm).adler as u32);
    }
    flush_pending(strm);
    /* If avail_out is zero, the application will call deflate again
     * to flush the rest.
     */
    if (*s).wrap > 0 {
        (*s).wrap = -(*s).wrap; /* write the trailer only once! */
    }
    if (*s).pending != 0 { Z_OK } else { Z_STREAM_END }
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_deflateEnd"))]
pub unsafe extern "C" fn deflateEnd(strm: *mut z_stream) -> c_int {
    let status: c_int;

    if deflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    let state = (*strm).state as *mut deflate_state;

    status = (*state).status;

    /* Deallocate in reverse order of allocations: */
    TRY_FREE!(strm, (*state).pending_buf);
    TRY_FREE!(strm, (*state).head);
    TRY_FREE!(strm, (*state).prev);
    TRY_FREE_WINDOW!(strm, (*state).window);

    ZFREE_STATE!(strm, state);
    (*strm).state = core::ptr::null_mut();

    if status == BUSY_STATE { Z_DATA_ERROR } else { Z_OK }
}

/* =========================================================================
 * Copy the source state to the destination state.
 */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_deflateCopy"))]
pub unsafe extern "C" fn deflateCopy(dest: *mut z_stream, source: *mut z_stream) -> c_int {
    let ds: *mut deflate_state;
    let ss: *mut deflate_state;

    if deflateStateCheck(source) || dest.is_null() {
        return Z_STREAM_ERROR;
    }

    ss = (*source).state as *mut deflate_state;

    copy_nonoverlapping(source as *const c_uchar, dest as *mut c_uchar, size_of::<z_stream>());

    ds = ZALLOC_STATE!(dest, 1, size_of::<deflate_state>()) as *mut deflate_state;
    if ds.is_null() {
        return Z_MEM_ERROR;
    }
    (*dest).state = ds as *mut internal_state;
    ZCOPY_STATE!(ds, ss, size_of::<deflate_state>());
    (*ds).strm = dest;

    (*ds).window = ZALLOC_WINDOW!(dest, (*ds).w_size, 2 * size_of::<c_uchar>()) as *mut c_uchar;
    (*ds).prev = ZALLOC!(dest, (*ds).w_size, size_of::<Pos>()) as *mut Pos;
    (*ds).head = ZALLOC!(dest, (*ds).hash_size, size_of::<Pos>()) as *mut Pos;
    (*ds).pending_buf = ZALLOC!(dest, (*ds).lit_bufsize, 4) as *mut c_uchar;

    if (*ds).window.is_null() || (*ds).prev.is_null() || (*ds).head.is_null() ||
        (*ds).pending_buf.is_null() {
        deflateEnd(dest);
        return Z_MEM_ERROR;
    }

    copy_nonoverlapping((*ss).window, (*ds).window, (*ds).w_size as usize * 2 * size_of::<c_uchar>());
    copy_nonoverlapping((*ss).prev as *mut c_uchar, (*ds).prev as *mut c_uchar, (*ds).w_size as usize * size_of::<Pos>());
    copy_nonoverlapping((*ss).head as *mut c_uchar, (*ds).head as *mut c_uchar, (*ds).hash_size as usize * size_of::<Pos>());
    copy_nonoverlapping((*ss).pending_buf, (*ds).pending_buf, (*ds).pending_buf_size as usize);

    (*ds).pending_out = (*ds).pending_buf.offset((*ss).pending_out.offset_from((*ss).pending_buf));
    (*ds).sym_buf = (*ds).pending_buf.add((*ds).lit_bufsize as usize);

    (*ds).l_desc.dyn_tree = &raw mut (*ds).dyn_ltree as *mut ct_data;
    (*ds).d_desc.dyn_tree = &raw mut (*ds).dyn_dtree as *mut ct_data;
    (*ds).bl_desc.dyn_tree = &raw mut (*ds).bl_tree as *mut ct_data;

    Z_OK
}

/* ===========================================================================
 * Read a new buffer from the current input stream, update the adler32
 * and total number of bytes read.  All deflate() input goes through
 * this function so some applications may wish to modify it to avoid
 * allocating a large strm->next_in buffer and copying from it.
 * (See also flush_pending()).
 */
pub unsafe fn read_buf(strm: *mut z_stream, buf: *mut c_uchar, size: c_uint) -> c_uint {
    let state = (*strm).state as *mut deflate_state;
    let mut len: u32 = (*strm).avail_in;

    if len > size {
        len = size;
    }
    if len == 0 {
        return 0;
    }

    (*strm).avail_in -= len;

    if !DEFLATE_NEED_CHECKSUM!(strm) {
        copy_nonoverlapping((*strm).next_in, buf, len as usize);
    } else if cfg!(not(feature = "no_gzip")) && (*state).wrap == 2 {
        copy_with_crc(strm, buf, len as c_ulong);
    } else {
        copy_nonoverlapping((*strm).next_in, buf, len as usize);
        if (*state).wrap == 1 {
            (*strm).adler = (functable.get().adler32)((*strm).adler as u32, buf, len as usize) as _;
        }
    }
    (*strm).next_in = (*strm).next_in.add(len as usize);
    (*strm).total_in += len as usize;

    len
}

/* ===========================================================================
 * Initialize the "longest match" routines for a new zlib stream
 */
unsafe fn lm_init(s: *mut deflate_state) {
    (*s).window_size = 2 * (*s).w_size as c_ulong;

    CLEAR_HASH!(s);

    /* Set the default configuration parameters:
     */
    (*s).max_lazy_match = configuration_table[(*s).level as usize].max_lazy as c_uint;
    (*s).good_match = configuration_table[(*s).level as usize].good_length as c_uint;
    (*s).nice_match = configuration_table[(*s).level as usize].nice_length as c_int;
    (*s).max_chain_length = configuration_table[(*s).level as usize].max_chain as c_uint;

    (*s).strstart = 0;
    (*s).block_start = 0;
    (*s).lookahead = 0;
    (*s).insert = 0;
    (*s).prev_length = MIN_MATCH - 1;
    (*s).match_length = (*s).prev_length;
    (*s).match_available = 0;
    (*s).match_start = 0;
    (*s).ins_h = 0;
}

/* ===========================================================================
 * Check that the match at match_start is indeed a match.
 */
#[cfg(feature = "zlib_debug")]
pub unsafe fn check_match(s: *mut deflate_state, mut start: IPos, mut r#match: IPos, mut length: c_int) {
    /* check that the match is indeed a match */
    if core::slice::from_raw_parts((*s).window.add(r#match as usize), length as usize) !=
        core::slice::from_raw_parts((*s).window.add(start as usize), length as usize) {
        eprintln!(" start {}, match {}, length {}", start, r#match, length);
        loop {
            eprint!("{}{}", *(*s).window.add(r#match as usize) as char, *(*s).window.add(start as usize) as char);
            r#match += 1;
            start += 1;
            length -= 1;
            if length == 0 {
                break;
            }
        }
        z_error(c"invalid match");
    }
    if z_verbose > 1 {
        eprint!("\\[{},{}]", start - r#match, length);
        while length != 0 {
            eprint!("{}", *(*s).window.add(start as usize) as char);
            start += 1;
            length -= 1;
        }
    }
}
#[cfg(not(feature = "zlib_debug"))]
pub unsafe fn check_match(s: *mut deflate_state, start: IPos, r#match: IPos, length: c_int) {}

/* ===========================================================================
 * Fill the window when the lookahead becomes insufficient.
 * Updates strstart and lookahead.
 *
 * IN assertion: lookahead < MIN_LOOKAHEAD
 * OUT assertions: strstart <= window_size-MIN_LOOKAHEAD
 *    At least one byte has been read, or avail_in == 0; reads are
 *    performed for at least two bytes (required for the zip translate_eol
 *    option -- not supported here).
 */
pub unsafe fn fill_window_c(s: *mut deflate_state) {
    let mut n: c_uint;
    let mut more: c_uint; /* Amount of free space at the end of the window. */
    let wsize: c_uint = (*s).w_size;

    Assert!((*s).lookahead < MIN_LOOKAHEAD, c"already enough lookahead");

    loop {
        more = ((*s).window_size - (*s).lookahead as c_ulong - (*s).strstart as c_ulong) as c_uint;

        /* If the window is almost full and there is insufficient lookahead,
         * move the upper half to the lower one to make room in the upper half.
         */
        if (*s).strstart >= wsize + MAX_DIST!(s) {

            copy_nonoverlapping((*s).window.add(wsize as usize), (*s).window, (wsize - more) as usize);
            (*s).match_start = (*s).match_start.wrapping_sub(wsize);
            (*s).strstart -= wsize; /* we now have strstart >= MAX_DIST */

            (*s).block_start -= wsize as c_long;
            if (*s).insert > (*s).strstart {
                (*s).insert = (*s).strstart;
            }
            (functable.get().slide_hash)(s);
            more += wsize;
        }
        if (*(*s).strm).avail_in == 0 {
            break;
        }

        /* If there was no sliding:
         *    strstart <= WSIZE+MAX_DIST-1 && lookahead <= MIN_LOOKAHEAD - 1 &&
         *    more == window_size - lookahead - strstart
         * => more >= window_size - (MIN_LOOKAHEAD-1 + WSIZE + MAX_DIST-1)
         * => more >= window_size - 2*WSIZE + 2
         * In the BIG_MEM or MMAP case (not yet supported),
         *   window_size == input_size + MIN_LOOKAHEAD  &&
         *   strstart + s->lookahead <= input_size => more >= MIN_LOOKAHEAD.
         * Otherwise, window_size == 2*WSIZE so more >= 2.
         * If there was sliding, more >= WSIZE. So in all cases, more >= 2.
         */
        Assert!(more >= 2, c"more < 2");

        n = read_buf(
            (*s).strm,
            (*s).window.add((*s).strstart as usize + (*s).lookahead as usize),
            more,
        );
        (*s).lookahead += n;

        /* Initialize the hash value now that we have some input: */
        if (*s).lookahead + (*s).insert >= MIN_MATCH {
            let str: c_uint = (*s).strstart - (*s).insert;
            (*s).ins_h = *(*s).window.add(str as usize) as c_uint;
            if str >= 1 {
                (functable.get().insert_string)(s, (str + 2 - MIN_MATCH) as Pos, 1);
            }
            const _: () = assert!(MIN_MATCH == 3, "Call insert_string() MIN_MATCH-3 more times");
            let count: c_uint;
            if UNLIKELY((*s).lookahead == 1) {
                count = (*s).insert - 1;
            } else {
                count = (*s).insert;
            }
            (functable.get().insert_string)(s, str as Pos, count);
            (*s).insert -= count;
        }
        /* If the whole input has less than MIN_MATCH bytes, ins_h is garbage,
         * but this is not important since only literal bytes will be emitted.
         */
        if !((*s).lookahead < MIN_LOOKAHEAD && (*(*s).strm).avail_in != 0) {
            break;
        }
    }

    /* If the WIN_INIT bytes after the end of the current data have never been
     * written, then zero those bytes in order to avoid memory check reports of
     * the use of uninitialized (or uninitialised as Julian writes) bytes by
     * the longest match routines.  Update the high water mark for the next
     * time through here.  WIN_INIT is set to MAX_MATCH since the longest match
     * routines allow scanning to strstart + MAX_MATCH, ignoring lookahead.
     */
    if (*s).high_water < (*s).window_size {
        let curr: c_ulong = (*s).strstart as c_ulong + (*s).lookahead as c_ulong;
        let mut init: c_ulong;

        if (*s).high_water < curr {
            /* Previous high water mark below current data -- zero WIN_INIT
             * bytes or up to end of window, whichever is less.
             */
            init = (*s).window_size - curr;
            if init > WIN_INIT as c_ulong {
                init = WIN_INIT as c_ulong;
            }
            write_bytes((*s).window.add(curr as usize), 0, init as usize);
            (*s).high_water = curr + init;
        } else if (*s).high_water < curr + WIN_INIT as c_ulong {
            /* High water mark at or above current data, but below current data
             * plus WIN_INIT -- zero out to current data plus WIN_INIT, or up
             * to end of window, whichever is less.
             */
            init = curr + WIN_INIT as c_ulong - (*s).high_water;
            if init > (*s).window_size - (*s).high_water {
                init = (*s).window_size - (*s).high_water;
            }
            write_bytes((*s).window.add((*s).high_water as usize), 0, init as usize);
            (*s).high_water += init;
        }
    }

    Assert!((*s).strstart as c_ulong <= (*s).window_size - MIN_LOOKAHEAD as c_ulong,
            c"not enough room for search");
}

/* ===========================================================================
 * Copy without compression as much as possible from the input stream, return
 * the current block state.
 *
 * In case deflateParams() is used to later switch to a non-zero compression
 * level, s->matches (otherwise unused when storing) keeps track of the number
 * of hash table slides to perform. If s->matches is 1, then one hash table
 * slide will be done when switching. If s->matches is 2, the maximum value
 * allowed here, then the hash table will be cleared, since two or more slides
 * is the same as a clear.
 *
 * deflate_stored() is written to minimize the number of times an input byte is
 * copied. It is most efficient with large input and output buffers, which
 * maximizes the opportunites to have a single copy from next_in to next_out.
 */
unsafe fn deflate_stored(s: *mut deflate_state, flush: c_int) -> block_state {
    /* Smallest worthy block size when not flushing or finishing. By default
     * this is 32K. This can be as small as 507 bytes for memLevel == 1. For
     * large input and output buffers, the stored block size will be larger.
     */
    let mut min_block: c_uint = MIN!((*s).pending_buf_size - 5, (*s).w_size as c_ulong) as c_uint;

    /* Copy as many min_block or larger stored blocks directly to next_out as
     * possible. If flushing, copy the remaining available input to next_out as
     * stored blocks, if there is enough space.
     */
    let mut len: c_uint;
    let mut left: c_uint;
    let mut have: c_uint;
    let mut last: c_int = 0;
    let mut used: c_uint = (*(*s).strm).avail_in;
    loop {
        /* Set len to the maximum size block that we can copy directly with the
         * available input data and output space. Set left to how much of that
         * would be copied from what's left in the window.
         */
        len = MAX_STORED; /* maximum deflate stored block length */
        have = ((*s).bi_valid as c_uint + 42) >> 3; /* number of header bytes */
        if (*(*s).strm).avail_out < have { /* need room for header */
            break;
        }
            /* maximum stored block length that will fit in avail_out: */
        have = (*(*s).strm).avail_out - have;
        left = ((*s).strstart as c_long - (*s).block_start) as c_uint; /* bytes left in window */
        if len as c_ulong > left as c_ulong + (*(*s).strm).avail_in as c_ulong {
            len = left + (*(*s).strm).avail_in; /* limit len to the input */
        }
        if len > have {
            len = have; /* limit len to the output */
        }

        /* If the stored block would be less than min_block in length, or if
         * unable to copy all of the available input when flushing, then try
         * copying to the window and the pending buffer instead. Also don't
         * write an empty block when flushing -- deflate() does that.
         */
        if len < min_block && ((len == 0 && flush != Z_FINISH) || flush == Z_NO_FLUSH || len != left.wrapping_add((*(*s).strm).avail_in)) {
            break;
        }

        /* Make a dummy stored block in pending to get the header bytes,
         * including any pending bits. This also updates the debugging counts.
         */
        last = (flush == Z_FINISH && len == left.wrapping_add((*(*s).strm).avail_in)) as c_int;
        zng_tr_stored_block(s, core::ptr::null_mut(), 0, last);

        /* Replace the lengths in the dummy stored block with len. */
        *(*s).pending_buf.add((*s).pending as usize - 4) = len as c_uchar;
        *(*s).pending_buf.add((*s).pending as usize - 3) = (len >> 8) as c_uchar;
        *(*s).pending_buf.add((*s).pending as usize - 2) = !len as c_uchar;
        *(*s).pending_buf.add((*s).pending as usize - 1) = (!len >> 8) as c_uchar;

        /* Write the stored block header bytes. */
        flush_pending((*s).strm);

        #[cfg(feature = "zlib_debug")]
        {
            /* Update debugging counts for the data about to be copied. */
            (*s).compressed_len += (len << 3) as c_ulong;
            (*s).bits_sent += (len << 3) as c_ulong;
        }

        /* Copy uncompressed bytes from the window to next_out. */
        if left != 0 {
            if left > len {
                left = len;
            }
            copy_nonoverlapping((*s).window.offset((*s).block_start as isize), (*(*s).strm).next_out, left as usize);
            (*(*s).strm).next_out = (*(*s).strm).next_out.add(left as usize);
            (*(*s).strm).avail_out -= left;
            (*(*s).strm).total_out += left as usize;
            (*s).block_start += left as c_long;
            len -= left;
        }

        /* Copy uncompressed bytes directly from next_in to next_out, updating
         * the check value.
         */
        if len != 0 {
            read_buf((*s).strm, (*(*s).strm).next_out, len);
            (*(*s).strm).next_out = (*(*s).strm).next_out.add(len as usize);
            (*(*s).strm).avail_out -= len;
            (*(*s).strm).total_out += len as usize;
        }
        if last != 0 {
            break;
        }
    }

    /* Update the sliding window with the last s->w_size bytes of the copied
     * data, or append all of the copied data to the existing window if less
     * than s->w_size bytes were copied. Also update the number of bytes to
     * insert in the hash tables, in the event that deflateParams() switches to
     * a non-zero compression level.
     */
    used -= (*(*s).strm).avail_in; /* number of input bytes directly copied */
    if used != 0 {
        /* If any input was used, then no unused input remains in the window,
         * therefore s->block_start == s->strstart.
         */
        if used >= (*s).w_size { /* supplant the previous history */
            (*s).matches = 2; /* clear hash */
            copy_nonoverlapping((*(*s).strm).next_in.sub((*s).w_size as usize), (*s).window, (*s).w_size as usize);
            (*s).strstart = (*s).w_size;
            (*s).insert = (*s).strstart;
        } else {
            if (*s).window_size - (*s).strstart as c_ulong <= used as c_ulong {
                /* Slide the window down. */
                (*s).strstart -= (*s).w_size;
                copy_nonoverlapping((*s).window.add((*s).w_size as usize), (*s).window, (*s).strstart as usize);
                if (*s).matches < 2 {
                    (*s).matches += 1; /* add a pending slide_hash() */
                }
                if (*s).insert > (*s).strstart {
                    (*s).insert = (*s).strstart;
                }
            }
            copy_nonoverlapping((*(*s).strm).next_in.sub(used as usize), (*s).window.add((*s).strstart as usize), used as usize);
            (*s).strstart += used;
            (*s).insert += MIN!(used, (*s).w_size - (*s).insert);
        }
        (*s).block_start = (*s).strstart as c_long;
    }
    if (*s).high_water < (*s).strstart as c_ulong {
        (*s).high_water = (*s).strstart as c_ulong;
    }

    /* If the last block was written to next_out, then done. */
    if last != 0 {
        return finish_done;
    }

    /* If flushing and all input has been consumed, then done. */
    if flush != Z_NO_FLUSH && flush != Z_FINISH &&
        (*(*s).strm).avail_in == 0 && (*s).strstart as c_long == (*s).block_start {
        return block_done;
    }

    /* Fill the window with any remaining input. */
    have = ((*s).window_size - (*s).strstart as c_ulong) as c_uint;
    if (*(*s).strm).avail_in > have && (*s).block_start >= (*s).w_size as c_long {
        /* Slide the window down. */
        (*s).block_start -= (*s).w_size as c_long;
        (*s).strstart -= (*s).w_size;
        copy_nonoverlapping((*s).window.add((*s).w_size as usize), (*s).window, (*s).strstart as usize);
        if (*s).matches < 2 {
            (*s).matches += 1; /* add a pending slide_hash() */
        }
        have += (*s).w_size; /* more space now */
        if (*s).insert > (*s).strstart {
            (*s).insert = (*s).strstart;
        }
    }
    if have > (*(*s).strm).avail_in {
        have = (*(*s).strm).avail_in;
    }
    if have != 0 {
        read_buf((*s).strm, (*s).window.add((*s).strstart as usize), have);
        (*s).strstart += have;
        (*s).insert += MIN!(have, (*s).w_size - (*s).insert);
    }
    if (*s).high_water < (*s).strstart as c_ulong {
        (*s).high_water = (*s).strstart as c_ulong;
    }

    /* There was not enough avail_out to write a complete worthy or flushed
     * stored block to next_out. Write a stored block to pending instead, if we
     * have enough input for a worthy block, or if flushing and there is enough
     * room for the remaining input as a stored block in the pending buffer.
     */
    have = ((*s).bi_valid as c_uint + 42) >> 3; /* number of header bytes */
        /* maximum stored block length that will fit in pending: */
    have = MIN!((*s).pending_buf_size - have as c_ulong, MAX_STORED as c_ulong) as c_uint;
    min_block = MIN!(have, (*s).w_size);
    left = ((*s).strstart as c_long - (*s).block_start) as c_uint;
    if left >= min_block ||
        ((left != 0 || flush == Z_FINISH) && flush != Z_NO_FLUSH &&
         (*(*s).strm).avail_in == 0 && left <= have) {
        len = MIN!(left, have);
        last = (flush == Z_FINISH && (*(*s).strm).avail_in == 0 &&
                len == left) as c_int;
        zng_tr_stored_block(s, (*s).window.offset((*s).block_start as isize), len as c_ulong, last);
        (*s).block_start += len as c_long;
        flush_pending((*s).strm);
    }

    /* We've done all we can with the available input and output. */
    if last != 0 { finish_started } else { need_more }
}

/* ===========================================================================
 * For Z_RLE, simply look for runs of bytes, generate matches only of distance
 * one.  Do not maintain a hash table.  (It will be regenerated if this run of
 * deflate switches away from Z_RLE.)
 */
unsafe fn deflate_rle(s: *mut deflate_state, flush: c_int) -> block_state {
    let mut bflush: c_int;      /* set if current block must be flushed */
    let mut prev: c_uint;       /* byte at distance one to match */
    let mut scan: *mut c_uchar;   /* scan goes up to strend for length of run */
    let mut strend: *mut c_uchar;

    loop {
        /* Make sure that we always have enough lookahead, except
         * at the end of the input file. We need MAX_MATCH bytes
         * for the longest run, plus one for the unrolled loop.
         */
        if (*s).lookahead <= MAX_MATCH {
            (functable.get().fill_window)(s);
            if (*s).lookahead <= MAX_MATCH && flush == Z_NO_FLUSH {
                return need_more;
            }
            if (*s).lookahead == 0 {
                break; /* flush the current block */
            }
        }

        /* See how many times the previous byte repeats */
        (*s).match_length = 0;
        if (*s).lookahead >= MIN_MATCH && (*s).strstart > 0 {
            scan = (*s).window.add((*s).strstart as usize - 1);
            prev = *scan as c_uint;
            macro_rules! next_equal {
                () => {{
                    scan = scan.add(1);
                    prev == *scan as c_uint
                }};
            }
            if next_equal!() && next_equal!() && next_equal!() {
                strend = (*s).window.add((*s).strstart as usize).add(MAX_MATCH as usize);
                while next_equal!() && next_equal!() &&
                    next_equal!() && next_equal!() &&
                    next_equal!() && next_equal!() &&
                    next_equal!() && next_equal!() &&
                    scan < strend {}
                (*s).match_length = MAX_MATCH - strend.offset_from(scan) as c_uint;
                if (*s).match_length > (*s).lookahead {
                    (*s).match_length = (*s).lookahead;
                }
            }
            Assert!(scan <= (*s).window.add((*s).window_size as usize - 1), c"wild scan");
        }

        /* Emit match if have run of MIN_MATCH or longer, else emit literal */
        if (*s).match_length >= MIN_MATCH {
            check_match(s, (*s).strstart, (*s).strstart - 1, (*s).match_length as c_int);

            zng_tr_tally_dist!(s, 1, (*s).match_length - MIN_MATCH, bflush);

            (*s).lookahead -= (*s).match_length;
            (*s).strstart += (*s).match_length;
            (*s).match_length = 0;
        } else {
            /* No match, output a literal byte */
            Tracevv!("{}", *(*s).window.add((*s).strstart as usize) as char);
            zng_tr_tally_lit!(s, *(*s).window.add((*s).strstart as usize), bflush);
            (*s).lookahead -= 1;
            (*s).strstart += 1;
        }
        if bflush != 0 {
            FLUSH_BLOCK!(s, false);
        }
    }
    (*s).insert = 0;
    if flush == Z_FINISH {
        FLUSH_BLOCK!(s, true);
        return finish_done;
    }
    if (*s).sym_next != 0 {
        FLUSH_BLOCK!(s, false);
    }
    block_done
}

/* ===========================================================================
 * For Z_HUFFMAN_ONLY, do not look for matches.  Do not maintain a hash table.
 * (It will be regenerated if this run of deflate switches away from Huffman.)
 */
unsafe fn deflate_huff(s: *mut deflate_state, flush: c_int) -> block_state {
    let mut bflush: c_int;      /* set if current block must be flushed */

    loop {
        /* Make sure that we have a literal to write. */
        if (*s).lookahead == 0 {
            (functable.get().fill_window)(s);
            if (*s).lookahead == 0 {
                if flush == Z_NO_FLUSH {
                    return need_more;
                }
                break;          /* flush the current block */
            }
        }

        /* Output a literal byte */
        (*s).match_length = 0;
        Tracevv!("{}", *(*s).window.add((*s).strstart as usize) as char);
        zng_tr_tally_lit!(s, *(*s).window.add((*s).strstart as usize), bflush);
        (*s).lookahead -= 1;
        (*s).strstart += 1;
        if bflush != 0 {
            FLUSH_BLOCK!(s, false);
        }
    }
    (*s).insert = 0;
    if flush == Z_FINISH {
        FLUSH_BLOCK!(s, true);
        return finish_done;
    }
    if (*s).sym_next != 0 {
        FLUSH_BLOCK!(s, false);
    }
    block_done
}

/* =========================================================================
 * Checks whether buffer size is sufficient and whether this parameter is a duplicate.
 */
#[cfg(not(feature = "zlib_compat"))]
unsafe fn deflateSetParamPre(out: &mut *mut zng_deflate_param_value, min_size: usize, param: *mut zng_deflate_param_value) -> bool {
    let mut buf_error: bool = (*param).size < min_size;

    if !(*out).is_null() {
        (**out).status = Z_BUF_ERROR;
        buf_error = true;
    }
    *out = param;
    buf_error
}

/* ========================================================================= */
#[cfg(not(feature = "zlib_compat"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zng_deflateSetParams(strm: *mut z_stream, params: *mut zng_deflate_param_value, count: usize) -> c_int {
    let s: *mut deflate_state;
    let mut new_level: *mut zng_deflate_param_value = null_mut();
    let mut new_strategy: *mut zng_deflate_param_value = null_mut();
    let mut new_reproducible: *mut zng_deflate_param_value = null_mut();
    let mut param_buf_error: bool;
    let mut version_error: bool = false;
    let mut buf_error: bool = false;
    let mut stream_error: bool = false;
    let ret: c_int;
    let val: c_int;

    /* Initialize the statuses. */
    for i in 0..count {
        (*params.add(i)).status = Z_OK;
    }

    /* Check whether the stream state is consistent. */
    if deflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    s = (*strm).state as *mut deflate_state;

    /* Check buffer sizes and detect duplicates. */
    for i in 0..count {
        match (*params.add(i)).param {
            Z_DEFLATE_LEVEL => {
                param_buf_error = deflateSetParamPre(&mut new_level, size_of::<c_int>(), params.add(i));
            }
            Z_DEFLATE_STRATEGY => {
                param_buf_error = deflateSetParamPre(&mut new_strategy, size_of::<c_int>(), params.add(i));
            }
            Z_DEFLATE_REPRODUCIBLE => {
                param_buf_error = deflateSetParamPre(&mut new_reproducible, size_of::<c_int>(), params.add(i));
            }
            _ => {
                (*params.add(i)).status = Z_VERSION_ERROR;
                version_error = true;
                param_buf_error = false;
            }
        }
        if param_buf_error {
            (*params.add(i)).status = Z_BUF_ERROR;
            buf_error = true;
        }
    }
    /* Exit early if small buffers or duplicates are detected. */
    if buf_error {
        return Z_BUF_ERROR;
    }

    /* Apply changes, remember if there were errors. */
    if !new_level.is_null() || !new_strategy.is_null() {
        ret = deflateParams(strm, if new_level.is_null() { (*s).level } else { *((*new_level).buf as *mut c_int) },
                            if new_strategy.is_null() { (*s).strategy } else { *((*new_strategy).buf as *mut c_int) });
        if ret != Z_OK {
            if !new_level.is_null() {
                (*new_level).status = Z_STREAM_ERROR;
            }
            if !new_strategy.is_null() {
                (*new_strategy).status = Z_STREAM_ERROR;
            }
            stream_error = true;
        }
    }
    if !new_reproducible.is_null() {
        val = *((*new_reproducible).buf as *mut c_int);
        if DEFLATE_CAN_SET_REPRODUCIBLE!(strm, val) {
            (*s).reproducible = val;
        } else {
            (*new_reproducible).status = Z_STREAM_ERROR;
            stream_error = true;
        }
    }

    /* Report version errors only if there are no real errors. */
    if stream_error {
        Z_STREAM_ERROR
    } else if version_error {
        Z_VERSION_ERROR
    } else {
        Z_OK
    }
}

/* ========================================================================= */
#[cfg(not(feature = "zlib_compat"))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zng_deflateGetParams(strm: *mut z_stream, params: *mut zng_deflate_param_value, count: usize) -> c_int {
    let s: *mut deflate_state;
    let mut buf_error: bool = false;
    let mut version_error: bool = false;

    /* Initialize the statuses. */
    for i in 0..count {
        (*params.add(i)).status = Z_OK;
    }

    /* Check whether the stream state is consistent. */
    if deflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    s = (*strm).state as *mut deflate_state;

    for i in 0..count {
        let param = params.add(i);
        match (*param).param {
            Z_DEFLATE_LEVEL => {
                if (*param).size < size_of::<c_int>() {
                    (*param).status = Z_BUF_ERROR;
                } else {
                    *((*param).buf as *mut c_int) = (*s).level;
                }
            }
            Z_DEFLATE_STRATEGY => {
                if (*param).size < size_of::<c_int>() {
                    (*param).status = Z_BUF_ERROR;
                } else {
                    *((*param).buf as *mut c_int) = (*s).strategy;
                }
            }
            Z_DEFLATE_REPRODUCIBLE => {
                if (*param).size < size_of::<c_int>() {
                    (*param).status = Z_BUF_ERROR;
                } else {
                    *((*param).buf as *mut c_int) = (*s).reproducible;
                }
            }
            _ => {
                (*param).status = Z_VERSION_ERROR;
                version_error = true;
            }
        }
        if (*param).status == Z_BUF_ERROR {
            buf_error = true;
        }
    }
    if buf_error {
        Z_BUF_ERROR
    } else if version_error {
        Z_VERSION_ERROR
    } else {
        Z_OK
    }
}
