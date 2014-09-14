/* deflate.rs -- internal compression state
 * Copyright (C) 1995-2012 Jean-loup Gailly
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

/* @(#) $Id$ */

use crate::trees::*;
use crate::zutil::*;
use core::ffi::{CStr, c_char, c_int, c_long, c_uchar, c_uint};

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

pub const Buf_size: c_int = 16;
/* size of bit buffer in bi_buf */

pub const INIT_STATE: c_int = 42;
pub const EXTRA_STATE: c_int = 69;
pub const NAME_STATE: c_int = 73;
pub const COMMENT_STATE: c_int = 91;
pub const HCRC_STATE: c_int = 103;
pub const BUSY_STATE: c_int = 113;
pub const FINISH_STATE: c_int = 666;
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
    pub freq: ush, /* frequency count */
    pub code: ush, /* bit string */
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union ct_data_dl {
    pub dad: ush, /* father node in Huffman tree */
    pub len: ush, /* length of bit string */
}

#[repr(C)]
pub struct tree_desc {
    pub dyn_tree: *mut ct_data,           /* the dynamic tree */
    pub max_code: c_int,                  /* largest code with non zero frequency */
    pub stat_desc: *mut static_tree_desc, /* the corresponding static tree */
}

pub type Pos = ush;
pub type Posf = Pos;
pub type IPos = c_uint;
/* A Pos is an index in the character window. We use short instead of int to
 * save space in the various tables. IPos is used only for parameter passing.
 */

#[repr(C)]
pub struct deflate_state {
    pub strm: z_streamp,    /* pointer back to this zlib stream */
    pub status: c_int,          /* as the name implies */
    pub pending_buf: *mut Bytef, /* output still pending */
    pub pending_buf_size: ulg,  /* size of pending_buf */
    pub pending_out: *mut Bytef, /* next pending byte to output to the stream */
    pub pending: uInt,          /* nb of bytes in the pending buffer */
    pub wrap: c_int,            /* bit 0 true for zlib, bit 1 true for gzip */
    pub gzhead: gz_headerp,     /* gzip header information to write */
    pub gzindex: uInt,          /* where in extra, name, or comment */
    pub method: Byte,           /* can only be DEFLATED */
    pub last_flush: c_int,      /* value of flush param for previous deflate call */

                /* used by deflate.rs: */

    pub w_size: uInt,           /* LZ77 window size (32K by default) */
    pub w_bits: uInt,           /* log2(w_size)  (8..16) */
    pub w_mask: uInt,           /* w_size - 1 */

    pub window: *mut Bytef,
    /* Sliding window. Input bytes are read into the second half of the window,
     * and move to the first half later to keep a dictionary of at least wSize
     * bytes. With this organization, matches are limited to a distance of
     * wSize-MAX_MATCH bytes, but this ensures that IO is always
     * performed with a length multiple of the block size. Also, it limits
     * the window size to 64K, which is quite useful on MSDOS.
     * To do: use the user input buffer as sliding window.
     */

    pub window_size: ulg,
    /* Actual size of window: 2*wSize, except when the user input buffer
     * is directly used as sliding window.
     */

    pub prev: *mut Posf,
    /* Link to older string with same hash index. To limit the size of this
     * array to 64K, this link is maintained only for the last 32K strings.
     * An index in this array is thus a window index modulo 32K.
     */

    pub head: *mut Posf, /* Heads of the hash chains or NIL. */

    pub ins_h: uInt,     /* hash index of string to be inserted */
    pub hash_size: uInt, /* number of elements in hash table */
    pub hash_bits: uInt, /* log2(hash_size) */
    pub hash_mask: uInt, /* hash_size-1 */

    pub hash_shift: uInt,
    /* Number of bits by which ins_h must be shifted at each input
     * step. It must be such that after MIN_MATCH steps, the oldest
     * byte no longer takes part in the hash key, that is:
     *   hash_shift * MIN_MATCH >= hash_bits
     */

    pub block_start: c_long,
    /* Window position at the beginning of the current output block. Gets
     * negative when the window is moved backwards.
     */

    pub match_length: uInt,     /* length of best match */
    pub prev_match: IPos,       /* previous match */
    pub match_available: c_int, /* set if previous match exists */
    pub strstart: uInt,         /* start of string to insert */
    pub match_start: uInt,      /* start of matching string */
    pub lookahead: uInt,        /* number of valid bytes ahead in window */

    pub prev_length: uInt,
    /* Length of the best match at previous step. Matches not greater than this
     * are discarded. This is used in the lazy match evaluation.
     */

    pub max_chain_length: uInt,
    /* To speed up deflation, hash chains are never searched beyond this
     * length.  A higher limit improves compression ratio but degrades the
     * speed.
     */

    pub max_lazy_match: uInt,
    /* Attempt to find a better match only when the current match is strictly
     * smaller than this value. This mechanism is used only for compression
     * levels >= 4.
     */

    pub level: c_int,    /* compression level (1..9) */
    pub strategy: c_int, /* favor or force Huffman coding*/

    pub good_match: uInt,
    /* Use a faster search when the previous match is longer than this */

    pub nice_match: c_int, /* Stop searching when current match exceeds this */

                /* used by trees.rs: */

    pub dyn_ltree: [ct_data; HEAP_SIZE],       /* literal and length tree */
    pub dyn_dtree: [ct_data; 2 * D_CODES + 1], /* distance tree */
    pub bl_tree: [ct_data; 2 * BL_CODES + 1],  /* Huffman tree for bit lengths */

    pub l_desc: tree_desc,  /* desc. for literal tree */
    pub d_desc: tree_desc,  /* desc. for distance tree */
    pub bl_desc: tree_desc, /* desc. for bit length tree */

    pub bl_count: [ush; MAX_BITS + 1],
    /* number of codes at each bit length for an optimal tree */

    pub heap: [c_int; 2 * L_CODES + 1], /* heap used to build the Huffman trees */
    pub heap_len: c_int,                /* number of elements in the heap */
    pub heap_max: c_int,                /* element of largest frequency */
    /* The sons of heap[n] are heap[2*n] and heap[2*n+1]. heap[0] is not used.
     * The same heap array is used to build all trees.
     */

    pub depth: [uch; 2 * L_CODES + 1],
    /* Depth of each subtree used as tie breaker for trees of equal frequency
     */

    pub l_buf: *mut uchf, /* buffer for literals or lengths */

    pub lit_bufsize: uInt,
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

    pub last_lit: uInt, /* running index in l_buf */

    pub d_buf: *mut ushf,
    /* Buffer for distances. To simplify the code, d_buf and l_buf have
     * the same number of elements. To use different lengths, an extra flag
     * array would be necessary.
     */

    pub opt_len: ulg,        /* bit length of current block with optimal trees */
    pub static_len: ulg,     /* bit length of current block with static trees */
    pub matches: uInt,       /* number of string matches in current block */
    pub insert: uInt,        /* bytes at end of window left to insert */

    #[cfg(feature = "debug")]
    pub compressed_len: ulg, /* total bit length of compressed file mod 2^32 */
    #[cfg(feature = "debug")]
    pub bits_sent: ulg, /* bit length of compressed data sent mod 2^32 */

    pub bi_buf: ush,
    /* Output buffer. bits are inserted starting at the bottom (least
     * significant bits).
     */
    pub bi_valid: c_int,
    /* Number of valid bits in bi_buf.  All bits above the last valid bit
     * are always zero.
     */

    pub high_water: ulg,
    /* High water mark offset in window for initialized bytes -- bytes above
     * this are set to zero in order to avoid memory check warnings when
     * longest match routines access bytes past the input.  This is then
     * updated to the new high water mark.
     */
}

impl deflate_state {
    pub fn max_insert_length(&self) -> uInt {
        self.max_lazy_match
    }
    /* Insert new strings in the hash table only if the match length is not
     * greater than this length. This saves time but degrades compression.
     * max_insert_length is used only for compression levels <= 3.
     */
}


/* Output a byte on the stream.
 * IN assertion: there is enough room in pending_buf.
 */
macro_rules! put_byte {
    ($s:expr, $c:expr) => {
        let c = $c as $crate::zconf::Byte;
        let pending = (*$s).pending;
        (*$s).pending += 1;
        *(*$s).pending_buf.add(pending as usize) = c;
    };
}
pub(crate) use put_byte;


pub const MIN_LOOKAHEAD: uInt = MAX_MATCH + MIN_MATCH + 1;
/* Minimum amount of lookahead, except at the end of the input file.
 * See deflate.rs for comments about the MIN_MATCH+1.
 */

macro_rules! MAX_DIST {
    ($s:expr) => {
        ((*$s).w_size - $crate::deflate::MIN_LOOKAHEAD)
    };
}
#[cfg(feature = "debug")]
pub(crate) use MAX_DIST;
/* In order to simplify the code, particularly on 16 bit machines, match
 * distances are limited to MAX_DIST instead of WSIZE.
 */

pub const WIN_INIT: uInt = MAX_MATCH;
/* Number of bytes after end of data in window to initialize in order to avoid
   memory checker errors from longest match routines */

macro_rules! d_code {
    ($dist:expr) => {
        if $dist < 256 { _dist_code[$dist as usize] } else { _dist_code[256 + ($dist >> 7) as usize] }
    };
}
pub(crate) use d_code;
/* Mapping from a distance to a distance code. dist is the distance - 1 and
 * must not have side effects. _dist_code[256] and _dist_code[257] are never
 * used.
 */

/* Inline versions of _tr_tally for speed: */

