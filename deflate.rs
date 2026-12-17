/* deflate.rs -- internal compression state
 * Copyright (C) 1995-2026 Jean-loup Gailly
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

use crate::deflate_fast::deflate_fast;
use crate::deflate_huff::deflate_huff;
#[cfg(not(feature = "no_medium_strategy"))]
use crate::deflate_medium::{deflate_medium, deflate_medium_fizzle};
use crate::deflate_p::{compress_func, flush_pending_inline, read_buf};
#[cfg(not(feature = "no_gzip"))]
use crate::arch_functions::crc32_small;
use crate::functable::*;
#[cfg(not(feature = "no_quick_strategy"))]
use crate::deflate_quick::deflate_quick;
use crate::deflate_rle::deflate_rle;
use crate::deflate_slow::deflate_slow;
use crate::deflate_stored::deflate_stored;
#[cfg(feature = "s390_dfltcc_deflate")]
use crate::dfltcc_deflate::*;
pub use crate::insert_string::{insert_knuth_batch, insert_knuth_batch_head, insert_knuth_stepped, insert_roll_batch};
use crate::insert_string_p::{insert_knuth, insert_knuth_head, update_hash_roll};
use crate::trees::*;
use crate::zmemory::*;
use crate::zutil::*;
use core::ffi::{c_char, c_int, c_long, c_uchar, c_uint, c_ulong, c_void};
use core::ptr::{copy, copy_nonoverlapping, null_mut, write_bytes};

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

pub const BIT_BUF_SIZE: u32 = 64;
/* size of bit buffer in bi_buf */

pub const END_BLOCK: usize = 256;
/* end of block literal code */

pub const INIT_STATE: c_int = 1;    /* zlib header -> BUSY_STATE */
pub const GZIP_STATE: c_int = 4;    /* gzip header -> BUSY_STATE | EXTRA_STATE */
pub const EXTRA_STATE: c_int = 5;   /* gzip extra block -> NAME_STATE */
pub const NAME_STATE: c_int = 6;    /* gzip file name -> COMMENT_STATE */
pub const COMMENT_STATE: c_int = 7; /* gzip comment -> HCRC_STATE */
pub const HCRC_STATE: c_int = 8;    /* gzip header CRC -> BUSY_STATE */
pub const BUSY_STATE: c_int = 2;    /* deflate -> FINISH_STATE */
pub const FINISH_STATE: c_int = 3;  /* stream complete */
pub const MAX_STATE: c_int = if cfg!(not(feature = "no_gzip")) { HCRC_STATE } else { FINISH_STATE };
/* Stream status */

#[cfg(not(feature = "with_reduced_mem"))]
pub const HASH_SIZE: u32 = 65536;         /* number of elements in hash table */
#[cfg(not(feature = "with_reduced_mem"))]
pub const HASH_BITS: u32 = 16;            /* log2(HASH_SIZE) */
#[cfg(feature = "with_reduced_mem")]
pub const HASH_SIZE: u32 = 32768;
#[cfg(feature = "with_reduced_mem")]
const _: () = assert!(HASH_SIZE & (HASH_SIZE - 1) == 0, "HASH_SIZE must be a perfect power of 2!");
#[cfg(feature = "with_reduced_mem")]
const _: () = assert!(HASH_SIZE >= 64 && HASH_SIZE <= 524288,
    "HASH_SIZE must be within 64-524288. Note that non-default sizes are not supported, and might not work correctly.");
#[cfg(feature = "with_reduced_mem")]
pub const HASH_BITS: u32 = match HASH_SIZE {
    64 => 6,
    128 => 7,
    256 => 8,
    512 => 9,
    1024 => 10,
    2048 => 11,
    4096 => 12,
    8192 => 13,
    16384 => 14,
    32768 => 15,
    65536 => 16,
    131072 => 17,
    262144 => 18,
    524288 => 19,
    _ => 0,
};

pub const HASH_MASK: u32 = HASH_SIZE - 1; /* HASH_SIZE-1 */

pub const MIN_ROLL_LEVEL: c_int = 9;
/* Levels at and above this use the rolling three-byte hash, which can find
 * minimum-length matches the four-byte Knuth hash cannot index.
 *
 * Every level at and above this must map to deflate_slow in configuration_table
 * to prevent the hash chains from mixing Knuth and rolling hashes.
 */
const _: () = assert!(MIN_ROLL_LEVEL >= 7, "MIN_ROLL_LEVEL must only reach levels that map to deflate_slow");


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
/* A Pos is an index in the character window. We use short instead of int to
 * save space in the various tables.
 */

/* Type definitions for hash callbacks */
pub type insert_batch_func = unsafe fn(s: *mut deflate_state, window: *mut c_uchar, str: u32, count: u32);

/* Match function. Returns the longest match. */
pub type longest_match_func = unsafe fn(s: *mut deflate_state, cur_match: u32) -> u32;

/* Struct for memory allocation handling */
#[repr(C)]
pub struct deflate_allocs {
    pub buf_start: *mut c_char,
    pub zfree: free_func,
    pub state: *mut deflate_state,
    pub window: *mut c_uchar,
    pub pending_buf: *mut c_uchar,
    pub prev: *mut Pos,
    pub head: *mut Pos,
}

#[repr(C, align(64))]
pub struct deflate_state {
                /* Cacheline 0 */
    pub strm: *mut z_stream,    /* pointer back to this zlib stream */
    pub pending_buf: *mut c_uchar, /* output still pending */
    pub pending_out: *mut c_uchar, /* next pending byte to output to the stream */
    pub pending_buf_size: u32,  /* size of pending_buf */
    pub pending: u32,           /* nb of bytes in the pending buffer */
    pub wrap: c_int,            /* bit 0 true for zlib, bit 1 true for gzip */
    pub gzindex: u32,           /* where in extra, name, or comment */
    pub gzhead: gz_headerp,     /* gzip header information to write */
    pub status: c_int,          /* as the name implies */
    pub last_flush: c_int,      /* value of flush param for previous deflate call */
    pub reproducible: c_int,    /* Whether reproducible compression results are required. */

    pub block_open: c_uint,
    /* Whether or not a block is currently open for the QUICK deflation scheme.
     * This is set to 1 if there is an active block, or 0 if the block was just closed.
     */

                /* Cacheline 1 */

    pub lookahead: c_uint,      /* number of valid bytes ahead in window */
    pub strstart: c_uint,       /* start of string to insert */
    pub w_size: c_uint,         /* LZ77 window size (32K by default) */

    pub block_start: c_int,     /* Window position at the beginning of the current output block.
                                 * Gets negative when the window is moved backwards. */

    pub high_water: c_uint,
    /* High water mark offset in window for initialized bytes -- bytes above
     * this are set to zero in order to avoid memory check warnings when
     * longest match routines access bytes past the input.  This is then
     * updated to the new high water mark.
     */

    pub window_size: c_uint,
    /* Actual size of the window buffer: W_BUF_SIZE, except when the user
     * input buffer is directly used as sliding window.
     */

    pub window: *mut c_uchar,
    /* Sliding window. Input bytes are read into the free space at the end of
     * the buffer, and move down later to keep a dictionary of at least wSize
     * bytes. With this organization, matches are limited to a distance of
     * wSize-STD_MAX_MATCH bytes, but this ensures that IO is always
     * performed with a length multiple of the block size. Also, it limits
     * the window size to 64K, which is quite useful on MSDOS.
     * To do: use the user input buffer as sliding window.
     */

    pub prev: *mut Pos,
    /* Link to older string with same hash index. To limit the size of this
     * array to 64K, this link is maintained only for the last 32K strings.
     * An index in this array is thus a window index modulo 32K.
     */

    pub head: *mut Pos, /* Heads of the hash chains or 0. */

    pub ins_h: u32, /* hash index of string to be inserted */

    pub match_length: c_uint,   /* length of best match */
    pub match_available: c_int, /* set if previous match exists */
    pub prev_match: u32,        /* previous match (used by deflate_slow) */

                /* Cacheline 2 */

    pub match_start: c_uint,    /* start of matching string */

    pub prev_length: c_uint,
    /* Length of the best match at previous step. Matches not greater than this
     * are discarded. This is used in the lazy match evaluation.
     */

    pub max_chain_length: c_uint,
    /* To speed up deflation, hash chains are never searched beyond this length.
     * A higher limit improves compression ratio but degrades the speed.
     */

    pub max_lazy_match: c_uint,
    /* Attempt to find a better match only when the current match is strictly smaller
     * than this value. This mechanism is used only for compression levels >= 4.
     */

    pub level: c_int,       /* compression level (1..9) */
    pub strategy: c_int,    /* favor or force Huffman coding*/
    pub good_match: c_uint, /* Use a faster search when the previous match is longer than this */
    pub nice_match: c_int,  /* Stop searching when current match exceeds this */
    pub insert: c_uint,     /* bytes at end of window left to insert */

    pub bi_used: i32,           /* Last number of used bits when going to a byte boundary. */
    pub bi_buf: u64,            /* Output buffer.
                                 * Bits are inserted starting at the bottom (least significant bits). */
    pub bi_valid: i32,          /* Number of valid bits in bi_buf.
                                 * All bits above the last valid bit are always zero. */

    pub padding: [i32; 2],      /* Keeps Cacheline 3 aligned */

                /* used by trees.rs: */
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

                /* Cacheline 3 */

    pub sym_buf: *mut c_uchar, /* buffer for distances and literals/lengths */

    pub sym_next: c_uint,      /* running index in symbol buffer */
    pub sym_end: c_uint,       /* symbol table full when sym_next reaches this */

    pub opt_len: c_uint,    /* bit length of current block with optimal trees */
    pub static_len: c_uint, /* bit length of current block with static trees */

    pub l_desc: tree_desc,  /* desc. for literal tree */
    pub d_desc: tree_desc,  /* desc. for distance tree */
    pub bl_desc: tree_desc, /* desc. for bit length tree */

    pub bl_count: [u16; MAX_BITS + 1],
    /* number of codes at each bit length for an optimal tree */

    pub pq_leaves: [u32; L_CODES + 1],  /* build_tree() packed leaf entries */
    pub pq_scratch: [u32; L_CODES + 1], /* build_tree() radix buffer and internal node FIFO */

    pub dyn_ltree: [ct_data; HEAP_SIZE],       /* literal and length tree */
    pub dyn_dtree: [ct_data; 2 * D_CODES + 1], /* distance tree */
    pub bl_tree: [ct_data; 2 * BL_CODES + 1],  /* Huffman tree for bit lengths */

    pub alloc_bufs: *mut deflate_allocs,

    #[cfg(feature = "s390_dfltcc_deflate")]
    pub arch: arch_deflate_state, /* architecture-specific extensions */

    /* compressed_len and bits_sent are only used if zlib_debug is defined */
    #[cfg(feature = "zlib_debug")]
    pub compressed_len: c_ulong, /* total bit length of compressed file mod 2^32 */
    #[cfg(feature = "zlib_debug")]
    pub bits_sent: c_ulong,      /* bit length of compressed data sent mod 2^32 */

    /* Level-selected function variants, set by lm_set_level() */
    pub longest_match: longest_match_func,
    pub insert_batch: insert_batch_func,

    pub slide_len: u32,
    /* Number of bytes the window was moved down by the last slide. Always a
     * multiple of w_size so prev slots keep their positions.
     */

    pub fill_end: u32,
    /* Where a 2 * w_size buffer would end its data, minus MIN_LOOKAHEAD. Reads stop there so
     * refills happen at the same positions as with a 2 * w_size buffer.
     */

    pub max_dist: u32,
    /* Longest match distance, set by deflateInit2() from the window buffer size */

    /* Reserved for future use and alignment purposes */
    pub reserved: [i32; 17],
}