#[cfg(not(feature = "debug"))]
macro_rules! _tr_tally_lit {
    ($s:expr, $c:expr, $flush:ident) => {{
        let cc: uch = $c;
        *(*$s).d_buf.add((*$s).last_lit as usize) = 0;
        let last_lit = (*$s).last_lit;
        (*$s).last_lit += 1;
        *(*$s).l_buf.add(last_lit as usize) = cc;
        (*$s).dyn_ltree[cc as usize].fc.freq += 1;
        $flush = ((*$s).last_lit == (*$s).lit_bufsize - 1) as c_int;
    }};
}
#[cfg(not(feature = "debug"))]
macro_rules! _tr_tally_dist {
    ($s:expr, $distance:expr, $length:expr, $flush:ident) => {{
        let len: uch = $length as uch;
        let mut dist: ush = $distance as ush;
        *(*$s).d_buf.add((*$s).last_lit as usize) = dist;
        let last_lit = (*$s).last_lit;
        (*$s).last_lit += 1;
        *(*$s).l_buf.add(last_lit as usize) = len;
        dist = dist.wrapping_sub(1);
        (*$s).dyn_ltree[_length_code[len as usize] as usize + LITERALS + 1].fc.freq += 1;
        (*$s).dyn_dtree[d_code!(dist) as usize].fc.freq += 1;
        $flush = ((*$s).last_lit == (*$s).lit_bufsize - 1) as c_int;
    }};
}
#[cfg(feature = "debug")]
macro_rules! _tr_tally_lit {
    ($s:expr, $c:expr, $flush:ident) => { $flush = _tr_tally($s, 0, $c as c_uint) };
}
#[cfg(feature = "debug")]
macro_rules! _tr_tally_dist {
    ($s:expr, $distance:expr, $length:expr, $flush:ident) => { $flush = _tr_tally($s, $distance, $length) };
}

/* deflate.rs -- compress data using the deflation algorithm
 * Copyright (C) 1995-2013 Jean-loup Gailly and Mark Adler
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
pub static deflate_copyright: [u8; 68] = *b" deflate 1.2.8 Copyright 1995-2013 Jean-loup Gailly and Mark Adler \0";
/*
  If you use the zlib library in a product, an acknowledgment is welcome
  in the documentation of your product. If for some reason you cannot
  include such an acknowledgment, I would appreciate that you keep this
  copyright string in the executable of your product.
 */

#[derive(Clone, Copy, PartialEq)]
enum block_state {
    need_more,      /* block not completed, need more input or more output */
    block_done,     /* block flush performed */
    finish_started, /* finish started, need only more output at next deflate */
    finish_done,    /* finish done, accept no more input or output */
}
use block_state::*;

type compress_func = unsafe fn(s: *mut deflate_state, flush: c_int) -> block_state;
/* Compression function. Returns the block state after the call. */

const NIL: IPos = 0;
/* Tail of hash chains */

const TOO_FAR: uInt = 4096;
/* Matches of length 3 are discarded if their distance exceeds TOO_FAR */

/* Values for max_lazy_match, good_match and max_chain_length, depending on
 * the desired pack level (0..9). The values given below have been tuned to
 * exclude worst case performance for pathological files. Better values may be
 * found for specific files.
 */
struct config {
    good_length: ush, /* reduce lazy search above this match length */
    max_lazy: ush,    /* do not perform lazy search above this match length */
    nice_length: ush, /* quit search above this match length */
    max_chain: ush,
    func: compress_func,
}

const fn config(good_length: ush, max_lazy: ush, nice_length: ush, max_chain: ush, func: compress_func) -> config {
    config { good_length, max_lazy, nice_length, max_chain, func }
}

#[cfg(feature = "fastest")]
static configuration_table: [config; 2] = [
/*             good lazy nice chain */
/* 0 */ config(0,    0,  0,    0, deflate_stored),  /* store only */
/* 1 */ config(4,    4,  8,    4, deflate_fast)]; /* max speed, no lazy matches */
#[cfg(not(feature = "fastest"))]
static configuration_table: [config; 10] = [
/*             good lazy nice chain */
/* 0 */ config(0,    0,  0,    0, deflate_stored),  /* store only */
/* 1 */ config(4,    4,  8,    4, deflate_fast), /* max speed, no lazy matches */
/* 2 */ config(4,    5, 16,    8, deflate_fast),
/* 3 */ config(4,    6, 32,   32, deflate_fast),

/* 4 */ config(4,    4, 16,   16, deflate_slow),  /* lazy matches */
/* 5 */ config(8,   16, 32,   32, deflate_slow),
/* 6 */ config(8,   16, 128, 128, deflate_slow),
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
        ($f << 1) - if $f > 4 { 9 } else { 0 }
    };
}

/* ===========================================================================
 * Update a hash value with the given input byte
 * IN  assertion: all calls to to UPDATE_HASH are made with consecutive
 *    input characters, so that a running hash key can be computed from the
 *    previous key instead of complete recalculation each time.
 */
macro_rules! UPDATE_HASH {
    ($s:expr, $h:expr, $c:expr) => {
        $h = (($h << (*$s).hash_shift) ^ $c as uInt) & (*$s).hash_mask
    };
}

/* ===========================================================================
 * Insert string str in the dictionary and set match_head to the previous head
 * of the hash chain (the most recent string with same hash key). Return
 * the previous length of the hash chain.
 * If this file is compiled with -DFASTEST, the compression level is forced
 * to 1, and no hash chains are maintained.
 * IN  assertion: all calls to to INSERT_STRING are made with consecutive
 *    input characters and the first MIN_MATCH bytes of str are valid
 *    (except for the last MIN_MATCH-1 bytes of the input file).
 */
#[cfg(feature = "fastest")]
macro_rules! INSERT_STRING {
    ($s:expr, $str:expr, $match_head:expr) => {
        UPDATE_HASH!($s, (*$s).ins_h, *(*$s).window.add(($str + (MIN_MATCH - 1)) as usize));
        $match_head = *(*$s).head.add((*$s).ins_h as usize) as IPos;
        *(*$s).head.add((*$s).ins_h as usize) = $str as Pos;
    };
}
#[cfg(not(feature = "fastest"))]
macro_rules! INSERT_STRING {
    ($s:expr, $str:expr, $match_head:expr) => {
        UPDATE_HASH!($s, (*$s).ins_h, *(*$s).window.add(($str + (MIN_MATCH - 1)) as usize));
        $match_head = *(*$s).head.add((*$s).ins_h as usize) as IPos;
        *(*$s).prev.add(($str & (*$s).w_mask) as usize) = $match_head as Pos;
        *(*$s).head.add((*$s).ins_h as usize) = $str as Pos;
    };
}

/* ===========================================================================
 * Initialize the hash table (avoiding 64K overflow for 16 bit systems).
 * prev[] will be initialized on the fly.
 */
macro_rules! CLEAR_HASH {
    ($s:expr) => {
        *(*$s).head.add(((*$s).hash_size - 1) as usize) = NIL as Pos;
        zmemzero((*$s).head as *mut Bytef, ((*$s).hash_size - 1) * size_of::<Pos>() as uInt);
    };
}

/* ========================================================================= */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn deflateInit_(
    strm: z_streamp,
    level: c_int,
    version: *const c_char,
    stream_size: c_int,
) -> c_int {
    deflateInit2_(strm, level, Z_DEFLATED, MAX_WBITS, DEF_MEM_LEVEL, Z_DEFAULT_STRATEGY, version, stream_size)
    /* To do: ignore strm->next_in if we use it as window */
}

/* ========================================================================= */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn deflateInit2_(
    strm: z_streamp,
    mut level: c_int,
    method: c_int,
    mut windowBits: c_int,
    memLevel: c_int,
    strategy: c_int,
    version: *const c_char,
    stream_size: c_int,
) -> c_int {
    let s: *mut deflate_state;
    let mut wrap: c_int = 1;
    static my_version: &CStr = ZLIB_VERSION;

    let overlay: *mut ushf;
    /* We overlay pending_buf and d_buf+l_buf. This works since the average
     * output size for (length,distance) codes is <= 24 bits.
     */

    if version.is_null() || *version != *my_version.as_ptr() ||
        stream_size != size_of::<z_stream>() as c_int {
        return Z_VERSION_ERROR;
    }
    if strm.is_null() {
        return Z_STREAM_ERROR;
    }

    (*strm).msg = core::ptr::null_mut();
    if (*strm).zalloc.is_none() {
        #[cfg(feature = "z_solo")]
        return Z_STREAM_ERROR;
        #[cfg(not(feature = "z_solo"))]
        {
            (*strm).zalloc = Some(zcalloc);
            (*strm).opaque = core::ptr::null_mut();
        }
    }
    if (*strm).zfree.is_none() {
        #[cfg(feature = "z_solo")]
        return Z_STREAM_ERROR;
        #[cfg(not(feature = "z_solo"))]
        {
            (*strm).zfree = Some(zcfree);
        }
    }

    #[cfg(feature = "fastest")]
    if level != 0 {
        level = 1;
    }
    #[cfg(not(feature = "fastest"))]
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
        strategy < 0 || strategy > Z_FIXED {
        return Z_STREAM_ERROR;
    }
    if windowBits == 8 {
        windowBits = 9; /* until 256-byte window bug fixed */
    }
    s = ZALLOC!(strm, 1, size_of::<deflate_state>()) as *mut deflate_state;
    if s.is_null() {
        return Z_MEM_ERROR;
    }
    (*strm).state = s as *mut internal_state;
    (*s).strm = strm;

    (*s).wrap = wrap;
    (*s).gzhead = core::ptr::null_mut();
    (*s).w_bits = windowBits as uInt;
    (*s).w_size = 1 << (*s).w_bits;
    (*s).w_mask = (*s).w_size - 1;

    (*s).hash_bits = (memLevel + 7) as uInt;
    (*s).hash_size = 1 << (*s).hash_bits;
    (*s).hash_mask = (*s).hash_size - 1;
    (*s).hash_shift = ((*s).hash_bits + MIN_MATCH - 1) / MIN_MATCH;

    (*s).window = ZALLOC!(strm, (*s).w_size, 2 * size_of::<Byte>()) as *mut Bytef;
    (*s).prev = ZALLOC!(strm, (*s).w_size, size_of::<Pos>()) as *mut Posf;
    (*s).head = ZALLOC!(strm, (*s).hash_size, size_of::<Pos>()) as *mut Posf;

    (*s).high_water = 0; /* nothing written to s->window yet */

    (*s).lit_bufsize = 1 << (memLevel + 6); /* 16K elements by default */

    overlay = ZALLOC!(strm, (*s).lit_bufsize, size_of::<ush>() + 2) as *mut ushf;
    (*s).pending_buf = overlay as *mut uchf;
    (*s).pending_buf_size = (*s).lit_bufsize as ulg * (size_of::<ush>() as ulg + 2);

    if (*s).window.is_null() || (*s).prev.is_null() || (*s).head.is_null() ||
        (*s).pending_buf.is_null() {
        (*s).status = FINISH_STATE;
        (*strm).msg = ERR_MSG!(Z_MEM_ERROR).cast_mut();
        deflateEnd(strm);
        return Z_MEM_ERROR;
    }
    (*s).d_buf = overlay.add((*s).lit_bufsize as usize / size_of::<ush>());
    (*s).l_buf = (*s).pending_buf.add((1 + size_of::<ush>()) * (*s).lit_bufsize as usize);

    (*s).level = level;
    (*s).strategy = strategy;
    (*s).method = method as Byte;

    deflateReset(strm)
}