impl deflate_state {
    pub fn max_insert_count(&self) -> c_uint {
        self.max_lazy_match
    }
    /* Limit number of hash inserts, saving time but sacrificing compression.
     * Used by deflate_fast and deflate_medium.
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
    let w: u16 = Z_U16_TO_LE!(w);
    zng_memwrite_2((*s).pending_buf.add((*s).pending as usize), w);
    (*s).pending += 2;
}

/* ===========================================================================
 * Output a short MSB first on the stream.
 * IN assertion: there is enough room in pending_buf.
 */
#[inline]
pub unsafe fn put_short_msb(s: *mut deflate_state, w: u16) {
    let w: u16 = Z_U16_TO_BE!(w);
    zng_memwrite_2((*s).pending_buf.add((*s).pending as usize), w);
    (*s).pending += 2;
}

/* ===========================================================================
 * Output a 32-bit unsigned int LSB first on the stream.
 * IN assertion: there is enough room in pending_buf.
 */
#[inline]
pub unsafe fn put_uint32(s: *mut deflate_state, dw: u32) {
    let dw: u32 = Z_U32_TO_LE!(dw);
    zng_memwrite_4((*s).pending_buf.add((*s).pending as usize), dw);
    (*s).pending += 4;
}

/* ===========================================================================
 * Output a 32-bit unsigned int MSB first on the stream.
 * IN assertion: there is enough room in pending_buf.
 */
#[inline]
pub unsafe fn put_uint32_msb(s: *mut deflate_state, dw: u32) {
    let dw: u32 = Z_U32_TO_BE!(dw);
    zng_memwrite_4((*s).pending_buf.add((*s).pending as usize), dw);
    (*s).pending += 4;
}

/* ===========================================================================
 * Output a 64-bit unsigned int LSB first on the stream.
 * IN assertion: there is enough room in pending_buf.
 */
#[inline]
pub unsafe fn put_uint64(s: *mut deflate_state, lld: u64) {
    let lld: u64 = Z_U64_TO_LE!(lld);
    zng_memwrite_8((*s).pending_buf.add((*s).pending as usize), lld);
    (*s).pending += 8;
}


pub const MIN_LOOKAHEAD: c_uint = STD_MAX_MATCH + STD_MIN_MATCH + 1;
/* Minimum amount of lookahead, except at the end of the input file.
 * See deflate.rs for comments about the STD_MIN_MATCH+1.
 */

macro_rules! MAX_DIST {
    ($s:expr) => {
        (*$s).max_dist
    };
}
pub(crate) use MAX_DIST;
/* In order to simplify the code, particularly on 16 bit machines, match
 * distances are limited to MAX_DIST instead of WSIZE.
 */

macro_rules! W_MASK {
    ($s:expr) => {
        ((*$s).w_size - 1)
    };
}
pub(crate) use W_MASK;
/* Window mask: w_size is always a power of 2, so w_mask = w_size - 1 */

#[cfg(not(feature = "with_reduced_mem"))]
pub const W_BUF_MIN: u32 = 32768;
#[cfg(feature = "with_reduced_mem")]
pub const W_BUF_MIN: u32 = 8192;
/* Smallest physical window buffer. with_reduced_mem lowers it to 8K. */

macro_rules! W_BUF_SIZE {
    ($wsize:expr) => {
        MAX!(2 * ($wsize), W_BUF_MIN)
    };
}
/* Size of the physical window buffer. By default, it is at least 32K so small
 * compression windows slide rarely instead of every w_size bytes. 16-bit head
 * and prev entries cap the buffer at 64K.
 */

macro_rules! W_BITS {
    ($s:expr) => {
        $crate::fallback_builtins::zng_ctz32((*$s).w_size)
    };
}
#[cfg(feature = "s390_dfltcc_deflate")]
pub(crate) use W_BITS;
/* Window bits: log2(w_size), computed from w_size since w_size is a power of 2 */

pub const WIN_INIT: c_uint = STD_MAX_MATCH;
/* Number of bytes after end of data in window to initialize in order to avoid
   memory checker errors from longest match routines */

macro_rules! d_code {
    ($dist:expr) => {
        zng_dist_code[if $dist < 256 { $dist as usize } else { 256 + ($dist >> 7) as usize }]
    };
}
pub(crate) use d_code;
/* Mapping from a distance to a distance code. dist is the distance - 1 and
 * must not have side effects. zng_dist_code[256] and zng_dist_code[257] are never
 * used.
 */

/* Bit buffer and compress bits calculation debugging */
#[cfg(feature = "zlib_debug")]
macro_rules! cmpr_bits_add {
    ($s:expr, $len:expr) => { (*$s).compressed_len += $len as core::ffi::c_ulong };
}
#[cfg(feature = "zlib_debug")]
macro_rules! cmpr_bits_align {
    ($s:expr) => { (*$s).compressed_len = ALIGN_UP!((*$s).compressed_len, 8) };
}
#[cfg(feature = "zlib_debug")]
macro_rules! sent_bits_add {
    ($s:expr, $bits:expr) => { (*$s).bits_sent += $bits as core::ffi::c_ulong };
}
#[cfg(feature = "zlib_debug")]
macro_rules! sent_bits_align {
    ($s:expr) => { (*$s).bits_sent = ALIGN_UP!((*$s).bits_sent, 8) };
}
#[cfg(not(feature = "zlib_debug"))]
macro_rules! cmpr_bits_add {
    ($s:expr, $len:expr) => { Z_UNUSED!($len); };
}
#[cfg(not(feature = "zlib_debug"))]
macro_rules! cmpr_bits_align {
    ($s:expr) => {};
}
#[cfg(not(feature = "zlib_debug"))]
macro_rules! sent_bits_add {
    ($s:expr, $bits:expr) => { Z_UNUSED!($bits); };
}
#[cfg(not(feature = "zlib_debug"))]
macro_rules! sent_bits_align {
    ($s:expr) => {};
}
pub(crate) use {cmpr_bits_add, cmpr_bits_align, sent_bits_add, sent_bits_align};

/* ===========================================================================
 *  Architecture-specific hooks.
 */
/* DFLTCC instructions require window to be page-aligned */
#[cfg(feature = "s390_dfltcc_deflate")]
macro_rules! PAD_WINDOW {
    ($bpos:expr) => { PAD_4096!($bpos) };
}
#[cfg(feature = "s390_dfltcc_deflate")]
const WINDOW_PAD_SIZE: usize = 4096;
#[cfg(feature = "s390_dfltcc_deflate")]
macro_rules! HINT_ALIGNED_WINDOW {
    ($p:expr) => { HINT_ALIGNED_4096!($p) };
}
#[cfg(not(feature = "s390_dfltcc_deflate"))]
const WINDOW_PAD_SIZE: usize = 64;
#[cfg(not(feature = "s390_dfltcc_deflate"))]
#[macro_use]
pub(crate) mod hooks {
    macro_rules! PAD_WINDOW {
        ($bpos:expr) => { PAD_64!($bpos) };
    }
    macro_rules! HINT_ALIGNED_WINDOW {
        ($p:expr) => { HINT_ALIGNED_64!($p) };
    }
    /* Adjust the window size for the arch-specific deflate code. */
    macro_rules! DEFLATE_ADJUST_WINDOW_SIZE {
        ($n:expr) => { $n };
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
        ($strm:expr, $level:expr, $strategy:expr, $hook_flush:expr) => {};
    }
    /* Returns whether the last deflate(flush) operation did everything it's supposed to do. */
    macro_rules! DEFLATE_DONE {
        ($strm:expr, $flush:expr) => { true };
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
    pub(crate) use DEFLATE_NEED_CHECKSUM;
    /* Returns whether reproducibility parameter can be set to a given value. */
    macro_rules! DEFLATE_CAN_SET_REPRODUCIBLE {
        ($strm:expr, $reproducible:expr) => { true };
    }
}

/* deflate.rs -- compress data using the deflation algorithm
 * Copyright (C) 1995-2026 Jean-loup Gailly and Mark Adler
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
 *      Available at https://datatracker.ietf.org/doc/html/rfc1951
 *
 *      A description of the Rabin and Karp algorithm is given in the book
 *         "Algorithms" by R. Sedgewick, Addison-Wesley, p252.
 *
 *      Fiala,E.R., and Greene,D.H.
 *         Data Compression with Finite Windows, Comm.ACM, 32,4 (1989) 490-595
 *
 */

#[used]
pub static deflate_copyright: [u8; 68] = *b" deflate 1.3.2 Copyright 1995-2026 Jean-loup Gailly and Mark Adler \0";
/*
  If you use the zlib library in a product, an acknowledgment is welcome
  in the documentation of your product. If for some reason you cannot
  include such an acknowledgment, I would appreciate that you keep this
  copyright string in the executable of your product.
 */

use block_state::*;

/* Values for max_lazy_match, good_match and max_chain_length, depending on
 * the desired pack level (0..9). The values given below have been tuned to
 * exclude worst case performance for pathological files. Better values may be
 * found for specific files.
 */
struct config {
    good_length: u16, /* reduce lazy search above this match length */
    max_lazy: u16,    /* deflate_slow: do not perform lazy search above this match length
                       * deflate_fast/medium: tunes hash insertion count/selection */
    nice_length: u16, /* quit search above this match length */
    max_chain: u16,
    func: compress_func,
}

const fn config(good_length: u16, max_lazy: u16, nice_length: u16, max_chain: u16, func: compress_func) -> config {
    config { good_length, max_lazy, nice_length, max_chain, func }
}

static configuration_table: [config; 10] = [
/*             good lazy nice chain */
/* 0 */ config(0,    0,   0,    0, deflate_stored),  /* store only */

#[cfg(feature = "no_quick_strategy")]
/* 1 */ config(4,    2,   8,    4, deflate_fast), /* max speed, no lazy matches */
#[cfg(feature = "no_quick_strategy")]
/* 2 */ config(4,    3,  16,    8, deflate_fast),
#[cfg(not(feature = "no_quick_strategy"))]
/* 1 */ config(0,    0,   0,    0, deflate_quick),
#[cfg(not(feature = "no_quick_strategy"))]
/* 2 */ config(4,    3,   8,    4, deflate_fast), /* max speed, no lazy matches */

#[cfg(feature = "no_medium_strategy")]
/* 3 */ config(4,    6,  32,  32, deflate_fast),
#[cfg(feature = "no_medium_strategy")]
/* 4 */ config(4,    4,  16,  16, deflate_slow),
#[cfg(feature = "no_medium_strategy")]
/* 5 */ config(8,   16,  32,  32, deflate_slow),
#[cfg(feature = "no_medium_strategy")]
/* 6 */ config(8,   16, 128, 128, deflate_slow),
#[cfg(not(feature = "no_medium_strategy"))]
/* 3 */ config(4,   16,  16,   6, deflate_medium),
#[cfg(not(feature = "no_medium_strategy"))]
/* 4 */ config(4,   28,  32,  24, deflate_medium),
#[cfg(not(feature = "no_medium_strategy"))]
/* 5 */ config(8,   48,  32,  32, deflate_medium_fizzle),
#[cfg(not(feature = "no_medium_strategy"))]
/* 6 */ config(8,   56, 128, 128, deflate_medium_fizzle),

/* 7 */ config(8,   32, 128, 256, deflate_slow),
/* 8 */ config(32, 128, 258, 1024, deflate_slow),
/* 9 */ config(32, 258, 258, 4096, deflate_slow)]; /* max compression */

/* Note: the deflate() code requires max_lazy >= STD_MIN_MATCH and max_chain >= 4
 * For deflate_fast() (levels <= 3) good is ignored and lazy has a different
 * meaning.
 */

/* Level 1 uses deflate_quick, which only reads the hash chain head, so it can
 * skip prev maintenance. When quick is compiled out level 1 falls back to
 * deflate_fast, which walks the chains like every other level. */
const HAVE_QUICK_STRATEGY: bool = cfg!(not(feature = "no_quick_strategy"));

/* rank Z_BLOCK between Z_NO_FLUSH and Z_PARTIAL_FLUSH */
macro_rules! RANK {
    ($f:expr) => {
        ($f * 2) - if $f > 4 { 9 } else { 0 }
    };
}

/* ===========================================================================
 * Initialize the hash table. prev[] will be initialized on the fly.
 */
macro_rules! CLEAR_HASH {
    ($s:expr) => {
        {
            write_bytes((*$s).head as *mut c_uchar, 0, HASH_SIZE as usize * size_of::<Pos>());
        }
    };
}

/* Configurations that never read the hash table. When deflateParams() switches
 * to a configuration that does read it, it rebuilds the table from the window.
 */
macro_rules! HASHLESS {
    ($level:expr, $strategy:expr) => {
        ($level == 0 || $strategy == Z_HUFFMAN_ONLY || $strategy == Z_RLE)
    };
}

#[cfg(feature = "def_alloc_debug")]
macro_rules! LOGSZP {
    ($name:expr, $size:expr, $loc:expr, $pad:expr) => {
        eprintln!("{} is {} bytes, offset {}, padded {}", $name, $size, $loc, $pad)
    };
}
#[cfg(not(feature = "def_alloc_debug"))]
macro_rules! LOGSZP {
    ($name:expr, $size:expr, $loc:expr, $pad:expr) => {};
}

/* Extra bytes reserved between the pending buffer and the symbol buffers, and at
 * the end of the pending allocation. send_bits_flush stores 8 bytes unconditionally but
 * only advances past the complete ones, so its stores reach up to 7 bytes beyond the
 * logical output position, which may otherwise clobber unread symbols as the output
 * chases the symbol buffer, or run past the allocation. */
const PENDING_BUF_PAD: usize = 8;

const LIT_BUFS: usize = 4;

macro_rules! PENDING_BUF_SIZE {
    ($lit_bufsize:expr) => {
        ($lit_bufsize as usize * LIT_BUFS) + 1 + PENDING_BUF_PAD
    };
}

/* ===========================================================================
 * Allocate a big buffer and divide it up into the various buffers deflate needs.
 * Handles alignment of allocated buffer and alignment of individual buffers.
 */
pub unsafe fn alloc_deflate(strm: *mut z_stream, windowBits: c_int, lit_bufsize: c_int) -> *mut deflate_allocs {
    let mut curr_size: usize = 0;

    /* Define sizes */
    let window_size: usize = DEFLATE_ADJUST_WINDOW_SIZE!(W_BUF_SIZE!(1 << windowBits) as usize);
    let prev_size: usize = (1 << windowBits) * size_of::<Pos>();
    let head_size: usize = HASH_SIZE as usize * size_of::<Pos>();
    let pending_size: usize = PENDING_BUF_SIZE!(lit_bufsize);
    let state_size: usize = size_of::<deflate_state>();
    let alloc_size: usize = size_of::<deflate_allocs>();

    /* Calculate relative buffer positions and paddings */
    LOGSZP!("window", window_size, PAD_WINDOW!(curr_size), PADSZ!(curr_size, WINDOW_PAD_SIZE));
    let window_pos: usize = PAD_WINDOW!(curr_size);
    curr_size = window_pos + window_size;

    LOGSZP!("prev", prev_size, PAD_64!(curr_size), PADSZ!(curr_size, 64));
    let prev_pos: usize = PAD_64!(curr_size);
    curr_size = prev_pos + prev_size;

    LOGSZP!("head", head_size, PAD_64!(curr_size), PADSZ!(curr_size, 64));
    let head_pos: usize = PAD_64!(curr_size);
    curr_size = head_pos + head_size;

    LOGSZP!("pending", pending_size, PAD_64!(curr_size), PADSZ!(curr_size, 64));
    let pending_pos: usize = PAD_64!(curr_size);
    curr_size = pending_pos + pending_size;

    LOGSZP!("state", state_size, PAD_64!(curr_size), PADSZ!(curr_size, 64));
    let state_pos: usize = PAD_64!(curr_size);
    curr_size = state_pos + state_size;

    LOGSZP!("alloc", alloc_size, PAD_16!(curr_size), PADSZ!(curr_size, 16));
    let alloc_pos: usize = PAD_16!(curr_size);
    curr_size = alloc_pos + alloc_size;

    /* Add 64-1 or 4096-1 to allow window alignment, and round size of buffer up to multiple of 64 */
    let total_size: usize = PAD_64!(curr_size + (WINDOW_PAD_SIZE - 1));

    /* Allocate buffer, align to 64-byte cacheline, and zerofill the resulting buffer */
    let original_buf = (*strm).zalloc.unwrap()((*strm).opaque, 1, total_size as c_uint) as *mut c_char;
    if original_buf.is_null() {
        return null_mut();
    }

    let buff: *mut c_char = HINT_ALIGNED_WINDOW!(original_buf.add(PADSZ!(original_buf, WINDOW_PAD_SIZE)));
    LOGSZP!("Buffer alloc", total_size, PADSZ!(original_buf, WINDOW_PAD_SIZE), PADSZ!(curr_size, WINDOW_PAD_SIZE));

    /* Initialize alloc_bufs */
    let alloc_bufs = buff.add(alloc_pos) as *mut deflate_allocs;
    (*alloc_bufs).buf_start = original_buf;
    (*alloc_bufs).zfree = (*strm).zfree;

    /* Assign buffers */
    (*alloc_bufs).window = HINT_ALIGNED_WINDOW!(buff.add(window_pos)) as *mut c_uchar;
    (*alloc_bufs).prev = HINT_ALIGNED_64!(buff.add(prev_pos)) as *mut Pos;
    (*alloc_bufs).head = HINT_ALIGNED_64!(buff.add(head_pos)) as *mut Pos;
    (*alloc_bufs).pending_buf = HINT_ALIGNED_64!(buff.add(pending_pos)) as *mut c_uchar;
    (*alloc_bufs).state = HINT_ALIGNED_16!(buff.add(state_pos)) as *mut deflate_state;

    write_bytes((*alloc_bufs).prev as *mut c_char, 0, prev_size);

    alloc_bufs
}

/* ===========================================================================
 * Free all allocated deflate buffers
 */
#[inline]
unsafe fn free_deflate(strm: *mut z_stream) {
    let state = (*strm).state as *mut deflate_state;

    if !(*state).alloc_bufs.is_null() {
        let alloc_bufs: *mut deflate_allocs = (*state).alloc_bufs;
        (*alloc_bufs).zfree.unwrap()((*strm).opaque, (*alloc_bufs).buf_start as *mut c_void);
        (*strm).state = null_mut();
    }
}

/* ===========================================================================
 * Initialize deflate state and buffers.
 * This function is hidden in ZLIB_COMPAT builds.
 */
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflateInit2")))]
pub unsafe extern "C" fn deflateInit2(
    strm: *mut z_stream,
    mut level: i32,
    method: i32,
    mut windowBits: i32,
    memLevel: i32,
    strategy: i32,
) -> i32 {
    /* Todo: ignore strm->next_in if we use it as window */
    let s: *mut deflate_state;
    let mut wrap: c_int = 1;

    /* Initialize functable */
    FUNCTABLE_INIT!();

    if strm.is_null() {
        return Z_STREAM_ERROR;
    }

    (*strm).msg = core::ptr::null();
    if (*strm).zalloc.is_none() {
        (*strm).zalloc = Some(zcalloc);
        (*strm).opaque = core::ptr::null_mut();
    }
    if (*strm).zfree.is_none() {
        (*strm).zfree = Some(zcfree);
    }

    if level == Z_DEFAULT_COMPRESSION {
        level = 6;
    }

    if windowBits < 0 { /* suppress zlib wrapper */
        wrap = 0;
        if windowBits < -MAX_WBITS {
            return Z_STREAM_ERROR;
        }
        windowBits = -windowBits;
    } else if cfg!(not(feature = "no_gzip")) && windowBits > MAX_WBITS {
        wrap = 2; /* write gzip wrapper instead */
        windowBits -= 16;
    }
    if memLevel < 1 || memLevel > MAX_MEM_LEVEL || method != Z_DEFLATED ||
        windowBits < MIN_WBITS || windowBits > MAX_WBITS || level < 0 || level > 9 ||
        strategy < 0 || strategy > Z_FIXED || (windowBits == 8 && wrap != 1) {
        return Z_STREAM_ERROR;
    }
    if windowBits == 8 {
        windowBits = 9; /* until 256-byte window bug fixed */
    }

    /* Allocate buffers */
    let lit_bufsize: c_int = 1 << (memLevel + 6);
    let alloc_bufs: *mut deflate_allocs = alloc_deflate(strm, windowBits, lit_bufsize);
    if alloc_bufs.is_null() {
        return Z_MEM_ERROR;
    }

    s = (*alloc_bufs).state;
    (*s).alloc_bufs = alloc_bufs;
    (*s).window = (*alloc_bufs).window;
    (*s).prev = (*alloc_bufs).prev;
    (*s).head = (*alloc_bufs).head;
    (*s).pending_buf = (*alloc_bufs).pending_buf;

    (*strm).state = s as *mut internal_state;
    (*s).strm = strm;
    (*s).status = INIT_STATE; /* to pass state test in deflateReset() */

    (*s).wrap = wrap;
    (*s).w_size = 1 << windowBits;
    /* Longest match distance. A window slide keeps at least this much history before strstart. */
    if W_BUF_SIZE!((*s).w_size) >= 2 * (*s).w_size + MIN_LOOKAHEAD {
        /* The buffer fits two windows and the lookahead, so a slide keeps a whole window. The
         * distance stops one byte short of it. The prev table is indexed by position modulo
         * w_size, so the position w_size bytes back shares a slot with strstart. Inserting
         * strstart overwrites the link of that position. */
        (*s).max_dist = (*s).w_size - 1;
    } else {
        /* The buffer fits two windows only, so the lookahead takes its room from the kept window */
        (*s).max_dist = (*s).w_size - MIN_LOOKAHEAD;
    }

    (*s).high_water = 0; /* nothing written to s->window yet */

    (*s).lit_bufsize = lit_bufsize as c_uint; /* 16K elements by default */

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

    (*s).pending_buf_size = (*s).lit_bufsize * 4;

    (*s).sym_buf = (*s).pending_buf.add((*s).lit_bufsize as usize + PENDING_BUF_PAD);
    (*s).sym_end = ((*s).lit_bufsize - 1) * 3;
    /* We avoid equality with lit_bufsize*3 because of wraparound at 64K
     * on 16 bit machines and because stored blocks are restricted to
     * 64K-1 bytes.
     */

    (*s).level = level;
    (*s).strategy = strategy;
    (*s).block_open = 0;
    (*s).reproducible = 0;

    deflateReset(strm)
}

#[cfg(not(feature = "zlib_compat"))]
#[unsafe(export_name = SYMBOL!("zng_deflateInit"))]
pub unsafe extern "C" fn deflateInit(strm: *mut z_stream, level: i32) -> i32 {
    deflateInit2(strm, level, Z_DEFLATED, MAX_WBITS, DEF_MEM_LEVEL, Z_DEFAULT_STRATEGY)
}

/* Function used by zlib.h and zlib-ng version 2.0 macros */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflateInit_")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflateInit_")))]
pub unsafe extern "C" fn deflateInit_(
    strm: *mut z_stream,
    level: i32,
    version: *const c_char,
    stream_size: i32,
) -> i32 {
    if CHECK_VER_STSIZE!(version, stream_size) {
        return Z_VERSION_ERROR;
    }
    deflateInit2(strm, level, Z_DEFLATED, MAX_WBITS, DEF_MEM_LEVEL, Z_DEFAULT_STRATEGY)
}

/* Function used by zlib.h and zlib-ng version 2.0 macros */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflateInit2_")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflateInit2_")))]
pub unsafe extern "C" fn deflateInit2_(
    strm: *mut z_stream,
    level: i32,
    method: i32,
    windowBits: i32,
    memLevel: i32,
    strategy: i32,
    version: *const c_char,
    stream_size: i32,
) -> i32 {
    if CHECK_VER_STSIZE!(version, stream_size) {
        return Z_VERSION_ERROR;
    }
    deflateInit2(strm, level, method, windowBits, memLevel, strategy)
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
    if s.is_null() || (*s).alloc_bufs.is_null() || (*s).strm != strm || ((*s).status < INIT_STATE || (*s).status > MAX_STATE) {
        return true;
    }
    false
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflateSetDictionary")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflateSetDictionary")))]
pub unsafe extern "C" fn deflateSetDictionary(
    strm: *mut z_stream,
    mut dictionary: *const u8,
    mut dictLength: u32,
) -> i32 {
    let s: *mut deflate_state;
    let insert_batch: insert_batch_func;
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
    if wrap == 2 || (wrap == 1 && (*s).status != INIT_STATE) || (*s).lookahead != 0 ||
        (wrap == 0 && (*s).strstart as c_long != (*s).block_start as c_long) {
        return Z_STREAM_ERROR;
    }

    insert_batch = (*s).insert_batch;

    /* when using zlib wrappers, compute Adler-32 for provided dictionary */
    if wrap == 1 {
        (*strm).adler = FUNCTABLE_CALL!(adler32)((*strm).adler as u32, dictionary, dictLength as usize) as _;
    }
    DEFLATE_SET_DICTIONARY_HOOK!(strm, dictionary, dictLength); /* hook for IBM Z DFLTCC */
    (*s).wrap = 0;                  /* avoid computing Adler-32 in read_buf */

    let hashless: bool = HASHLESS!((*s).level, (*s).strategy);

    /* if dictionary would fill window, just replace the history */
    if dictLength >= (*s).w_size {
        if wrap == 0 {              /* already empty otherwise */
            if !hashless {
                CLEAR_HASH!(s);
            }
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
    fill_window(s);
    while (*s).lookahead >= STD_MIN_MATCH {
        str = (*s).strstart;
        n = (*s).lookahead - (STD_MIN_MATCH - 1);
        if !hashless {
            insert_batch(s, (*s).window, str, n);
        }
        (*s).strstart = str + n;
        (*s).lookahead = STD_MIN_MATCH - 1;
        fill_window(s);
    }
    (*s).strstart += (*s).lookahead;
    (*s).block_start = (*s).strstart as c_int;
    (*s).insert = (*s).lookahead;
    (*s).lookahead = 0;
    (*s).prev_length = 0;
    (*s).match_available = 0;
    (*strm).next_in = next;
    (*strm).avail_in = avail;
    (*s).wrap = wrap;
    Z_OK
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflateGetDictionary")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflateGetDictionary")))]
pub unsafe extern "C" fn deflateGetDictionary(strm: *mut z_stream, dictionary: *mut u8, dictLength: *mut u32) -> i32 {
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
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflateResetKeep")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflateResetKeep")))]
pub unsafe extern "C" fn deflateResetKeep(strm: *mut z_stream) -> i32 {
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
        (*strm).adler = CRC32_INITIAL_VALUE as _;
    } else {
        (*strm).adler = ADLER32_INITIAL_VALUE as _;
    }
    (*s).last_flush = -2;

    (*s).block_open = 0;
    (*s).gzhead = core::ptr::null_mut(); /* reset the gzip header */

    zng_tr_init(s);

    /* Keep the window and the hash, but drop what was left unfinished */
    (*s).block_start = (*s).strstart as c_int;
    (*s).lookahead = 0;
    (*s).prev_length = 0;
    (*s).match_available = 0;

    DEFLATE_RESET_KEEP_HOOK!(strm); /* hook for IBM Z DFLTCC */

    Z_OK
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflateReset")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflateReset")))]
pub unsafe extern "C" fn deflateReset(strm: *mut z_stream) -> i32 {
    let ret: c_int = deflateResetKeep(strm);
    if ret == Z_OK {
        lm_init((*strm).state as *mut deflate_state);
    }
    ret
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflateSetHeader")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflateSetHeader")))]
pub unsafe extern "C" fn deflateSetHeader(strm: *mut z_stream, head: gz_headerp) -> i32 {
    if deflateStateCheck(strm) || (*((*strm).state as *mut deflate_state)).wrap != 2 {
        return Z_STREAM_ERROR;
    }
    (*((*strm).state as *mut deflate_state)).gzhead = head;
    Z_OK
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflatePending")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflatePending")))]
pub unsafe extern "C" fn deflatePending(strm: *mut z_stream, pending: *mut u32, bits: *mut i32) -> i32 {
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
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflateUsed")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflateUsed")))]
pub unsafe extern "C" fn deflateUsed(strm: *mut z_stream, bits: *mut i32) -> i32 {
    if deflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    if !bits.is_null() {
        *bits = (*((*strm).state as *mut deflate_state)).bi_used;
    }
    Z_OK
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflatePrime")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflatePrime")))]
pub unsafe extern "C" fn deflatePrime(strm: *mut z_stream, mut bits: i32, value: i32) -> i32 {
    let s: *mut deflate_state;
    let mut value64: u64 = value as u64;
    let mut put: i32;

    if deflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    s = (*strm).state as *mut deflate_state;

    /* zng_tr_flush_bits() writes the complete bytes at pending_buf + pending, keep them below the symbol buffer */
    if bits < 0 || bits > BIT_BUF_SIZE as i32 ||
        (*s).sym_buf < (*s).pending_buf.wrapping_add((*s).pending as usize + (((*s).bi_valid + bits) >> 3) as usize) {
        return Z_BUF_ERROR;
    }

    loop {
        put = BIT_BUF_SIZE as c_int - (*s).bi_valid;
        put = MIN!(put, bits);

        if put == BIT_BUF_SIZE as i32 {
            /* The bit buffer is empty and takes all of value, shifting by BIT_BUF_SIZE is undefined */
            (*s).bi_buf = value64;
            value64 = 0;
        } else {
            (*s).bi_buf |= (value64 & ((1u64 << put) - 1)) << (*s).bi_valid;
            value64 >>= put;
        }
        (*s).bi_valid += put;
        zng_tr_flush_bits(s);
        bits -= put;
        if bits == 0 {
            break;
        }
    }
    Z_OK
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflateParams")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflateParams")))]
pub unsafe extern "C" fn deflateParams(strm: *mut z_stream, mut level: i32, strategy: i32) -> i32 {
    let s: *mut deflate_state;
    let func: compress_func;
    #[allow(unused_mut)]
    let mut hook_flush: c_int = Z_NO_FLUSH;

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
    DEFLATE_PARAMS_HOOK!(strm, level, strategy, &mut hook_flush); /* hook for IBM Z DFLTCC */
    func = configuration_table[(*s).level as usize].func;

    if ((strategy != (*s).strategy || func as usize != configuration_table[level as usize].func as usize) && (*s).last_flush != -2)
        || hook_flush != Z_NO_FLUSH {
        /* Flush the last buffer. Use Z_BLOCK mode, unless the hook requests a "stronger" one. */
        let flush: c_int = if RANK!(hook_flush) > RANK!(Z_BLOCK) { hook_flush } else { Z_BLOCK };
        let err: c_int = deflate(strm, flush);
        if err == Z_STREAM_ERROR {
            return err;
        }
        if (*strm).avail_in != 0 || ((*s).strstart as c_int - (*s).block_start) + (*s).lookahead as c_int != 0 || !DEFLATE_DONE!(strm, flush) {
            return Z_BUF_ERROR;
        }
    }

    let hashless: bool = HASHLESS!(level, strategy);
    let was_hashless: bool = HASHLESS!((*s).level, (*s).strategy);

    /* Stale if the hash usage flipped (to/from huffman/rle/stored), the hash
     * function changed at MIN_ROLL_LEVEL, quick at level 1 left prev unmaintained,
     * or a faster strategy left skipped prev slots before switching to deflate_slow. */
    let stale_chain: bool = (hashless != was_hashless) ||
        (level >= MIN_ROLL_LEVEL) != ((*s).level >= MIN_ROLL_LEVEL) ||
        (HAVE_QUICK_STRATEGY && (*s).level == 1 && level != 1) ||
        (func as usize != deflate_slow as *const () as usize && configuration_table[level as usize].func as usize == deflate_slow as *const () as usize);

    /* Rebuild the hash chains when fill_window is called. */
    if stale_chain && !hashless {
        CLEAR_HASH!(s);
        (*s).ins_h = 0;
        (*s).insert = MIN!((*s).strstart, (*s).w_size);
    }

    if (*s).level != level {
        lm_set_level(s, level);
    }
    (*s).strategy = strategy;
    Z_OK
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflateTune")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflateTune")))]
pub unsafe extern "C" fn deflateTune(
    strm: *mut z_stream,
    good_length: i32,
    max_lazy: i32,
    nice_length: i32,
    max_chain: i32,
) -> i32 {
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
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflateBound_z")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflateBound_z")))]
pub unsafe extern "C" fn deflateBound_z(strm: *mut z_stream, sourceLen: z_size_t) -> z_size_t {
    let s: *mut deflate_state;
    let mut complen: z_size_t;
    #[cfg_attr(feature = "no_gzip", allow(unused_mut))]
    let mut wraplen: z_size_t;
    let bound: z_size_t;

    /* conservative upper bound for compressed data */
    complen = sourceLen.wrapping_add(sourceLen.wrapping_add(7) >> 3)
        .wrapping_add(sourceLen.wrapping_add(63) >> 6).wrapping_add(5);
    DEFLATE_BOUND_ADJUST_COMPLEN!(strm, complen, sourceLen); /* hook for IBM Z DFLTCC */

    /* if can't get parameters, return conservative bound plus a wrapper */
    if deflateStateCheck(strm) {
        bound = complen.wrapping_add(GZIP_WRAPLEN as z_size_t);
        return if bound < sourceLen { z_size_t::MAX } else { bound };
    }

    /* compute wrapper length */
    s = (*strm).state as *mut deflate_state;
    match ABS!((*s).wrap) {
        0 => {                              /* raw deflate */
            wraplen = 0;
        }
        1 => {                              /* zlib wrapper */
            wraplen = ZLIB_WRAPLEN as z_size_t + if (*s).strstart != 0 { 4 } else { 0 };
        }
        #[cfg(not(feature = "no_gzip"))]
        2 => {                              /* gzip wrapper */
            wraplen = GZIP_WRAPLEN as z_size_t;
            if !(*s).gzhead.is_null() {     /* user-supplied gzip header */
                let mut str: *mut c_uchar;
                if !(*(*s).gzhead).extra.is_null() {
                    wraplen += (2 as c_uint).wrapping_add((*(*s).gzhead).extra_len) as z_size_t;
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
        _ => Z_UNREACHABLE!(),                              /* for compiler happiness */
    }

    /* if not default parameters, return conservative bound */
    if DEFLATE_NEED_CONSERVATIVE_BOUND!(strm) || /* hook for IBM Z DFLTCC */
        W_BITS!(s) != MAX_WBITS as c_uint || HASH_BITS < 15 {
        if (*s).level == 0 {
            /* upper bound for stored blocks with length 127 (memLevel == 1) --
               ~4% overhead plus a small constant */
            complen = sourceLen.wrapping_add(sourceLen >> 5).wrapping_add(sourceLen >> 7).wrapping_add(sourceLen >> 11).wrapping_add(7);
        }

        bound = complen.wrapping_add(wraplen);
        return if bound < sourceLen { z_size_t::MAX } else { bound };
    }

    #[cfg(not(feature = "no_quick_strategy"))]
    {
        bound = sourceLen                                     /* The source size itself */
            .wrapping_add((sourceLen == 0) as z_size_t)       /* Always at least one byte for any input */
            .wrapping_add((sourceLen < 9) as z_size_t)        /* One extra byte for lengths less than 9 */
            .wrapping_add(DEFLATE_QUICK_OVERHEAD!(sourceLen)) /* Source encoding overhead, padded to next full byte */
            .wrapping_add(DEFLATE_BLOCK_OVERHEAD as z_size_t) /* Deflate block overhead bytes */
            .wrapping_add(wraplen);                           /* none, zlib or gzip wrapper */
    }
    #[cfg(feature = "no_quick_strategy")]
    {
        bound = sourceLen.wrapping_add(sourceLen >> 4).wrapping_add(7).wrapping_add(wraplen);
    }
    if bound < sourceLen { z_size_t::MAX } else { bound }
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflateBound")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflateBound")))]
pub unsafe extern "C" fn deflateBound(strm: *mut z_stream, sourceLen: c_ulong) -> c_ulong {
    let bound: usize = deflateBound_z(strm, sourceLen as z_size_t);
    MIN!(c_ulong::MAX as usize, bound) as c_ulong
}