/* ========================================================================= */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn deflateSetDictionary(
    strm: z_streamp,
    mut dictionary: *const Bytef,
    mut dictLength: uInt,
) -> c_int {
    let s: *mut deflate_state;
    let mut str: uInt;
    let mut n: uInt;
    let wrap: c_int;
    let avail: c_uint;
    let next: *mut c_uchar;

    if strm.is_null() || (*strm).state.is_null() || dictionary.is_null() {
        return Z_STREAM_ERROR;
    }
    s = (*strm).state as *mut deflate_state;
    wrap = (*s).wrap;
    if wrap == 2 || (wrap == 1 && (*s).status != INIT_STATE) || (*s).lookahead != 0 {
        return Z_STREAM_ERROR;
    }

    /* when using zlib wrappers, compute Adler-32 for provided dictionary */
    if wrap == 1 {
        (*strm).adler = adler32((*strm).adler, dictionary, dictLength);
    }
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
    (*strm).next_in = dictionary as *mut Bytef;
    fill_window(s);
    while (*s).lookahead >= MIN_MATCH {
        str = (*s).strstart;
        n = (*s).lookahead - (MIN_MATCH - 1);
        loop {
            UPDATE_HASH!(s, (*s).ins_h, *(*s).window.add((str + MIN_MATCH - 1) as usize));
            #[cfg(not(feature = "fastest"))]
            {
                *(*s).prev.add((str & (*s).w_mask) as usize) = *(*s).head.add((*s).ins_h as usize);
            }
            *(*s).head.add((*s).ins_h as usize) = str as Pos;
            str += 1;
            n -= 1;
            if n == 0 {
                break;
            }
        }
        (*s).strstart = str;
        (*s).lookahead = MIN_MATCH - 1;
        fill_window(s);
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
#[unsafe(no_mangle)]
pub unsafe extern "C" fn deflateResetKeep(strm: z_streamp) -> c_int {
    let s: *mut deflate_state;

    if strm.is_null() || (*strm).state.is_null() ||
        (*strm).zalloc.is_none() || (*strm).zfree.is_none() {
        return Z_STREAM_ERROR;
    }

    (*strm).total_out = 0;
    (*strm).total_in = 0;
    (*strm).msg = core::ptr::null_mut(); /* use zfree if we ever allocate msg dynamically */
    (*strm).data_type = Z_UNKNOWN;

    s = (*strm).state as *mut deflate_state;
    (*s).pending = 0;
    (*s).pending_out = (*s).pending_buf;

    if (*s).wrap < 0 {
        (*s).wrap = -(*s).wrap; /* was made negative by deflate(..., Z_FINISH); */
    }
    (*s).status = if (*s).wrap != 0 { INIT_STATE } else { BUSY_STATE };
    (*strm).adler = if cfg!(not(feature = "no_gzip")) && (*s).wrap == 2 {
        crc32(0, core::ptr::null_mut(), 0)
    } else {
        adler32(0, core::ptr::null_mut(), 0)
    };
    (*s).last_flush = Z_NO_FLUSH;

    _tr_init(s);

    Z_OK
}

/* ========================================================================= */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn deflateReset(strm: z_streamp) -> c_int {
    let ret: c_int;

    ret = deflateResetKeep(strm);
    if ret == Z_OK {
        lm_init((*strm).state as *mut deflate_state);
    }
    ret
}

/* ========================================================================= */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn deflateSetHeader(strm: z_streamp, head: gz_headerp) -> c_int {
    if strm.is_null() || (*strm).state.is_null() {
        return Z_STREAM_ERROR;
    }
    let s = (*strm).state as *mut deflate_state;
    if (*s).wrap != 2 {
        return Z_STREAM_ERROR;
    }
    (*s).gzhead = head;
    Z_OK
}

/* ========================================================================= */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn deflatePending(strm: z_streamp, pending: *mut c_uint, bits: *mut c_int) -> c_int {
    if strm.is_null() || (*strm).state.is_null() {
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
#[unsafe(no_mangle)]
pub unsafe extern "C" fn deflatePrime(strm: z_streamp, mut bits: c_int, mut value: c_int) -> c_int {
    let s: *mut deflate_state;
    let mut put: c_int;

    if strm.is_null() || (*strm).state.is_null() {
        return Z_STREAM_ERROR;
    }
    s = (*strm).state as *mut deflate_state;
    if ((*s).d_buf as *mut Bytef) < (*s).pending_out.wrapping_add((Buf_size as usize + 7) >> 3) {
        return Z_BUF_ERROR;
    }
    loop {
        put = Buf_size - (*s).bi_valid;
        if put > bits {
            put = bits;
        }
        (*s).bi_buf |= (value & 1i32.wrapping_shl(put as u32).wrapping_sub(1)).wrapping_shl((*s).bi_valid as u32) as ush;
        (*s).bi_valid += put;
        _tr_flush_bits(s);
        value = value.wrapping_shr(put as u32);
        bits -= put;
        if bits == 0 {
            break;
        }
    }
    Z_OK
}

/* ========================================================================= */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn deflateParams(strm: z_streamp, mut level: c_int, strategy: c_int) -> c_int {
    let s: *mut deflate_state;
    let func: compress_func;
    let mut err: c_int = Z_OK;

    if strm.is_null() || (*strm).state.is_null() {
        return Z_STREAM_ERROR;
    }
    s = (*strm).state as *mut deflate_state;

    #[cfg(feature = "fastest")]
    if level != 0 {
        level = 1;
    }
    #[cfg(not(feature = "fastest"))]
    if level == Z_DEFAULT_COMPRESSION {
        level = 6;
    }
    if level < 0 || level > 9 || strategy < 0 || strategy > Z_FIXED {
        return Z_STREAM_ERROR;
    }
    func = configuration_table[(*s).level as usize].func;

    if (strategy != (*s).strategy || func as usize != configuration_table[level as usize].func as usize) &&
        (*strm).total_in != 0 {
        /* Flush the last buffer: */
        err = deflate(strm, Z_BLOCK);
        if err == Z_BUF_ERROR && (*s).pending == 0 {
            err = Z_OK;
        }
    }
    if (*s).level != level {
        (*s).level = level;
        (*s).max_lazy_match = configuration_table[level as usize].max_lazy as uInt;
        (*s).good_match = configuration_table[level as usize].good_length as uInt;
        (*s).nice_match = configuration_table[level as usize].nice_length as c_int;
        (*s).max_chain_length = configuration_table[level as usize].max_chain as uInt;
    }
    (*s).strategy = strategy;
    err
}

/* ========================================================================= */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn deflateTune(
    strm: z_streamp,
    good_length: c_int,
    max_lazy: c_int,
    nice_length: c_int,
    max_chain: c_int,
) -> c_int {
    let s: *mut deflate_state;

    if strm.is_null() || (*strm).state.is_null() {
        return Z_STREAM_ERROR;
    }
    s = (*strm).state as *mut deflate_state;
    (*s).good_match = good_length as uInt;
    (*s).max_lazy_match = max_lazy as uInt;
    (*s).nice_match = nice_length;
    (*s).max_chain_length = max_chain as uInt;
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
#[unsafe(no_mangle)]
pub unsafe extern "C" fn deflateBound(strm: z_streamp, sourceLen: uLong) -> uLong {
    let s: *mut deflate_state;
    let complen: uLong;
    let mut wraplen: uLong;
    let mut str: *mut Bytef;

    /* conservative upper bound for compressed data */
    complen = sourceLen.wrapping_add(sourceLen.wrapping_add(7) >> 3)
        .wrapping_add(sourceLen.wrapping_add(63) >> 6).wrapping_add(5);

    /* if can't get parameters, return conservative bound plus zlib wrapper */
    if strm.is_null() || (*strm).state.is_null() {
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
        2 => {                              /* gzip wrapper */
            wraplen = 18;
            if !(*s).gzhead.is_null() {     /* user-supplied gzip header */
                if !(*(*s).gzhead).extra.is_null() {
                    wraplen += (2 as uInt).wrapping_add((*(*s).gzhead).extra_len) as uLong;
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
    if (*s).w_bits != 15 || (*s).hash_bits != 8 + 7 {
        return complen.wrapping_add(wraplen);
    }

    /* default settings: return tight bound for that case */
    sourceLen.wrapping_add(sourceLen >> 12).wrapping_add(sourceLen >> 14)
        .wrapping_add(sourceLen >> 25).wrapping_add(13 - 6).wrapping_add(wraplen)
}

/* =========================================================================
 * Put a short in the pending buffer. The 16-bit value is put in MSB order.
 * IN assertion: the stream state is correct and there is enough room in
 * pending_buf.
 */
unsafe fn putShortMSB(s: *mut deflate_state, b: uInt) {
    put_byte!(s, b >> 8);
    put_byte!(s, b & 0xff);
}

/* =========================================================================
 * Flush as much pending output as possible. All deflate() output goes
 * through this function so some applications may wish to modify it
 * to avoid allocating a large strm->next_out buffer and copying into it.
 * (See also read_buf()).
 */
unsafe fn flush_pending(strm: z_streamp) {
    let mut len: c_uint;
    let s = (*strm).state as *mut deflate_state;

    _tr_flush_bits(s);
    len = (*s).pending;
    if len > (*strm).avail_out {
        len = (*strm).avail_out;
    }
    if len == 0 {
        return;
    }

    zmemcpy((*strm).next_out, (*s).pending_out, len);
    (*strm).next_out = (*strm).next_out.add(len as usize);
    (*s).pending_out = (*s).pending_out.add(len as usize);
    (*strm).total_out += len as uLong;
    (*strm).avail_out -= len;
    (*s).pending -= len;
    if (*s).pending == 0 {
        (*s).pending_out = (*s).pending_buf;
    }
}

/* ========================================================================= */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn deflate(strm: z_streamp, flush: c_int) -> c_int {
    let old_flush: c_int; /* value of flush param for previous deflate call */
    let s: *mut deflate_state;

    if strm.is_null() || (*strm).state.is_null() ||
        flush > Z_BLOCK || flush < 0 {
        return Z_STREAM_ERROR;
    }
    s = (*strm).state as *mut deflate_state;

    if (*strm).next_out.is_null() ||
        ((*strm).next_in.is_null() && (*strm).avail_in != 0) ||
        ((*s).status == FINISH_STATE && flush != Z_FINISH) {
        ERR_RETURN!(strm, Z_STREAM_ERROR);
    }
    if (*strm).avail_out == 0 {
        ERR_RETURN!(strm, Z_BUF_ERROR);
    }

    (*s).strm = strm; /* just in case */
    old_flush = (*s).last_flush;
    (*s).last_flush = flush;

    /* Write the header */
    if (*s).status == INIT_STATE {
        if cfg!(not(feature = "no_gzip")) && (*s).wrap == 2 {
            (*strm).adler = crc32(0, core::ptr::null_mut(), 0);
            put_byte!(s, 31);
            put_byte!(s, 139);
            put_byte!(s, 8);
            if (*s).gzhead.is_null() {
                put_byte!(s, 0);
                put_byte!(s, 0);
                put_byte!(s, 0);
                put_byte!(s, 0);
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
            } else {
                put_byte!(s, ((*(*s).gzhead).text != 0) as c_int +
                             if (*(*s).gzhead).hcrc != 0 { 2 } else { 0 } +
                             if (*(*s).gzhead).extra.is_null() { 0 } else { 4 } +
                             if (*(*s).gzhead).name.is_null() { 0 } else { 8 } +
                             if (*(*s).gzhead).comment.is_null() { 0 } else { 16 });
                put_byte!(s, (*(*s).gzhead).time & 0xff);
                put_byte!(s, ((*(*s).gzhead).time >> 8) & 0xff);
                put_byte!(s, ((*(*s).gzhead).time >> 16) & 0xff);
                put_byte!(s, ((*(*s).gzhead).time >> 24) & 0xff);
                put_byte!(s, if (*s).level == 9 {
                    2
                } else if (*s).strategy >= Z_HUFFMAN_ONLY || (*s).level < 2 {
                    4
                } else {
                    0
                });
                put_byte!(s, (*(*s).gzhead).os & 0xff);
                if !(*(*s).gzhead).extra.is_null() {
                    put_byte!(s, (*(*s).gzhead).extra_len & 0xff);
                    put_byte!(s, ((*(*s).gzhead).extra_len >> 8) & 0xff);
                }
                if (*(*s).gzhead).hcrc != 0 {
                    (*strm).adler = crc32((*strm).adler, (*s).pending_buf, (*s).pending);
                }
                (*s).gzindex = 0;
                (*s).status = EXTRA_STATE;
            }
        } else {
            let mut header: uInt = (Z_DEFLATED as uInt + (((*s).w_bits - 8) << 4)) << 8;
            let level_flags: uInt;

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

            (*s).status = BUSY_STATE;
            putShortMSB(s, header);

            /* Save the adler32 of the preset dictionary: */
            if (*s).strstart != 0 {
                putShortMSB(s, ((*strm).adler >> 16) as uInt);
                putShortMSB(s, ((*strm).adler & 0xffff) as uInt);
            }
            (*strm).adler = adler32(0, core::ptr::null_mut(), 0);
        }
    }
    #[cfg(not(feature = "no_gzip"))]
    {
        if (*s).status == EXTRA_STATE {
            if !(*(*s).gzhead).extra.is_null() {
                let mut beg: uInt = (*s).pending; /* start of bytes to update crc */

                while (*s).gzindex < ((*(*s).gzhead).extra_len & 0xffff) {
                    if (*s).pending as ulg == (*s).pending_buf_size {
                        if (*(*s).gzhead).hcrc != 0 && (*s).pending > beg {
                            (*strm).adler = crc32((*strm).adler, (*s).pending_buf.add(beg as usize),
                                                  (*s).pending - beg);
                        }
                        flush_pending(strm);
                        beg = (*s).pending;
                        if (*s).pending as ulg == (*s).pending_buf_size {
                            break;
                        }
                    }
                    put_byte!(s, *(*(*s).gzhead).extra.add((*s).gzindex as usize));
                    (*s).gzindex += 1;
                }
                if (*(*s).gzhead).hcrc != 0 && (*s).pending > beg {
                    (*strm).adler = crc32((*strm).adler, (*s).pending_buf.add(beg as usize),
                                          (*s).pending - beg);
                }
                if (*s).gzindex == (*(*s).gzhead).extra_len {
                    (*s).gzindex = 0;
                    (*s).status = NAME_STATE;
                }
            } else {
                (*s).status = NAME_STATE;
            }
        }
        if (*s).status == NAME_STATE {
            if !(*(*s).gzhead).name.is_null() {
                let mut beg: uInt = (*s).pending; /* start of bytes to update crc */
                let mut val: c_int;

                loop {
                    if (*s).pending as ulg == (*s).pending_buf_size {
                        if (*(*s).gzhead).hcrc != 0 && (*s).pending > beg {
                            (*strm).adler = crc32((*strm).adler, (*s).pending_buf.add(beg as usize),
                                                  (*s).pending - beg);
                        }
                        flush_pending(strm);
                        beg = (*s).pending;
                        if (*s).pending as ulg == (*s).pending_buf_size {
                            val = 1;
                            break;
                        }
                    }
                    val = *(*(*s).gzhead).name.add((*s).gzindex as usize) as c_int;
                    (*s).gzindex += 1;
                    put_byte!(s, val);
                    if val == 0 {
                        break;
                    }
                }
                if (*(*s).gzhead).hcrc != 0 && (*s).pending > beg {
                    (*strm).adler = crc32((*strm).adler, (*s).pending_buf.add(beg as usize),
                                          (*s).pending - beg);
                }
                if val == 0 {
                    (*s).gzindex = 0;
                    (*s).status = COMMENT_STATE;
                }
            } else {
                (*s).status = COMMENT_STATE;
            }
        }
        if (*s).status == COMMENT_STATE {
            if !(*(*s).gzhead).comment.is_null() {
                let mut beg: uInt = (*s).pending; /* start of bytes to update crc */
                let mut val: c_int;

                loop {
                    if (*s).pending as ulg == (*s).pending_buf_size {
                        if (*(*s).gzhead).hcrc != 0 && (*s).pending > beg {
                            (*strm).adler = crc32((*strm).adler, (*s).pending_buf.add(beg as usize),
                                                  (*s).pending - beg);
                        }
                        flush_pending(strm);
                        beg = (*s).pending;
                        if (*s).pending as ulg == (*s).pending_buf_size {
                            val = 1;
                            break;
                        }
                    }
                    val = *(*(*s).gzhead).comment.add((*s).gzindex as usize) as c_int;
                    (*s).gzindex += 1;
                    put_byte!(s, val);
                    if val == 0 {
                        break;
                    }
                }
                if (*(*s).gzhead).hcrc != 0 && (*s).pending > beg {
                    (*strm).adler = crc32((*strm).adler, (*s).pending_buf.add(beg as usize),
                                          (*s).pending - beg);
                }
                if val == 0 {
                    (*s).status = HCRC_STATE;
                }
            } else {
                (*s).status = HCRC_STATE;
            }
        }
        if (*s).status == HCRC_STATE {
            if (*(*s).gzhead).hcrc != 0 {
                if (*s).pending as ulg + 2 > (*s).pending_buf_size {
                    flush_pending(strm);
                }
                if (*s).pending as ulg + 2 <= (*s).pending_buf_size {
                    put_byte!(s, (*strm).adler & 0xff);
                    put_byte!(s, ((*strm).adler >> 8) & 0xff);
                    (*strm).adler = crc32(0, core::ptr::null(), 0);
                    (*s).status = BUSY_STATE;
                }
            } else {
                (*s).status = BUSY_STATE;
            }
        }
    }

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

    /* Start a new block or continue the current one.
     */
    if (*strm).avail_in != 0 || (*s).lookahead != 0 ||
        (flush != Z_NO_FLUSH && (*s).status != FINISH_STATE) {
        let bstate: block_state;

        bstate = if (*s).strategy == Z_HUFFMAN_ONLY {
            deflate_huff(s, flush)
        } else if (*s).strategy == Z_RLE {
            deflate_rle(s, flush)
        } else {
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
                _tr_align(s);
            } else if flush != Z_BLOCK { /* FULL_FLUSH or SYNC_FLUSH */
                _tr_stored_block(s, core::ptr::null_mut(), 0, 0);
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
    Assert!((*strm).avail_out > 0, c"bug2");

    if flush != Z_FINISH {
        return Z_OK;
    }
    if (*s).wrap <= 0 {
        return Z_STREAM_END;
    }

    /* Write the trailer */
    if cfg!(not(feature = "no_gzip")) && (*s).wrap == 2 {
        put_byte!(s, (*strm).adler & 0xff);
        put_byte!(s, ((*strm).adler >> 8) & 0xff);
        put_byte!(s, ((*strm).adler >> 16) & 0xff);
        put_byte!(s, ((*strm).adler >> 24) & 0xff);
        put_byte!(s, (*strm).total_in & 0xff);
        put_byte!(s, ((*strm).total_in >> 8) & 0xff);
        put_byte!(s, ((*strm).total_in >> 16) & 0xff);
        put_byte!(s, ((*strm).total_in >> 24) & 0xff);
    } else {
        putShortMSB(s, ((*strm).adler >> 16) as uInt);
        putShortMSB(s, ((*strm).adler & 0xffff) as uInt);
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
#[unsafe(no_mangle)]
pub unsafe extern "C" fn deflateEnd(strm: z_streamp) -> c_int {
    let status: c_int;

    if strm.is_null() || (*strm).state.is_null() {
        return Z_STREAM_ERROR;
    }
    let state = (*strm).state as *mut deflate_state;

    status = (*state).status;
    if status != INIT_STATE &&
        status != EXTRA_STATE &&
        status != NAME_STATE &&
        status != COMMENT_STATE &&
        status != HCRC_STATE &&
        status != BUSY_STATE &&
        status != FINISH_STATE {
        return Z_STREAM_ERROR;
    }

    /* Deallocate in reverse order of allocations: */
    TRY_FREE!(strm, (*state).pending_buf);
    TRY_FREE!(strm, (*state).head);
    TRY_FREE!(strm, (*state).prev);
    TRY_FREE!(strm, (*state).window);

    ZFREE!(strm, state);
    (*strm).state = core::ptr::null_mut();

    if status == BUSY_STATE { Z_DATA_ERROR } else { Z_OK }
}

/* =========================================================================
 * Copy the source state to the destination state.
 * To simplify the source, this is not supported for 16-bit MSDOS (which
 * doesn't have enough memory anyway to duplicate compression states).
 */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn deflateCopy(dest: z_streamp, source: z_streamp) -> c_int {
    #[cfg(feature = "maxseg_64k")]
    {
        Z_STREAM_ERROR
    }
    #[cfg(not(feature = "maxseg_64k"))]
    {
        let ds: *mut deflate_state;
        let ss: *mut deflate_state;
        let overlay: *mut ushf;

        if source.is_null() || dest.is_null() || (*source).state.is_null() {
            return Z_STREAM_ERROR;
        }

        ss = (*source).state as *mut deflate_state;

        zmemcpy(dest as *mut Bytef, source as *const Bytef, size_of::<z_stream>() as uInt);

        ds = ZALLOC!(dest, 1, size_of::<deflate_state>()) as *mut deflate_state;
        if ds.is_null() {
            return Z_MEM_ERROR;
        }
        (*dest).state = ds as *mut internal_state;
        zmemcpy(ds as *mut Bytef, ss as *const Bytef, size_of::<deflate_state>() as uInt);
        (*ds).strm = dest;

        (*ds).window = ZALLOC!(dest, (*ds).w_size, 2 * size_of::<Byte>()) as *mut Bytef;
        (*ds).prev = ZALLOC!(dest, (*ds).w_size, size_of::<Pos>()) as *mut Posf;
        (*ds).head = ZALLOC!(dest, (*ds).hash_size, size_of::<Pos>()) as *mut Posf;
        overlay = ZALLOC!(dest, (*ds).lit_bufsize, size_of::<ush>() + 2) as *mut ushf;
        (*ds).pending_buf = overlay as *mut uchf;

        if (*ds).window.is_null() || (*ds).prev.is_null() || (*ds).head.is_null() ||
            (*ds).pending_buf.is_null() {
            deflateEnd(dest);
            return Z_MEM_ERROR;
        }
        /* following zmemcpy do not work for 16-bit MSDOS */
        zmemcpy((*ds).window, (*ss).window, (*ds).w_size * 2 * size_of::<Byte>() as uInt);
        zmemcpy((*ds).prev as *mut Bytef, (*ss).prev as *mut Bytef, (*ds).w_size * size_of::<Pos>() as uInt);
        zmemcpy((*ds).head as *mut Bytef, (*ss).head as *mut Bytef, (*ds).hash_size * size_of::<Pos>() as uInt);
        zmemcpy((*ds).pending_buf, (*ss).pending_buf, (*ds).pending_buf_size as uInt);

        (*ds).pending_out = (*ds).pending_buf.offset((*ss).pending_out.offset_from((*ss).pending_buf));
        (*ds).d_buf = overlay.add((*ds).lit_bufsize as usize / size_of::<ush>());
        (*ds).l_buf = (*ds).pending_buf.add((1 + size_of::<ush>()) * (*ds).lit_bufsize as usize);

        (*ds).l_desc.dyn_tree = &raw mut (*ds).dyn_ltree as *mut ct_data;
        (*ds).d_desc.dyn_tree = &raw mut (*ds).dyn_dtree as *mut ct_data;
        (*ds).bl_desc.dyn_tree = &raw mut (*ds).bl_tree as *mut ct_data;

        Z_OK
    }
}

/* ===========================================================================
 * Read a new buffer from the current input stream, update the adler32
 * and total number of bytes read.  All deflate() input goes through
 * this function so some applications may wish to modify it to avoid
 * allocating a large strm->next_in buffer and copying from it.
 * (See also flush_pending()).
 */
unsafe fn read_buf(strm: z_streamp, buf: *mut Bytef, size: c_uint) -> c_int {
    let state = (*strm).state as *mut deflate_state;
    let mut len: c_uint = (*strm).avail_in;

    if len > size {
        len = size;
    }
    if len == 0 {
        return 0;
    }

    (*strm).avail_in -= len;

    zmemcpy(buf, (*strm).next_in, len);
    if (*state).wrap == 1 {
        (*strm).adler = adler32((*strm).adler, buf, len);
    } else if cfg!(not(feature = "no_gzip")) && (*state).wrap == 2 {
        (*strm).adler = crc32((*strm).adler, buf, len);
    }
    (*strm).next_in = (*strm).next_in.add(len as usize);
    (*strm).total_in += len as uLong;

    len as c_int
}

/* ===========================================================================
 * Initialize the "longest match" routines for a new zlib stream
 */
unsafe fn lm_init(s: *mut deflate_state) {
    (*s).window_size = 2 * (*s).w_size as ulg;

    CLEAR_HASH!(s);

    /* Set the default configuration parameters:
     */
    (*s).max_lazy_match = configuration_table[(*s).level as usize].max_lazy as uInt;
    (*s).good_match = configuration_table[(*s).level as usize].good_length as uInt;
    (*s).nice_match = configuration_table[(*s).level as usize].nice_length as c_int;
    (*s).max_chain_length = configuration_table[(*s).level as usize].max_chain as uInt;

    (*s).strstart = 0;
    (*s).block_start = 0;
    (*s).lookahead = 0;
    (*s).insert = 0;
    (*s).prev_length = MIN_MATCH - 1;
    (*s).match_length = (*s).prev_length;
    (*s).match_available = 0;
    (*s).ins_h = 0;
}

/* ===========================================================================
 * Set match_start to the longest match starting at the given string and
 * return its length. Matches shorter or equal to prev_length are discarded,
 * in which case the result is equal to prev_length and match_start is
 * garbage.
 * IN assertions: cur_match is the head of the hash chain for the current
 *   string (strstart) and its distance is <= MAX_DIST, and prev_length >= 1
 * OUT assertion: the match length is not greater than s->lookahead.
 */
#[cfg(not(feature = "fastest"))]
unsafe fn longest_match(s: *mut deflate_state, mut cur_match: IPos /* current match */) -> uInt {
    let mut chain_length: c_uint = (*s).max_chain_length;             /* max hash chain length */
    let mut scan: *mut Bytef = (*s).window.add((*s).strstart as usize); /* current string */
    let mut r#match: *mut Bytef;                                      /* matched string */
    let mut len: c_int;                                               /* length of current match */
    let mut best_len: c_int = (*s).prev_length as c_int;              /* best match length so far */
    let mut nice_match: c_int = (*s).nice_match;                      /* stop if match long enough */
    let limit: IPos = if (*s).strstart > MAX_DIST!(s) {
        (*s).strstart - MAX_DIST!(s)
    } else {
        NIL
    };
    /* Stop when cur_match becomes <= limit. To simplify the code,
     * we prevent matches with the string of window index 0.
     */
    let prev: *mut Posf = (*s).prev;
    let wmask: uInt = (*s).w_mask;

    macro_rules! ushf {
        ($p:expr) => {
            ($p as *const ushf).read_unaligned()
        };
    }

    /* Compare two bytes at a time. Note: this is not always beneficial.
     * Try with and without -DUNALIGNED_OK to check.
     */
    #[cfg(feature = "unaligned_ok")]
    let strend: *mut Bytef = (*s).window.add((*s).strstart as usize).add(MAX_MATCH as usize - 1);
    #[cfg(feature = "unaligned_ok")]
    let scan_start: ush = ushf!(scan);
    #[cfg(feature = "unaligned_ok")]
    let mut scan_end: ush = ushf!(scan.offset(best_len as isize - 1));

    #[cfg(not(feature = "unaligned_ok"))]
    let strend: *mut Bytef = (*s).window.add((*s).strstart as usize).add(MAX_MATCH as usize);
    #[cfg(not(feature = "unaligned_ok"))]
    let mut scan_end1: Byte = *scan.offset(best_len as isize - 1);
    #[cfg(not(feature = "unaligned_ok"))]
    let mut scan_end: Byte = *scan.offset(best_len as isize);

    /* The code is optimized for HASH_BITS >= 8 and MAX_MATCH-2 multiple of 16.
     * It is easy to get rid of this optimization if necessary.
     */
    Assert!((*s).hash_bits >= 8 && MAX_MATCH == 258, c"Code too clever");

    /* Do not waste too much time if we already have a good match: */
    if (*s).prev_length >= (*s).good_match {
        chain_length >>= 2;
    }
    /* Do not look for matches beyond the end of the input. This is necessary
     * to make deflate deterministic.
     */
    if nice_match as uInt > (*s).lookahead {
        nice_match = (*s).lookahead as c_int;
    }

    Assert!((*s).strstart as ulg <= (*s).window_size - MIN_LOOKAHEAD as ulg, c"need lookahead");

    'search: loop {
        'next: {
            Assert!(cur_match < (*s).strstart, c"no future");
            r#match = (*s).window.add(cur_match as usize);

            /* Skip to next match if the match length cannot increase
             * or if the match length is less than 2.  Note that the checks below
             * for insufficient lookahead only occur occasionally for performance
             * reasons.  Therefore uninitialized memory will be accessed, and
             * conditional jumps will be made that depend on those values.
             * However the length of the match is limited to the lookahead, so
             * the output of deflate is not affected by the uninitialized values.
             */
            #[cfg(feature = "unaligned_ok")]
            {
                /* This code assumes sizeof(unsigned short) == 2. Do not use
                 * UNALIGNED_OK if your compiler uses a different size.
                 */
                if ushf!(r#match.offset(best_len as isize - 1)) != scan_end ||
                    ushf!(r#match) != scan_start {
                    break 'next;
                }

                /* It is not necessary to compare scan[2] and match[2] since they are
                 * always equal when the other bytes match, given that the hash keys
                 * are equal and that HASH_BITS >= 8. Compare 2 bytes at a time at
                 * strstart+3, +5, ... up to strstart+257. We check for insufficient
                 * lookahead only every 4th comparison; the 128th check will be made
                 * at strstart+257. If MAX_MATCH-2 is not a multiple of 8, it is
                 * necessary to put more guard bytes at the end of the window, or
                 * to check more often for insufficient lookahead.
                 */
                macro_rules! next2_equal {
                    () => {{
                        scan = scan.add(2);
                        r#match = r#match.add(2);
                        ushf!(scan) == ushf!(r#match)
                    }};
                }
                Assert!(*scan.add(2) == *r#match.add(2), c"scan[2]?");
                scan = scan.add(1);
                r#match = r#match.add(1);
                while next2_equal!() && next2_equal!() && next2_equal!() && next2_equal!() &&
                    scan < strend {}

                /* Here, scan <= window+strstart+257 */
                Assert!(scan <= (*s).window.add((*s).window_size as usize - 1), c"wild scan");
                if *scan == *r#match {
                    scan = scan.add(1);
                }

                len = (MAX_MATCH - 1) as c_int - strend.offset_from(scan) as c_int;
                scan = strend.sub(MAX_MATCH as usize - 1);
            }

            #[cfg(not(feature = "unaligned_ok"))]
            {
                if *r#match.offset(best_len as isize) != scan_end ||
                    *r#match.offset(best_len as isize - 1) != scan_end1 ||
                    *r#match != *scan {
                    break 'next;
                }
                r#match = r#match.add(1);
                if *r#match != *scan.add(1) {
                    break 'next;
                }

                /* The check at best_len-1 can be removed because it will be made
                 * again later. (This heuristic is not always a win.)
                 * It is not necessary to compare scan[2] and match[2] since they
                 * are always equal when the other bytes match, given that
                 * the hash keys are equal and that HASH_BITS >= 8.
                 */
                macro_rules! next_equal {
                    () => {{
                        scan = scan.add(1);
                        r#match = r#match.add(1);
                        *scan == *r#match
                    }};
                }
                scan = scan.add(2);
                r#match = r#match.add(1);
                Assert!(*scan == *r#match, c"match[2]?");

                /* We check for insufficient lookahead only every 8th comparison;
                 * the 256th check will be made at strstart+258.
                 */
                while next_equal!() && next_equal!() && next_equal!() && next_equal!() &&
                    next_equal!() && next_equal!() && next_equal!() && next_equal!() &&
                    scan < strend {}

                Assert!(scan <= (*s).window.add((*s).window_size as usize - 1), c"wild scan");

                len = MAX_MATCH as c_int - strend.offset_from(scan) as c_int;
                scan = strend.sub(MAX_MATCH as usize);
            }

            if len > best_len {
                (*s).match_start = cur_match;
                best_len = len;
                if len >= nice_match {
                    break 'search;
                }
                #[cfg(feature = "unaligned_ok")]
                {
                    scan_end = ushf!(scan.offset(best_len as isize - 1));
                }
                #[cfg(not(feature = "unaligned_ok"))]
                {
                    scan_end1 = *scan.offset(best_len as isize - 1);
                    scan_end = *scan.offset(best_len as isize);
                }
            }
        }
        cur_match = *prev.add((cur_match & wmask) as usize) as IPos;
        if cur_match <= limit {
            break;
        }
        chain_length = chain_length.wrapping_sub(1);
        if chain_length == 0 {
            break;
        }
    }

    if best_len as uInt <= (*s).lookahead {
        return best_len as uInt;
    }
    (*s).lookahead
}

/* ---------------------------------------------------------------------------
 * Optimized version for FASTEST only
 */
#[cfg(feature = "fastest")]
unsafe fn longest_match(s: *mut deflate_state, cur_match: IPos /* current match */) -> uInt {
    let mut scan: *mut Bytef = (*s).window.add((*s).strstart as usize); /* current string */
    let mut r#match: *mut Bytef;                                      /* matched string */
    let len: c_int;                                                   /* length of current match */
    let strend: *mut Bytef = (*s).window.add((*s).strstart as usize).add(MAX_MATCH as usize);

    /* The code is optimized for HASH_BITS >= 8 and MAX_MATCH-2 multiple of 16.
     * It is easy to get rid of this optimization if necessary.
     */
    Assert!((*s).hash_bits >= 8 && MAX_MATCH == 258, c"Code too clever");

    Assert!((*s).strstart as ulg <= (*s).window_size - MIN_LOOKAHEAD as ulg, c"need lookahead");

    Assert!(cur_match < (*s).strstart, c"no future");

    r#match = (*s).window.add(cur_match as usize);

    /* Return failure if the match length is less than 2:
     */
    if *r#match != *scan || *r#match.add(1) != *scan.add(1) {
        return MIN_MATCH - 1;
    }

    /* The check at best_len-1 can be removed because it will be made
     * again later. (This heuristic is not always a win.)
     * It is not necessary to compare scan[2] and match[2] since they
     * are always equal when the other bytes match, given that
     * the hash keys are equal and that HASH_BITS >= 8.
     */
    macro_rules! next_equal {
        () => {{
            scan = scan.add(1);
            r#match = r#match.add(1);
            *scan == *r#match
        }};
    }
    scan = scan.add(2);
    r#match = r#match.add(2);
    Assert!(*scan == *r#match, c"match[2]?");

    /* We check for insufficient lookahead only every 8th comparison;
     * the 256th check will be made at strstart+258.
     */
    while next_equal!() && next_equal!() && next_equal!() && next_equal!() &&
        next_equal!() && next_equal!() && next_equal!() && next_equal!() &&
        scan < strend {}

    Assert!(scan <= (*s).window.add((*s).window_size as usize - 1), c"wild scan");

    len = MAX_MATCH as c_int - strend.offset_from(scan) as c_int;

    if len < MIN_MATCH as c_int {
        return MIN_MATCH - 1;
    }

    (*s).match_start = cur_match;
    if len as uInt <= (*s).lookahead { len as uInt } else { (*s).lookahead }
}

/* ===========================================================================
 * Check that the match at match_start is indeed a match.
 */
#[cfg(feature = "debug")]
unsafe fn check_match(s: *mut deflate_state, mut start: IPos, mut r#match: IPos, mut length: c_int) {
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
#[cfg(not(feature = "debug"))]
unsafe fn check_match(s: *mut deflate_state, start: IPos, r#match: IPos, length: c_int) {}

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
unsafe fn fill_window(s: *mut deflate_state) {
    let (mut n, mut m): (c_uint, c_uint);
    let mut p: *mut Posf;
    let mut more: c_uint; /* Amount of free space at the end of the window. */
    let wsize: uInt = (*s).w_size;

    Assert!((*s).lookahead < MIN_LOOKAHEAD, c"already enough lookahead");

    loop {
        more = ((*s).window_size - (*s).lookahead as ulg - (*s).strstart as ulg) as c_uint;

        /* Deal with !@#$% 64K limit: */
        if size_of::<c_int>() <= 2 {
            if more == 0 && (*s).strstart == 0 && (*s).lookahead == 0 {
                more = wsize;

            } else if more == c_uint::MAX {
                /* Very unlikely, but possible on 16 bit machine if
                 * strstart == 0 && lookahead == 1 (input done a byte at time)
                 */
                more -= 1;
            }
        }

        /* If the window is almost full and there is insufficient lookahead,
         * move the upper half to the lower one to make room in the upper half.
         */
        if (*s).strstart >= wsize + MAX_DIST!(s) {

            zmemcpy((*s).window, (*s).window.add(wsize as usize), wsize);
            (*s).match_start = (*s).match_start.wrapping_sub(wsize);
            (*s).strstart -= wsize; /* we now have strstart >= MAX_DIST */

            (*s).block_start -= wsize as c_long;

            /* Slide the hash table (could be avoided with 32 bit values
               at the expense of memory usage). We slide even when level == 0
               to keep the hash table consistent if we switch back to level > 0
               later. (Using level 0 permanently is not an optimal usage of
               zlib, so we don't care about this pathological case.)
             */
            n = (*s).hash_size;
            p = (*s).head.add(n as usize);
            loop {
                p = p.sub(1);
                m = *p as c_uint;
                *p = if m >= wsize { m - wsize } else { NIL } as Pos;
                n -= 1;
                if n == 0 {
                    break;
                }
            }

            n = wsize;
            #[cfg(not(feature = "fastest"))]
            {
                p = (*s).prev.add(n as usize);
                loop {
                    p = p.sub(1);
                    m = *p as c_uint;
                    *p = if m >= wsize { m - wsize } else { NIL } as Pos;
                    /* If n is not on any hash chain, prev[n] is garbage but
                     * its value will never be used.
                     */
                    n -= 1;
                    if n == 0 {
                        break;
                    }
                }
            }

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
        ) as c_uint;
        (*s).lookahead += n;

        /* Initialize the hash value now that we have some input: */
        if (*s).lookahead + (*s).insert >= MIN_MATCH {
            let mut str: uInt = (*s).strstart - (*s).insert;
            (*s).ins_h = *(*s).window.add(str as usize) as uInt;
            UPDATE_HASH!(s, (*s).ins_h, *(*s).window.add(str as usize + 1));
            const _: () = assert!(MIN_MATCH == 3, "Call UPDATE_HASH() MIN_MATCH-3 more times");
            while (*s).insert != 0 {
                UPDATE_HASH!(s, (*s).ins_h, *(*s).window.add((str + MIN_MATCH - 1) as usize));
                #[cfg(not(feature = "fastest"))]
                {
                    *(*s).prev.add((str & (*s).w_mask) as usize) = *(*s).head.add((*s).ins_h as usize);
                }
                *(*s).head.add((*s).ins_h as usize) = str as Pos;
                str += 1;
                (*s).insert -= 1;
                if (*s).lookahead + (*s).insert < MIN_MATCH {
                    break;
                }
            }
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
        let curr: ulg = (*s).strstart as ulg + (*s).lookahead as ulg;
        let mut init: ulg;

        if (*s).high_water < curr {
            /* Previous high water mark below current data -- zero WIN_INIT
             * bytes or up to end of window, whichever is less.
             */
            init = (*s).window_size - curr;
            if init > WIN_INIT as ulg {
                init = WIN_INIT as ulg;
            }
            zmemzero((*s).window.add(curr as usize), init as c_uint);
            (*s).high_water = curr + init;
        } else if (*s).high_water < curr + WIN_INIT as ulg {
            /* High water mark at or above current data, but below current data
             * plus WIN_INIT -- zero out to current data plus WIN_INIT, or up
             * to end of window, whichever is less.
             */
            init = curr + WIN_INIT as ulg - (*s).high_water;
            if init > (*s).window_size - (*s).high_water {
                init = (*s).window_size - (*s).high_water;
            }
            zmemzero((*s).window.add((*s).high_water as usize), init as c_uint);
            (*s).high_water += init;
        }
    }

    Assert!((*s).strstart as ulg <= (*s).window_size - MIN_LOOKAHEAD as ulg,
            c"not enough room for search");
}

/* ===========================================================================
 * Flush the current block, with given end-of-file flag.
 * IN assertion: strstart is set to the end of the current match.
 */
macro_rules! FLUSH_BLOCK_ONLY {
    ($s:expr, $last:expr) => {
        _tr_flush_block(
            $s,
            if (*$s).block_start >= 0 {
                (*$s).window.add((*$s).block_start as usize)
            } else {
                core::ptr::null_mut()
            },
            ((*$s).strstart as c_long - (*$s).block_start) as ulg,
            $last as c_int,
        );
        (*$s).block_start = (*$s).strstart as c_long;
        flush_pending((*$s).strm);
        Tracev!("[FLUSH]");
    };
}

/* Same but force premature exit if necessary. */
macro_rules! FLUSH_BLOCK {
    ($s:expr, $last:expr) => {
        FLUSH_BLOCK_ONLY!($s, $last);
        if (*(*$s).strm).avail_out == 0 {
            return if $last { finish_started } else { need_more };
        }
    };
}

/* ===========================================================================
 * Copy without compression as much as possible from the input stream, return
 * the current block state.
 * This function does not insert new strings in the dictionary since
 * uncompressible data is probably not useful. This function is used
 * only for the level=0 compression option.
 * NOTE: this function should be optimized to avoid extra copying from
 * window to pending_buf.
 */
unsafe fn deflate_stored(s: *mut deflate_state, flush: c_int) -> block_state {
    /* Stored blocks are limited to 0xffff bytes, pending_buf is limited
     * to pending_buf_size, and each stored block has a 5 byte header:
     */
    let mut max_block_size: ulg = 0xffff;
    let mut max_start: ulg;

    if max_block_size > (*s).pending_buf_size - 5 {
        max_block_size = (*s).pending_buf_size - 5;
    }

    /* Copy as much as possible from input to output: */
    loop {
        /* Fill the window as much as possible: */
        if (*s).lookahead <= 1 {

            Assert!(
                (*s).strstart < (*s).w_size + MAX_DIST!(s) || (*s).block_start >= (*s).w_size as c_long,
                c"slide too late"
            );

            fill_window(s);
            if (*s).lookahead == 0 && flush == Z_NO_FLUSH {
                return need_more;
            }

            if (*s).lookahead == 0 {
                break; /* flush the current block */
            }
        }
        Assert!((*s).block_start >= 0, c"block gone");

        (*s).strstart += (*s).lookahead;
        (*s).lookahead = 0;

        /* Emit a stored block if pending_buf will be full: */
        max_start = ((*s).block_start as ulg).wrapping_add(max_block_size);
        if (*s).strstart == 0 || (*s).strstart as ulg >= max_start {
            /* strstart == 0 is possible when wraparound on 16-bit machine */
            (*s).lookahead = ((*s).strstart as ulg).wrapping_sub(max_start) as uInt;
            (*s).strstart = max_start as uInt;
            FLUSH_BLOCK!(s, false);
        }
        /* Flush if we may have to slide, otherwise block_start may become
         * negative and the data will be gone:
         */
        if (*s).strstart.wrapping_sub((*s).block_start as uInt) >= MAX_DIST!(s) {
            FLUSH_BLOCK!(s, false);
        }
    }
    (*s).insert = 0;
    if flush == Z_FINISH {
        FLUSH_BLOCK!(s, true);
        return finish_done;
    }
    if (*s).strstart as c_long > (*s).block_start {
        FLUSH_BLOCK!(s, false);
    }
    block_done
}

/* ===========================================================================
 * Compress as much as possible from the input stream, return the current
 * block state.
 * This function does not perform lazy evaluation of matches and inserts
 * new strings in the dictionary only for unmatched strings or for short
 * matches. It is used only for the fast compression options.
 */
unsafe fn deflate_fast(s: *mut deflate_state, flush: c_int) -> block_state {
    let mut hash_head: IPos;       /* head of the hash chain */
    let mut bflush: c_int;       /* set if current block must be flushed */

    loop {
        /* Make sure that we always have enough lookahead, except
         * at the end of the input file. We need MAX_MATCH bytes
         * for the next match, plus MIN_MATCH bytes to insert the
         * string following the next match.
         */
        if (*s).lookahead < MIN_LOOKAHEAD {
            fill_window(s);
            if (*s).lookahead < MIN_LOOKAHEAD && flush == Z_NO_FLUSH {
                return need_more;
            }
            if (*s).lookahead == 0 {
                break; /* flush the current block */
            }
        }

        /* Insert the string window[strstart .. strstart+2] in the
         * dictionary, and set hash_head to the head of the hash chain:
         */
        hash_head = NIL;
        if (*s).lookahead >= MIN_MATCH {
            INSERT_STRING!(s, (*s).strstart, hash_head);
        }

        /* Find the longest match, discarding those <= prev_length.
         * At this point we have always match_length < MIN_MATCH
         */
        if hash_head != NIL && (*s).strstart.wrapping_sub(hash_head) <= MAX_DIST!(s) {
            /* To simplify the code, we prevent matches with the string
             * of window index 0 (in particular we have to avoid a match
             * of the string with itself at the start of the input file).
             */
            (*s).match_length = longest_match(s, hash_head);
            /* longest_match() sets match_start */
        }
        if (*s).match_length >= MIN_MATCH {
            check_match(s, (*s).strstart, (*s).match_start, (*s).match_length as c_int);

            _tr_tally_dist!(
                s,
                (*s).strstart - (*s).match_start,
                (*s).match_length - MIN_MATCH,
                bflush
            );

            (*s).lookahead -= (*s).match_length;

            /* Insert new strings in the hash table only if the match length
             * is not too large. This saves time but degrades compression.
             */
            if cfg!(not(feature = "fastest")) &&
                (*s).match_length <= (*s).max_insert_length() &&
                (*s).lookahead >= MIN_MATCH {
                (*s).match_length -= 1; /* string at strstart already in table */
                loop {
                    (*s).strstart += 1;
                    INSERT_STRING!(s, (*s).strstart, hash_head);
                    /* strstart never exceeds WSIZE-MAX_MATCH, so there are
                     * always MIN_MATCH bytes ahead.
                     */
                    (*s).match_length -= 1;
                    if (*s).match_length == 0 {
                        break;
                    }
                }
                (*s).strstart += 1;
            } else {
                (*s).strstart += (*s).match_length;
                (*s).match_length = 0;
                (*s).ins_h = *(*s).window.add((*s).strstart as usize) as uInt;
                UPDATE_HASH!(s, (*s).ins_h, *(*s).window.add((*s).strstart as usize + 1));
                const _: () = assert!(MIN_MATCH == 3, "Call UPDATE_HASH() MIN_MATCH-3 more times");
                /* If lookahead < MIN_MATCH, ins_h is garbage, but it does not
                 * matter since it will be recomputed at next deflate call.
                 */
            }
        } else {
            /* No match, output a literal byte */
            Tracevv!("{}", *(*s).window.add((*s).strstart as usize) as char);
            _tr_tally_lit!(s, *(*s).window.add((*s).strstart as usize), bflush);
            (*s).lookahead -= 1;
            (*s).strstart += 1;
        }
        if bflush != 0 {
            FLUSH_BLOCK!(s, false);
        }
    }
    (*s).insert = if (*s).strstart < MIN_MATCH - 1 { (*s).strstart } else { MIN_MATCH - 1 };
    if flush == Z_FINISH {
        FLUSH_BLOCK!(s, true);
        return finish_done;
    }
    if (*s).last_lit != 0 {
        FLUSH_BLOCK!(s, false);
    }
    block_done
}

/* ===========================================================================
 * Same as above, but achieves better compression. We use a lazy
 * evaluation for matches: a match is finally adopted only if there is
 * no better match at the next window position.
 */
#[cfg(not(feature = "fastest"))]
unsafe fn deflate_slow(s: *mut deflate_state, flush: c_int) -> block_state {
    let mut hash_head: IPos;    /* head of hash chain */
    let mut bflush: c_int;       /* set if current block must be flushed */

    /* Process the input block. */
    loop {
        /* Make sure that we always have enough lookahead, except
         * at the end of the input file. We need MAX_MATCH bytes
         * for the next match, plus MIN_MATCH bytes to insert the
         * string following the next match.
         */
        if (*s).lookahead < MIN_LOOKAHEAD {
            fill_window(s);
            if (*s).lookahead < MIN_LOOKAHEAD && flush == Z_NO_FLUSH {
                return need_more;
            }
            if (*s).lookahead == 0 {
                break; /* flush the current block */
            }
        }

        /* Insert the string window[strstart .. strstart+2] in the
         * dictionary, and set hash_head to the head of the hash chain:
         */
        hash_head = NIL;
        if (*s).lookahead >= MIN_MATCH {
            INSERT_STRING!(s, (*s).strstart, hash_head);
        }

        /* Find the longest match, discarding those <= prev_length.
         */
        (*s).prev_length = (*s).match_length;
        (*s).prev_match = (*s).match_start;
        (*s).match_length = MIN_MATCH - 1;

        if hash_head != NIL && (*s).prev_length < (*s).max_lazy_match &&
            (*s).strstart.wrapping_sub(hash_head) <= MAX_DIST!(s) {
            /* To simplify the code, we prevent matches with the string
             * of window index 0 (in particular we have to avoid a match
             * of the string with itself at the start of the input file).
             */
            (*s).match_length = longest_match(s, hash_head);
            /* longest_match() sets match_start */

            if (*s).match_length <= 5 && ((*s).strategy == Z_FILTERED ||
                (TOO_FAR <= 32767 && (*s).match_length == MIN_MATCH &&
                    (*s).strstart.wrapping_sub((*s).match_start) > TOO_FAR)) {

                /* If prev_match is also MIN_MATCH, match_start is garbage
                 * but we will ignore the current match anyway.
                 */
                (*s).match_length = MIN_MATCH - 1;
            }
        }
        /* If there was a match at the previous step and the current
         * match is not better, output the previous match:
         */
        if (*s).prev_length >= MIN_MATCH && (*s).match_length <= (*s).prev_length {
            let max_insert: uInt = (*s).strstart + (*s).lookahead - MIN_MATCH;
            /* Do not insert strings in hash table beyond this. */

            check_match(s, (*s).strstart - 1, (*s).prev_match, (*s).prev_length as c_int);

            _tr_tally_dist!(
                s,
                ((*s).strstart - 1).wrapping_sub((*s).prev_match),
                (*s).prev_length - MIN_MATCH,
                bflush
            );

            /* Insert in hash table all strings up to the end of the match.
             * strstart-1 and strstart are already inserted. If there is not
             * enough lookahead, the last two strings are not inserted in
             * the hash table.
             */
            (*s).lookahead -= (*s).prev_length - 1;
            (*s).prev_length -= 2;
            loop {
                (*s).strstart += 1;
                if (*s).strstart <= max_insert {
                    INSERT_STRING!(s, (*s).strstart, hash_head);
                }
                (*s).prev_length -= 1;
                if (*s).prev_length == 0 {
                    break;
                }
            }
            (*s).match_available = 0;
            (*s).match_length = MIN_MATCH - 1;
            (*s).strstart += 1;

            if bflush != 0 {
                FLUSH_BLOCK!(s, false);
            }

        } else if (*s).match_available != 0 {
            /* If there was no match at the previous position, output a
             * single literal. If there was a match but the current match
             * is longer, truncate the previous match to a single literal.
             */
            Tracevv!("{}", *(*s).window.add((*s).strstart as usize - 1) as char);
            _tr_tally_lit!(s, *(*s).window.add((*s).strstart as usize - 1), bflush);
            if bflush != 0 {
                FLUSH_BLOCK_ONLY!(s, 0);
            }
            (*s).strstart += 1;
            (*s).lookahead -= 1;
            if (*(*s).strm).avail_out == 0 {
                return need_more;
            }
        } else {
            /* There is no previous match to compare with, wait for
             * the next step to decide.
             */
            (*s).match_available = 1;
            (*s).strstart += 1;
            (*s).lookahead -= 1;
        }
    }
    Assert!(flush != Z_NO_FLUSH, c"no flush?");
    if (*s).match_available != 0 {
        Tracevv!("{}", *(*s).window.add((*s).strstart as usize - 1) as char);
        _tr_tally_lit!(s, *(*s).window.add((*s).strstart as usize - 1), bflush);
        (*s).match_available = 0;
    }
    (*s).insert = if (*s).strstart < MIN_MATCH - 1 { (*s).strstart } else { MIN_MATCH - 1 };
    if flush == Z_FINISH {
        FLUSH_BLOCK!(s, true);
        return finish_done;
    }
    if (*s).last_lit != 0 {
        FLUSH_BLOCK!(s, false);
    }
    block_done
}

/* ===========================================================================
 * For Z_RLE, simply look for runs of bytes, generate matches only of distance
 * one.  Do not maintain a hash table.  (It will be regenerated if this run of
 * deflate switches away from Z_RLE.)
 */
unsafe fn deflate_rle(s: *mut deflate_state, flush: c_int) -> block_state {
    let mut bflush: c_int;      /* set if current block must be flushed */
    let mut prev: uInt;         /* byte at distance one to match */
    let mut scan: *mut Bytef;   /* scan goes up to strend for length of run */
    let mut strend: *mut Bytef;

    loop {
        /* Make sure that we always have enough lookahead, except
         * at the end of the input file. We need MAX_MATCH bytes
         * for the longest run, plus one for the unrolled loop.
         */
        if (*s).lookahead <= MAX_MATCH {
            fill_window(s);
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
            prev = *scan as uInt;
            macro_rules! next_equal {
                () => {{
                    scan = scan.add(1);
                    prev == *scan as uInt
                }};
            }
            if next_equal!() && next_equal!() && next_equal!() {
                strend = (*s).window.add((*s).strstart as usize).add(MAX_MATCH as usize);
                while next_equal!() && next_equal!() &&
                    next_equal!() && next_equal!() &&
                    next_equal!() && next_equal!() &&
                    next_equal!() && next_equal!() &&
                    scan < strend {}
                (*s).match_length = MAX_MATCH - strend.offset_from(scan) as uInt;
                if (*s).match_length > (*s).lookahead {
                    (*s).match_length = (*s).lookahead;
                }
            }
            Assert!(scan <= (*s).window.add((*s).window_size as usize - 1), c"wild scan");
        }

        /* Emit match if have run of MIN_MATCH or longer, else emit literal */
        if (*s).match_length >= MIN_MATCH {
            check_match(s, (*s).strstart, (*s).strstart - 1, (*s).match_length as c_int);

            _tr_tally_dist!(s, 1, (*s).match_length - MIN_MATCH, bflush);

            (*s).lookahead -= (*s).match_length;
            (*s).strstart += (*s).match_length;
            (*s).match_length = 0;
        } else {
            /* No match, output a literal byte */
            Tracevv!("{}", *(*s).window.add((*s).strstart as usize) as char);
            _tr_tally_lit!(s, *(*s).window.add((*s).strstart as usize), bflush);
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
    if (*s).last_lit != 0 {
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
            fill_window(s);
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
        _tr_tally_lit!(s, *(*s).window.add((*s).strstart as usize), bflush);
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
    if (*s).last_lit != 0 {
        FLUSH_BLOCK!(s, false);
    }
    block_done
}