/* =========================================================================
 * Flush as much pending output as possible. See flush_pending_inline()
 */
pub unsafe fn flush_pending(strm: *mut z_stream) {
    flush_pending_inline(strm);
}

/* ===========================================================================
 * Update the header CRC with the bytes s->pending_buf[beg..s->pending - 1].
 */
macro_rules! HCRC_UPDATE {
    ($strm:expr, $s:expr, $beg:expr) => {
        if (*(*$s).gzhead).hcrc != 0 && (*$s).pending > $beg {
            (*$strm).adler = crc32_small((*$strm).adler as u32, (*$s).pending_buf.add($beg as usize),
                                         ((*$s).pending - $beg) as usize) as _;
        }
    };
}

/* =========================================================================
 * Write zlib/gzip header
 */
unsafe fn deflateHeaders(s: *mut deflate_state, strm: *mut z_stream) -> c_int {
    if (*s).status == INIT_STATE {
        /* zlib header */
        let mut header: c_uint = (Z_DEFLATED as c_uint + ((W_BITS!(s) - 8) << 4)) << 8;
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
        (*strm).adler = ADLER32_INITIAL_VALUE as _;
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
            (*strm).adler = CRC32_INITIAL_VALUE as _;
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
                put_byte!(s, if (*s).level == 9 { 2 } else if (*s).strategy >= Z_HUFFMAN_ONLY || (*s).level < 2 { 4 } else { 0 });
                put_byte!(s, (*(*s).gzhead).os & 0xff);
                if !(*(*s).gzhead).extra.is_null() {
                    put_short(s, (*(*s).gzhead).extra_len as u16);
                }
                if (*(*s).gzhead).hcrc != 0 {
                    (*strm).adler = crc32_small((*strm).adler as u32, (*s).pending_buf, (*s).pending as usize) as _;
                }
                (*s).gzindex = 0;
                (*s).status = EXTRA_STATE;
            }
        }
        if (*s).status == EXTRA_STATE {
            if !(*(*s).gzhead).extra.is_null() {
                let mut beg: u32 = (*s).pending; /* start of bytes to update crc */
                let mut left: u32 = ((*(*s).gzhead).extra_len & 0xffff).wrapping_sub((*s).gzindex);

                while (*s).pending.wrapping_add(left) > (*s).pending_buf_size {
                    let copy: u32 = (*s).pending_buf_size - (*s).pending;
                    copy_nonoverlapping((*(*s).gzhead).extra.add((*s).gzindex as usize),
                                        (*s).pending_buf.add((*s).pending as usize), copy as usize);
                    (*s).pending = (*s).pending_buf_size;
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
                    if (*s).pending == (*s).pending_buf_size {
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
                    if (*s).pending == (*s).pending_buf_size {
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
                if (*s).pending + 2 > (*s).pending_buf_size {
                    flush_pending(strm);
                    if (*s).pending != 0 {
                        (*s).last_flush = -1;
                        return Z_OK;
                    }
                }
                put_short(s, (*strm).adler as u16);
                (*strm).adler = CRC32_INITIAL_VALUE as _;
            }
            (*s).status = BUSY_STATE;

            /* Compression must start with an empty pending buffer */
            flush_pending_inline(strm);
            if (*s).pending != 0 {
                (*s).last_flush = -1;
                return Z_OK;
            }
        }
    }
    -1
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflate")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflate")))]
pub unsafe extern "C" fn deflate(strm: *mut z_stream, flush: i32) -> i32 {
    let old_flush: i32; /* value of flush param for previous deflate call */
    let s: *mut deflate_state;

    if deflateStateCheck(strm) || flush > Z_BLOCK || flush < 0 {
        return Z_STREAM_ERROR;
    }
    s = (*strm).state as *mut deflate_state;

    if (*strm).next_out.is_null() || ((*strm).avail_in != 0 && (*strm).next_in.is_null())
        || ((*s).status == FINISH_STATE && flush != Z_FINISH) {
        ERR_RETURN!(strm, Z_STREAM_ERROR);
    }
    if (*strm).avail_out == 0 {
        ERR_RETURN!(strm, Z_BUF_ERROR);
    }

    old_flush = (*s).last_flush;
    (*s).last_flush = flush;

    /* Flush as much pending output as possible */
    if (*s).pending != 0 {
        flush_pending_inline(strm);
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

    /* Skip headers if raw deflate stream was requested */
    if (*s).status == INIT_STATE && (*s).wrap == 0 {
        (*s).status = BUSY_STATE;
    }

    if (*s).status != BUSY_STATE && (*s).status != FINISH_STATE && (*s).wrap != 0 {
        /* Write the header */
        if deflateHeaders(s, strm) == Z_OK {
            return Z_OK;
        }
    }

    /* Start a new block or continue the current one. */
    if (*strm).avail_in != 0 || (*s).lookahead != 0 ||
        (flush != Z_NO_FLUSH && (*s).status != FINISH_STATE) {
        let mut bstate: block_state = need_more;

        if !DEFLATE_HOOK!(strm, flush, &mut bstate) { /* hook for IBM Z DFLTCC */
            bstate = if (*s).level == 0 {
                deflate_stored(s, flush)
            } else if (*s).strategy == Z_HUFFMAN_ONLY {
                deflate_huff(s, flush)
            } else if (*s).strategy == Z_RLE {
                deflate_rle(s, flush)
            } else {
                (configuration_table[(*s).level as usize].func)(s, flush)
            };
        }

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

    /* Write the trailer */
    if cfg!(not(feature = "no_gzip")) && (*s).wrap == 2 {
        put_uint32(s, (*strm).adler as u32);
        put_uint32(s, (*strm).total_in as u32);
    } else if (*s).wrap == 1 {
        put_uint32_msb(s, (*strm).adler as u32);
    }
    flush_pending_inline(strm);
    /* If avail_out is zero, the application will call deflate again
     * to flush the rest.
     */
    if (*s).wrap > 0 {
        (*s).wrap = -(*s).wrap; /* write the trailer only once! */
    }
    if (*s).pending == 0 {
        Assert!((*s).bi_valid == 0, c"bi_buf not flushed");
        return Z_STREAM_END;
    }
    Z_OK
}

/* ========================================================================= */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflateEnd")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflateEnd")))]
pub unsafe extern "C" fn deflateEnd(strm: *mut z_stream) -> i32 {
    if deflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }

    let status: i32 = (*((*strm).state as *mut deflate_state)).status;

    /* Free allocated buffers */
    free_deflate(strm);

    if status == BUSY_STATE { Z_DATA_ERROR } else { Z_OK }
}

/* =========================================================================
 * Copy the source state to the destination state.
 */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("deflateCopy")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_deflateCopy")))]
pub unsafe extern "C" fn deflateCopy(dest: *mut z_stream, source: *mut z_stream) -> i32 {
    let ds: *mut deflate_state;
    let ss: *mut deflate_state;

    if deflateStateCheck(source) || dest.is_null() {
        return Z_STREAM_ERROR;
    }

    ss = (*source).state as *mut deflate_state;

    copy_nonoverlapping(source as *const c_uchar, dest as *mut c_uchar, size_of::<z_stream>());

    let alloc_bufs: *mut deflate_allocs = alloc_deflate(dest, W_BITS!(ss) as c_int, (*ss).lit_bufsize as c_int);
    if alloc_bufs.is_null() {
        return Z_MEM_ERROR;
    }

    ds = (*alloc_bufs).state;

    (*dest).state = ds as *mut internal_state;
    copy_nonoverlapping(ss as *const c_uchar, ds as *mut c_uchar, size_of::<deflate_state>());
    (*ds).strm = dest;

    (*ds).alloc_bufs = alloc_bufs;
    (*ds).window = (*alloc_bufs).window;
    (*ds).prev = (*alloc_bufs).prev;
    (*ds).head = (*alloc_bufs).head;
    (*ds).pending_buf = (*alloc_bufs).pending_buf;

    if (*ds).window.is_null() || (*ds).prev.is_null() || (*ds).head.is_null() ||
        (*ds).pending_buf.is_null() {
        deflateEnd(dest);
        return Z_MEM_ERROR;
    }

    copy_nonoverlapping((*ss).window, (*ds).window, DEFLATE_ADJUST_WINDOW_SIZE!(W_BUF_SIZE!((*ds).w_size) as usize * size_of::<c_uchar>()));
    copy_nonoverlapping((*ss).prev as *mut c_uchar, (*ds).prev as *mut c_uchar, (*ds).w_size as usize * size_of::<Pos>());
    copy_nonoverlapping((*ss).head as *mut c_uchar, (*ds).head as *mut c_uchar, HASH_SIZE as usize * size_of::<Pos>());
    copy_nonoverlapping((*ss).pending_buf, (*ds).pending_buf, PENDING_BUF_SIZE!((*ds).lit_bufsize));

    (*ds).pending_out = (*ds).pending_buf.offset((*ss).pending_out.offset_from((*ss).pending_buf));
    (*ds).sym_buf = (*ds).pending_buf.add((*ds).lit_bufsize as usize + PENDING_BUF_PAD);

    (*ds).l_desc.dyn_tree = &raw mut (*ds).dyn_ltree as *mut ct_data;
    (*ds).d_desc.dyn_tree = &raw mut (*ds).dyn_dtree as *mut ct_data;
    (*ds).bl_desc.dyn_tree = &raw mut (*ds).bl_tree as *mut ct_data;

    Z_OK
}

/* ===========================================================================
 * Set longest match variables based on level configuration
 */
unsafe fn lm_set_level(s: *mut deflate_state, level: c_int) {
    (*s).max_lazy_match = configuration_table[level as usize].max_lazy as c_uint;
    (*s).good_match = configuration_table[level as usize].good_length as c_uint;
    (*s).nice_match = configuration_table[level as usize].nice_length as c_int;
    (*s).max_chain_length = configuration_table[level as usize].max_chain as c_uint;
    if level >= MIN_ROLL_LEVEL {
        (*s).longest_match = FUNCTABLE_FPTR!(longest_match_slow_roll);
        (*s).insert_batch = insert_roll_batch;
    } else {
        (*s).longest_match = FUNCTABLE_FPTR!(longest_match_slow_knuth);
        if HAVE_QUICK_STRATEGY && level == 1 {
            (*s).insert_batch = insert_knuth_batch_head;
        } else {
            (*s).insert_batch = insert_knuth_batch;
        }
    }
    (*s).level = level;
}

/* ===========================================================================
 * Initialize the "longest match" routines for a new zlib stream
 */
unsafe fn lm_init(s: *mut deflate_state) {
    (*s).window_size = W_BUF_SIZE!((*s).w_size);
    (*s).slide_len = 0;
    (*s).fill_end = 2 * (*s).w_size - MIN_LOOKAHEAD;

    if !HASHLESS!((*s).level, (*s).strategy) {
        CLEAR_HASH!(s);
    }

    /* Set the default configuration parameters:
     */
    lm_set_level(s, (*s).level);

    (*s).strstart = 0;
    (*s).block_start = 0;
    (*s).lookahead = 0;
    (*s).insert = 0;
    (*s).prev_length = 0;
    (*s).match_available = 0;
    (*s).match_start = 0;
    (*s).ins_h = 0;
}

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
pub unsafe fn fill_window(s: *mut deflate_state) {
    let strm: *mut z_stream = (*s).strm;
    let insert_batch: insert_batch_func = (*s).insert_batch;
    let window: *mut c_uchar = (*s).window;
    let mut n: c_uint;
    let mut more: c_uint; /* Amount of free space at the end of the window. */
    let level: c_int = (*s).level;

    Assert!((*s).lookahead < MIN_LOOKAHEAD, c"already enough lookahead");

    loop {
        /* If the window buffer is almost full and there is insufficient lookahead,
         * move the live data down to make room at the end of the buffer.
         */
        /* Advance the data end the way a 2 * w_size buffer slides, so refills land on the same
         * positions. Level 0 does not track fill_end, so after a switch from it strstart can be
         * several windows ahead. */
        while (*s).strstart >= (*s).fill_end {
            (*s).fill_end += (*s).w_size;
        }
        if (*s).fill_end > (*s).window_size - MIN_LOOKAHEAD {
            /* Slide as far as possible while keeping MAX_DIST bytes of history.
             * The slide is a multiple of w_size so prev slots keep their positions. */
            let slide_len: u32 = ((*s).strstart - MAX_DIST!(s)) & !W_MASK!(s);
            /* Keeping a whole window can leave the live data longer than the slide */
            copy(window.add(slide_len as usize), window, ((*s).strstart + (*s).lookahead - slide_len) as usize);
            if (*s).match_start >= slide_len {
                (*s).match_start -= slide_len;
            } else {
                (*s).match_start = 0;
                (*s).prev_length = 0;
            }
            (*s).strstart -= slide_len; /* we now have strstart >= MAX_DIST */

            (*s).block_start -= slide_len as c_int;
            (*s).fill_end -= slide_len;
            if (*s).insert > (*s).strstart {
                (*s).insert = (*s).strstart;
            }
            if !HASHLESS!(level, (*s).strategy) {
                /* deflate_quick reads the chain head but never walks prev, so it
                 * slides head only. */
                (*s).slide_len = slide_len;
                if HAVE_QUICK_STRATEGY && level == 1 {
                    FUNCTABLE_CALL!(slide_hash_head)(s);
                } else {
                    FUNCTABLE_CALL!(slide_hash)(s);
                }
            }
        }
        if (*strm).avail_in == 0 {
            break;
        }

        /* Reads stop where a 2 * w_size buffer would end its data:
         *    strstart <= fill_end - 1 && lookahead <= MIN_LOOKAHEAD - 1 &&
         *    more == fill_end + MIN_LOOKAHEAD - lookahead - strstart
         * => more >= 2
         */
        more = (*s).fill_end + MIN_LOOKAHEAD - (*s).lookahead - (*s).strstart;
        Assert!(more >= 2, c"more < 2");

        n = read_buf(
            strm,
            window.add((*s).strstart as usize + (*s).lookahead as usize),
            more,
        );
        (*s).lookahead += n;

        /* Initialize the hash value now that we have some input: */
        if !HASHLESS!(level, (*s).strategy) && (*s).lookahead + (*s).insert >= STD_MIN_MATCH {
            let str: c_uint = (*s).strstart - (*s).insert;
            if UNLIKELY(level >= MIN_ROLL_LEVEL) {
                (*s).ins_h = update_hash_roll(*window.add(str as usize) as u32, *window.add(str as usize + 1) as u32);
            } else if str >= 1 {
                if HAVE_QUICK_STRATEGY && level == 1 {
                    insert_knuth_head(s, window, str + 2 - STD_MIN_MATCH);
                } else {
                    insert_knuth(s, window, str + 2 - STD_MIN_MATCH);
                }
            }
            let mut count: c_uint = (*s).insert;
            if UNLIKELY((*s).lookahead == 1) {
                count -= 1;
            }
            if count > 0 {
                insert_batch(s, window, str, count);
                (*s).insert -= count;
            }
        }
        /* If the whole input has less than STD_MIN_MATCH bytes, ins_h is garbage,
         * but this is not important since only literal bytes will be emitted.
         */
        if !((*s).lookahead < MIN_LOOKAHEAD && (*strm).avail_in != 0) {
            break;
        }
    }

    /* If the WIN_INIT bytes after the end of the current data have never been
     * written, then zero those bytes in order to avoid memory check reports of
     * the use of uninitialized (or uninitialised as Julian writes) bytes by
     * the longest match routines.  Update the high water mark for the next
     * time through here.  WIN_INIT is set to STD_MAX_MATCH since the longest match
     * routines allow scanning to strstart + STD_MAX_MATCH, ignoring lookahead.
     */
    if (*s).high_water < (*s).window_size {
        let curr: c_uint = (*s).strstart + (*s).lookahead;
        let mut init: c_uint;

        if (*s).high_water < curr {
            /* Previous high water mark below current data -- zero WIN_INIT
             * bytes or up to end of window, whichever is less.
             */
            init = (*s).window_size - curr;
            if init > WIN_INIT {
                init = WIN_INIT;
            }
            write_bytes(window.add(curr as usize), 0, init as usize);
            (*s).high_water = curr + init;
        } else if (*s).high_water < curr + WIN_INIT {
            /* High water mark at or above current data, but below current data
             * plus WIN_INIT -- zero out to current data plus WIN_INIT, or up
             * to end of window, whichever is less.
             */
            init = curr + WIN_INIT - (*s).high_water;
            if init > (*s).window_size - (*s).high_water {
                init = (*s).window_size - (*s).high_water;
            }
            write_bytes(window.add((*s).high_water as usize), 0, init as usize);
            (*s).high_water += init;
        }
    }

    Assert!((*s).strstart <= (*s).fill_end, c"not enough room for search");
}

/* =========================================================================
 * Checks whether buffer size is sufficient and whether this parameter is a duplicate.
 */
#[cfg(not(feature = "zlib_compat"))]
unsafe fn deflateSetParamPre(out: &mut *mut zng_deflate_param_value, min_size: usize, param: *mut zng_deflate_param_value) -> bool {
    /* A NULL buffer is as unusable as a too-small one. */
    let mut buf_error: bool = (*param).buf.is_null() || (*param).size < min_size;

    if !(*out).is_null() {
        (**out).status = Z_BUF_ERROR;
        buf_error = true;
    }
    *out = param;
    buf_error
}

/* ========================================================================= */
#[cfg(not(feature = "zlib_compat"))]
#[unsafe(export_name = SYMBOL!("zng_deflateSetParams"))]
pub unsafe extern "C" fn zng_deflateSetParams(strm: *mut z_stream, params: *mut zng_deflate_param_value, count: usize) -> i32 {
    let s: *mut deflate_state;
    let mut new_level: *mut zng_deflate_param_value = null_mut();
    let mut new_strategy: *mut zng_deflate_param_value = null_mut();
    let mut new_reproducible: *mut zng_deflate_param_value = null_mut();
    let mut param_buf_error: bool;
    let mut version_error: bool = false;
    let mut buf_error: bool = false;
    let mut stream_error: bool = false;

    if count > 0 && params.is_null() {
        return Z_BUF_ERROR;
    }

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
        let ret: c_int = deflateParams(strm, if new_level.is_null() { (*s).level } else { *((*new_level).buf as *mut c_int) },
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
        let val: c_int = *((*new_reproducible).buf as *mut c_int);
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
#[unsafe(export_name = SYMBOL!("zng_deflateGetParams"))]
pub unsafe extern "C" fn zng_deflateGetParams(strm: *mut z_stream, params: *mut zng_deflate_param_value, count: usize) -> i32 {
    let s: *mut deflate_state;
    let mut buf_error: bool = false;
    let mut version_error: bool = false;

    if count > 0 && params.is_null() {
        return Z_BUF_ERROR;
    }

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
        /* Nothing to write to without a usable buffer. */
        let buf_problem: bool = (*param).buf.is_null() || (*param).size < size_of::<c_int>();
        match (*param).param {
            Z_DEFLATE_LEVEL => {
                if buf_problem {
                    (*param).status = Z_BUF_ERROR;
                } else {
                    *((*param).buf as *mut c_int) = (*s).level;
                }
            }
            Z_DEFLATE_STRATEGY => {
                if buf_problem {
                    (*param).status = Z_BUF_ERROR;
                } else {
                    *((*param).buf as *mut c_int) = (*s).strategy;
                }
            }
            Z_DEFLATE_REPRODUCIBLE => {
                if buf_problem {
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
