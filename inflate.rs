/* inflate.rs -- internal inflate state definition
 * Copyright (C) 1995-2019 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

#[cfg(not(feature = "no_gzip"))]
use crate::arch_functions::crc32_small;
use crate::functable::*;
use crate::inflate_p::*;
use crate::inftrees::{codetype::*, *};
use crate::zbuild::z_uintmax_t;
use crate::zutil::*;
use core::ffi::{c_char, c_int, c_long, c_uchar, c_uint, c_ulong, c_void};
use core::mem::{MaybeUninit, offset_of};
use core::ptr::{copy_nonoverlapping, null, null_mut};
use inflate_mode::*;

/* define the no_gzip feature when compiling if you want to disable gzip header and trailer decoding by inflate().
   no_gzip would be used to avoid linking in the crc code when it is not needed.
   For shared libraries, gzip decoding should be left enabled. */

/* Possible inflate modes between inflate() calls */
#[repr(C)]
#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub enum inflate_mode {
    HEAD = 16180, /* i: waiting for magic header */
    FLAGS,      /* i: waiting for method and flags (gzip) */
    TIME,       /* i: waiting for modification time (gzip) */
    OS,         /* i: waiting for extra flags and operating system (gzip) */
    EXLEN,      /* i: waiting for extra length (gzip) */
    EXTRA,      /* i: waiting for extra bytes (gzip) */
    NAME,       /* i: waiting for end of file name (gzip) */
    COMMENT,    /* i: waiting for end of comment (gzip) */
    HCRC,       /* i: waiting for header crc (gzip) */
    DICTID,     /* i: waiting for dictionary check value */
    DICT,       /* waiting for inflateSetDictionary() call */
        TYPE,       /* i: waiting for type bits, including last-flag bit */
        TYPEDO,     /* i: same, but skip check to exit inflate on new block */
        STORED,     /* i: waiting for stored size (length and complement) */
        COPY_,      /* i/o: same as COPY below, but only first time in */
        COPY,       /* i/o: waiting for input or output to copy stored block */
        TABLE,      /* i: waiting for dynamic block table lengths */
        LENLENS,    /* i: waiting for code length code lengths */
        CODELENS,   /* i: waiting for length/lit and distance code lengths */
            LEN_,       /* i: same as LEN below, but only first time in */
            LEN,        /* i: waiting for length/lit/eob code */
            LENEXT,     /* i: waiting for length extra bits */
            DIST,       /* i: waiting for distance code */
            DISTEXT,    /* i: waiting for distance extra bits */
            MATCH,      /* o: waiting for output space to copy string */
            LIT,        /* o: waiting for output space to write literal */
    CHECK,      /* i: waiting for 32-bit check value */
    LENGTH,     /* i: waiting for 32-bit length (gzip) */
    DONE,       /* finished check, done -- remain here until reset */
    BAD,        /* got a data error -- remain here until reset */
    SYNC,       /* looking for synchronization bytes to restart inflate() */
}

/*
    State transitions between above modes -

    (most modes can go to BAD on error -- not shown for clarity)

    Process header:
        HEAD -> (gzip) or (zlib) or (raw)
        (gzip) -> FLAGS -> TIME -> OS -> EXLEN -> EXTRA -> NAME -> COMMENT ->
                  HCRC -> TYPE
        (zlib) -> DICTID or TYPE
        DICTID -> DICT -> TYPE
        (raw) -> TYPEDO
    Read deflate blocks:
            TYPE -> TYPEDO -> STORED or TABLE or LEN_ or CHECK
            STORED -> COPY_ -> COPY -> TYPE
            TABLE -> LENLENS -> CODELENS -> LEN_
            LEN_ -> LEN
    Read deflate codes in fixed or dynamic block:
                LEN -> LENEXT or LIT or TYPE
                LENEXT -> DIST -> DISTEXT -> MATCH -> LEN
                LIT -> LEN
    Process trailer:
        CHECK -> LENGTH -> DONE
 */

/* Struct for memory allocation handling */
#[repr(C)]
pub struct inflate_allocs {
    pub buf_start: *mut c_char,
    pub zfree: free_func,
    pub state: *mut inflate_state,
    pub window: *mut c_uchar,
}

/* What inflate() needs to build and use the tables of a dynamic block */
#[repr(C)]
#[derive(Clone, Copy)]
pub struct inflate_tables {
    pub lens: [u16; 320],       /* temporary storage for code lengths */
    pub work: [u16; 288],       /* work area for code table building */
    pub codes: [code; ENOUGH],  /* space for code tables */
}

/* The tables stay unset until the first dynamic block, since many short streams have none. */
#[repr(C)]
#[derive(Clone, Copy)]
pub struct dynamic_tables {
    set: bool,
    tables: MaybeUninit<inflate_tables>,
}

impl dynamic_tables {
    /* Return the tables, and clear them the first time. */
    pub fn set(&mut self) -> &mut inflate_tables {
        if !self.set {
            self.tables = MaybeUninit::zeroed();
            self.set = true;
        }
        /* Zero is a valid value for all of them */
        unsafe { self.tables.assume_init_mut() }
    }

    /* Return the code tables of the last dynamic block. */
    #[inline]
    pub fn codes(&self) -> &[code] {
        assert!(self.set);
        unsafe { &self.tables.assume_init_ref().codes }
    }
}

/* A code table to decode with */
#[derive(Clone, Copy)]
pub struct code_table<'a> {
    codes: &'a [code],
    mask: usize, /* always less than the number of codes */
}

impl<'a> code_table<'a> {
    pub fn new(codes: &'a [code], bits: c_uint) -> Self {
        let mask: usize = (1 << bits) - 1;
        assert!(mask < codes.len());
        code_table { codes, mask }
    }

    /* Look up the lowest bits of hold. */
    #[inline(always)]
    pub fn first(&self, hold: u64) -> code {
        unsafe { *self.codes.get_unchecked(hold as usize & self.mask) }
    }

    /* Look up an entry of a second level table. */
    #[inline(always)]
    pub fn second(&self, index: usize) -> code {
        self.codes[index]
    }
}

/* Return the tables for length/literal codes and for distance codes. Only the dynamic tables stay borrowed. */
macro_rules! CODE_TABLES {
    ($state:expr) => {
        if $state.fixed {
            (code_table::new(&crate::inffixed_tbl::lenfix, 9), code_table::new(&crate::inffixed_tbl::distfix, 5))
        } else {
            let codes = $state.dynamic.codes();
            (code_table::new(codes, $state.lenbits), code_table::new(&codes[$state.distcode as usize..], $state.distbits))
        }
    };
}
pub(crate) use CODE_TABLES;

/* State maintained between inflate() calls -- approximately 7K bytes, not
   including the allocated sliding window, which is up to 32K bytes. */
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub struct inflate_state {
    pub strm: *mut z_stream,    /* pointer back to this zlib stream */
    pub mode: inflate_mode,     /* current inflate mode */
    pub last: c_int,            /* true if processing last block */
    pub wrap: c_int,            /* bit 0 true for zlib, bit 1 true for gzip,
                                   bit 2 true to validate check value */
    pub havedict: c_int,        /* true if dictionary provided */
    pub flags: c_int,           /* gzip header method and flags, 0 if zlib, or
                                   -1 if raw or no header yet */
    pub was: c_uint,            /* initial length of match, for inflateMark */
    pub check: c_ulong,         /* protected copy of check value */
    pub total: c_ulong,         /* protected copy of output count */
    pub head: gz_headerp,       /* where to save gzip header information */
    pub back: c_int,            /* bits back of last unprocessed length/lit */
    pub wide_len: c_int,        /* length codes allow matches over 34 bytes */

        /* sliding window */
    pub wbits: c_uint,          /* current log base 2 of window size */
    pub wsize: u32,             /* window size or zero if not using window */
    pub wbufsize: u32,          /* real size of the allocated window buffer, including padding */
    pub whave: u32,             /* valid bytes in the window */
    pub wnext: u32,             /* window write index */
    pub window: *mut c_uchar,   /* allocated sliding window, if needed */

        /* bit accumulator */
    pub hold: u64,              /* input bit accumulator */
    pub bits: c_uint,           /* number of bits in hold */
        /* fixed and dynamic code tables */
    pub lenbits: c_uint,        /* index bits for lencode */
    pub fixed: bool,            /* true if decoding with the fixed tables */
    pub distcode: u32,          /* where the table for distance codes starts in codes[] */
    pub distbits: c_uint,       /* index bits for distcode */
        /* for string and stored block copying */
    pub length: u32,            /* literal or length of data to copy */
    pub offset: c_uint,         /* distance back to copy string from */
        /* for table and code decoding */
    pub extra: c_uint,          /* extra bits needed */
        /* dynamic table building */
    pub ncode: c_uint,          /* number of code length code lengths */
    pub nlen: c_uint,           /* number of length code lengths */
    pub ndist: c_uint,          /* number of distance code lengths */
    pub have: u32,              /* number of code lengths in lens[] */
    pub next: usize,            /* next available space in codes[] */

    pub dynamic: dynamic_tables, /* tables of dynamic blocks */

    pub alloc_bufs: *mut inflate_allocs, /* struct for handling memory allocations */
    pub reqbits: c_uint,        /* requested log base 2 of window size */
    pub reqwrap: c_int,         /* requested wrap */

    #[cfg(feature = "inflate_strict")]
    pub dmax: c_uint,           /* zlib header max distance (inflate_strict) */
    #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
    pub sane: c_int,            /* if false, allow invalid distance too far */
    #[cfg(feature = "s390_dfltcc_inflate")]
    pub arch: arch_inflate_state, /* architecture-specific extensions */
    #[cfg(target_pointer_width = "32")]
    pub padding2: [c_int; 8],
}

/* inflate.rs -- zlib decompression
 * Copyright (C) 1995-2026 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[inline]
unsafe fn inf_chksum_cpy(strm: &mut z_stream, state: &mut inflate_state, dst: *mut u8, src: *const u8, copy: u32) {
    if copy == 0 {
        return;
    }
    if cfg!(not(feature = "no_gzip")) && state.flags != 0 {
        state.check = FUNCTABLE_CALL!(crc32_copy)(state.check as u32, dst, src, copy as usize) as c_ulong;
        strm.adler = state.check as _;
    } else {
        state.check = FUNCTABLE_CALL!(adler32_copy)(state.check as u32, dst, src, copy as usize) as c_ulong;
        strm.adler = state.check as _;
    }
}

#[inline]
unsafe fn inf_chksum(strm: &mut z_stream, state: &mut inflate_state, src: *const u8, len: u32) {
    if cfg!(not(feature = "no_gzip")) && state.flags != 0 {
        state.check = FUNCTABLE_CALL!(crc32)(state.check as u32, src, len as usize) as c_ulong;
        strm.adler = state.check as _;
    } else {
        state.check = FUNCTABLE_CALL!(adler32)(state.check as u32, src, len as usize) as c_ulong;
        strm.adler = state.check as _;
    }
}

unsafe fn inflateStateCheck(strm: *mut z_stream) -> bool {
    let state: *mut inflate_state;
    if strm.is_null() || (*strm).zalloc.is_none() || (*strm).zfree.is_none() {
        return true;
    }
    state = (*strm).state as *mut inflate_state;
    if state.is_null() || (*state).alloc_bufs.is_null() || (*state).strm != strm {
        return true;
    }
    /* An overwritten mode may not be one of the enum. */
    let mode = (&raw const (*state).mode as *const c_int).read();
    mode < HEAD as c_int || mode > SYNC as c_int
}

/* Return the stream and its state, or None if the stream is not one that inflateInit2() made.
   IN assertion: strm is NULL or points to a stream that nothing else uses for as long as the references live. */
unsafe fn inflate_parts<'a>(strm: *mut z_stream) -> Option<(&'a mut z_stream, &'a mut inflate_state)> {
    if inflateStateCheck(strm) {
        return None;
    }
    Some((&mut *strm, &mut *((*strm).state as *mut inflate_state)))
}

fn reset_keep(strm: &mut z_stream, state: &mut inflate_state) {
    state.total = 0;
    strm.total_out = 0;
    strm.total_in = 0;
    strm.msg = null();
    strm.data_type = 0;
    if state.wrap != 0 { /* to support ill-conceived Java test suite */
        strm.adler = (state.wrap & 1) as _;
    }
    state.mode = HEAD;
    state.check = ADLER32_INITIAL_VALUE as _;
    state.last = 0;
    state.havedict = 0;
    state.flags = -1;
    state.head = null_mut();
    state.hold = 0;
    state.bits = 0;
    state.next = 0;
    state.distcode = 0;
    state.fixed = false;
    state.back = -1;
    #[cfg(feature = "inflate_strict")]
    {
        state.dmax = 32768;
    }
    #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
    {
        state.sane = 1;
    }
    INFLATE_RESET_KEEP_HOOK!(state); /* hook for IBM Z DFLTCC */
    Tracev!("inflate: reset\n");
}

fn reset(strm: &mut z_stream, state: &mut inflate_state) {
    state.wbits = state.reqbits;
    state.wrap = state.reqwrap;
    state.wsize = 0;
    state.whave = 0;
    state.wnext = 0;
    reset_keep(strm, state)
}

fn reset2(strm: &mut z_stream, state: &mut inflate_state, mut windowBits: i32) -> i32 {
    let wrap: c_int;

    /* extract wrap request from windowBits parameter */
    if windowBits < 0 {
        wrap = 0;
        if windowBits < -MAX_WBITS {
            return Z_STREAM_ERROR;
        }
        windowBits = -windowBits;
    } else {
        wrap = (windowBits >> 4) + 5;
        #[cfg(not(feature = "no_gzip"))]
        if windowBits < 48 {
            windowBits &= MAX_WBITS;
        }
    }

    /* set number of window bits */
    if windowBits != 0 && (windowBits < MIN_WBITS || windowBits > MAX_WBITS) {
        return Z_STREAM_ERROR;
    }

    /* update state and reset the rest of it */
    state.wrap = wrap;
    state.reqwrap = state.wrap;
    state.wbits = windowBits as c_uint;
    state.reqbits = state.wbits;
    reset(strm, state);
    Z_OK
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateResetKeep")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateResetKeep")))]
pub unsafe extern "C" fn inflateResetKeep(strm: *mut z_stream) -> i32 {
    let Some((strm, state)) = inflate_parts(strm) else {
        return Z_STREAM_ERROR;
    };
    reset_keep(strm, state);
    Z_OK
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateReset")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateReset")))]
pub unsafe extern "C" fn inflateReset(strm: *mut z_stream) -> i32 {
    let Some((strm, state)) = inflate_parts(strm) else {
        return Z_STREAM_ERROR;
    };
    reset(strm, state);
    Z_OK
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateReset2")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateReset2")))]
pub unsafe extern "C" fn inflateReset2(strm: *mut z_stream, windowBits: i32) -> i32 {
    let Some((strm, state)) = inflate_parts(strm) else {
        return Z_STREAM_ERROR;
    };
    reset2(strm, state, windowBits)
}

#[cfg(feature = "inf_alloc_debug")]
macro_rules! LOGSZP {
    ($name:expr, $size:expr, $loc:expr, $pad:expr) => {
        eprintln!("{} is {} bytes, offset {}, padded {}", $name, $size, $loc, $pad)
    };
}
#[cfg(not(feature = "inf_alloc_debug"))]
macro_rules! LOGSZP {
    ($name:expr, $size:expr, $loc:expr, $pad:expr) => {};
}

/* ===========================================================================
 * Allocate a big buffer and divide it up into the various buffers inflate needs.
 * Handles alignment of allocated buffer and alignment of individual buffers.
 */
pub unsafe fn alloc_inflate(strm: *mut z_stream) -> *mut inflate_allocs {
    let mut curr_size: usize = 0;

    /* Define sizes */
    let window_size: usize = INFLATE_ADJUST_WINDOW_SIZE!((1 << MAX_WBITS) + 64); /* 64B padding for chunksize */
    let state_size: usize = size_of::<inflate_state>();
    let alloc_size: usize = size_of::<inflate_allocs>();

    /* Calculate relative buffer positions and paddings */
    LOGSZP!("window", window_size, PAD_WINDOW!(curr_size), PADSZ!(curr_size, WINDOW_PAD_SIZE));
    let window_pos: usize = PAD_WINDOW!(curr_size);
    curr_size = window_pos + window_size;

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
    let alloc_bufs = buff.add(alloc_pos) as *mut inflate_allocs;
    (*alloc_bufs).buf_start = original_buf;
    (*alloc_bufs).zfree = (*strm).zfree;

    (*alloc_bufs).window = HINT_ALIGNED_WINDOW!(buff.add(window_pos)) as *mut c_uchar;
    (*alloc_bufs).state = HINT_ALIGNED_64!(buff.add(state_pos)) as *mut inflate_state;

    /* Zero is a valid value for everything in the state but the mode. The dynamic tables stay unset. */
    let state: *mut inflate_state = (*alloc_bufs).state;
    let tables: usize = offset_of!(inflate_state, dynamic) + offset_of!(dynamic_tables, tables);
    let rest: usize = tables + size_of::<inflate_tables>();
    (state as *mut u8).write_bytes(0, tables);
    (state as *mut u8).add(rest).write_bytes(0, state_size - rest);
    (*state).mode = HEAD;
    (*state).alloc_bufs = alloc_bufs;

    alloc_bufs
}

/* ===========================================================================
 * Free all allocated inflate buffers
 */
pub unsafe fn free_inflate(strm: *mut z_stream) {
    let state = (*strm).state as *mut inflate_state;

    if !(*state).alloc_bufs.is_null() {
        let alloc_bufs: *mut inflate_allocs = (*state).alloc_bufs;
        (*alloc_bufs).zfree.unwrap()((*strm).opaque, (*alloc_bufs).buf_start as *mut c_void);
        (*strm).state = null_mut();
    }
}

/* ===========================================================================
 * Initialize inflate state and buffers.
 * This function is hidden in ZLIB_COMPAT builds.
 */
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateInit2")))]
pub unsafe extern "C" fn inflateInit2(strm: *mut z_stream, windowBits: i32) -> i32 {
    /* Initialize functable */
    FUNCTABLE_INIT!();

    if strm.is_null() {
        return Z_STREAM_ERROR;
    }
    (*strm).msg = null(); /* in case we return an error */
    if (*strm).zalloc.is_none() {
        (*strm).zalloc = Some(zcalloc);
        (*strm).opaque = null_mut();
    }
    if (*strm).zfree.is_none() {
        (*strm).zfree = Some(zcfree);
    }

    let alloc_bufs: *mut inflate_allocs = alloc_inflate(strm);
    if alloc_bufs.is_null() {
        return Z_MEM_ERROR;
    }

    let state: &mut inflate_state = &mut *(*alloc_bufs).state;
    state.window = (*alloc_bufs).window;
    state.wbufsize = INFLATE_ADJUST_WINDOW_SIZE!((1 << MAX_WBITS) + 64);
    Tracev!("inflate: allocated\n");

    (*strm).state = (*alloc_bufs).state as *mut internal_state;
    state.strm = strm;
    let ret: i32 = reset2(&mut *strm, state, windowBits);
    if ret != Z_OK {
        free_inflate(strm);
    }
    ret
}

#[cfg(not(feature = "zlib_compat"))]
#[unsafe(export_name = SYMBOL!("zng_inflateInit"))]
pub unsafe extern "C" fn inflateInit(strm: *mut z_stream) -> i32 {
    inflateInit2(strm, DEF_WBITS)
}

/* Function used by zlib.h and zlib-ng version 2.0 macros */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateInit_")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateInit_")))]
pub unsafe extern "C" fn inflateInit_(strm: *mut z_stream, version: *const c_char, stream_size: i32) -> i32 {
    if CHECK_VER_STSIZE!(version, stream_size) {
        return Z_VERSION_ERROR;
    }
    inflateInit2(strm, DEF_WBITS)
}

/* Function used by zlib.h and zlib-ng version 2.0 macros */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateInit2_")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateInit2_")))]
pub unsafe extern "C" fn inflateInit2_(
    strm: *mut z_stream,
    windowBits: i32,
    version: *const c_char,
    stream_size: i32,
) -> i32 {
    if CHECK_VER_STSIZE!(version, stream_size) {
        return Z_VERSION_ERROR;
    }
    inflateInit2(strm, windowBits)
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflatePrime")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflatePrime")))]
pub unsafe extern "C" fn inflatePrime(strm: *mut z_stream, bits: i32, mut value: i32) -> i32 {

    let Some((strm, state)) = inflate_parts(strm) else {
        return Z_STREAM_ERROR;
    };
    if bits == 0 {
        return Z_OK;
    }
    INFLATE_PRIME_HOOK!(state, bits, value); /* hook for IBM Z DFLTCC */
    if bits < 0 {
        state.hold = 0;
        state.bits = 0;
        return Z_OK;
    }
    if bits > 16 || state.bits + bits as c_uint > 32 {
        return Z_STREAM_ERROR;
    }
    value &= ((1 as c_long) << bits) as c_int - 1;
    state.hold = state.hold.wrapping_add((value as u64).wrapping_shl(state.bits));
    state.bits += bits as c_uint;
    Z_OK
}

/*
   Return state with length and distance decoding tables and index sizes set to
   fixed code decoding.  This returns fixed tables from inffixed_tbl.rs.
 */

pub fn fixedtables(state: &mut inflate_state) {
    state.wide_len = 1;
    state.fixed = true;
    state.lenbits = 9;
    state.distbits = 5;
}

/*
   Update the window with the last wsize (normally 32K) bytes written before
   returning.  If window does not exist yet, create it.  This is only called
   when a window is already in use, or when output has been written during this
   inflate call, but the end of the deflate stream has not been reached yet.
   It is also called to create a window for dictionary data when a dictionary
   is loaded.

   Providing output buffers larger than 32K to inflate() should provide a speed
   advantage, since only the last 32K of output is copied to the sliding window
   upon return from inflate(), and since all distances after the first 32K of
   output will fall in the output data, making match copies simpler and faster.
   The advantage may be dependent on the size of the processor's data caches.
 */
unsafe fn updatewindow(strm: &mut z_stream, state: &mut inflate_state, end: *const u8, mut len: u32, cksum: i32) {
    let mut dist: u32;


    /* if window not in use yet, initialize */
    if state.wsize == 0 {
        state.wsize = 1 << state.wbits;
    }

    /* len state->wsize or less output bytes into the circular window */
    if len >= state.wsize {
        /* Only do this if the caller specifies to checksum bytes AND the platform requires
         * it (s/390 being the primary exception to this) */
        if INFLATE_NEED_CHECKSUM!(state) && cksum != 0 {
            /* We have to split the checksum over non-copied and copied bytes */
            if len > state.wsize {
                inf_chksum(strm, state, end.sub(len as usize), len - state.wsize);
            }
            inf_chksum_cpy(strm, state, state.window, end.sub(state.wsize as usize), state.wsize);
        } else {
            copy_nonoverlapping(end.sub(state.wsize as usize), state.window, state.wsize as usize);
        }

        state.wnext = 0;
        state.whave = state.wsize;
    } else {
        dist = state.wsize - state.wnext;
        /* Only do this if the caller specifies to checksum bytes AND the platform requires
         * We need to maintain the correct order here for the checksum */
        dist = MIN!(dist, len);
        if INFLATE_NEED_CHECKSUM!(state) && cksum != 0 {
            inf_chksum_cpy(strm, state, state.window.add(state.wnext as usize), end.wrapping_sub(len as usize), dist);
        } else {
            copy_nonoverlapping(end.wrapping_sub(len as usize), state.window.add(state.wnext as usize), dist as usize);
        }
        len -= dist;
        if len != 0 {
            if INFLATE_NEED_CHECKSUM!(state) && cksum != 0 {
                inf_chksum_cpy(strm, state, state.window, end.sub(len as usize), len);
            } else {
                copy_nonoverlapping(end.sub(len as usize), state.window, len as usize);
            }

            state.wnext = len;
            state.whave = state.wsize;
        } else {
            state.wnext += dist;
            if state.wnext == state.wsize {
                state.wnext = 0;
            }
            if state.whave < state.wsize {
                state.whave += dist;
            }
        }
    }
}

/*
   inflate() uses a state machine to process as much input data and generate as
   much output data as possible before returning.  The state machine is
   structured roughly as follows:

    for (;;) switch (state) {
    ...
    case STATEn:
        if (not enough input data or output space to make progress)
            return;
        ... make progress ...
        state = STATEm;
        break;
    ...
    }

   so when inflate() is called again, the same case is attempted again, and
   if the appropriate resources are provided, the machine proceeds to the
   next state.  The NEEDBITS() macro is usually the way the state evaluates
   whether it can proceed or should return.  NEEDBITS() does the return if
   the requested bits are not available.  The typical use of the BITS macros
   is:

        NEEDBITS(n);
        ... do something with BITS(n) ...
        DROPBITS(n);

   where NEEDBITS(n) either returns from inflate() if there isn't enough
   input left to load n bits into the accumulator, or it continues.  BITS(n)
   gives the low n bits in the accumulator.  When done, DROPBITS(n) drops
   the low n bits off the accumulator.  INITBITS() clears the accumulator
   and sets the number of available bits to zero.  BYTEBITS() discards just
   enough bits to put the accumulator on a byte boundary.  After BYTEBITS()
   and a NEEDBITS(8), then BITS(8) would return the next byte in the stream.

   NEEDBITS(n) uses PULLBYTE() to get an available byte of input, or to return
   if there is no input available.  The decoding of variable length codes uses
   PULLBYTE() directly in order to pull just enough bytes to decode the next
   code, and no more.

   Some states loop until they get enough input, making sure that enough
   state information is maintained to continue the loop where it left off
   if NEEDBITS() returns in the loop.  For example, want, need, and keep
   would all have to actually be part of the saved state in case NEEDBITS()
   returns:

    case STATEw:
        while (want < need) {
            NEEDBITS(n);
            keep[want++] = BITS(n);
            DROPBITS(n);
        }
        state = STATEx;
    case STATEx:

   As shown above, if the next state is also the next case, then the break
   is omitted.

   A state may also return if there is not enough output space available to
   complete that state.  Those states are copying stored data, writing a
   literal byte, and copying a matching string.

   When returning, a "goto inf_leave" is used to update the total counters,
   update the check value, and determine whether any progress has been made
   during that inflate() call in order to return the proper return code.
   Progress is defined as a change in either strm->avail_in or strm->avail_out.
   When there is a window, goto inf_leave will update the window with the last
   output written.  If a goto inf_leave occurs in the middle of decompression
   and there is no window currently, goto inf_leave will create one and copy
   output to the window for the next call of inflate().

   In this implementation, the flush parameter of inflate() only affects the
   return code (per zlib.rs).  inflate() always writes as much as possible to
   strm->next_out, given the space available and the provided input--the effect
   documented in zlib.rs of Z_SYNC_FLUSH.  Furthermore, inflate() always defers
   the allocation of and copying into a sliding window until necessary, which
   provides the effect documented in zlib.rs for Z_FINISH when the entire input
   stream available.  So the only thing the flush parameter actually does is:
   when flush is set to Z_FINISH, inflate() cannot return Z_OK.  Instead it
   will return Z_BUF_ERROR if it has not reached the end of the stream.
 */

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflate")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflate")))]
pub unsafe extern "C" fn inflate(strm: *mut z_stream, flush: i32) -> i32 {
    let Some((strm, state)) = inflate_parts(strm) else {
        return Z_STREAM_ERROR;
    };
    if strm.next_out.is_null() || (strm.next_in.is_null() && strm.avail_in != 0) {
        return Z_STREAM_ERROR;
    }
    inflate_stream(strm, state, flush)
}

unsafe fn inflate_stream(strm: &mut z_stream, state: &mut inflate_state, flush: i32) -> i32 {
    let mut next: *const c_uchar; /* next input */
    let mut put: *mut c_uchar;  /* next output */
    let mut from: *mut c_uchar; /* where to copy match bytes from */
    let mut have: c_uint;       /* available input */
    let mut left: c_uint;       /* available output */
    let mut hold: u64;          /* bit buffer */
    let mut bits: bits_t;       /* bits in bit buffer */
    let mut r#in: u32;          /* save starting available input */
    let mut out: u32;           /* save starting available output */
    let mut copy: c_uint;       /* number of stored or match bytes to copy */
    let mut here: code;         /* current decoding table entry */
    let mut last: code;         /* parent table entry */
    let mut len: c_uint;        /* length to copy for repeats, bits to drop */
    let mut code_bits: c_uint;  /* bits in current/parent code */
    let mut ret: i32;           /* return code */
    static order: [u16; 19] = /* permutation of code lengths */
        [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

    state_macros!(strm, state, next, put, have, left, hold, bits);
    bit_macros!($, hold, bits);

    if state.mode == TYPE {
        state.mode = TYPEDO; /* skip check */
    }
    LOAD!();
    r#in = have;
    out = left;
    ret = Z_OK;
    'inf_leave: loop {
        /* Get a byte of input into the bit accumulator, or return from inflate() if there is no input available. */
        macro_rules! PULLBYTE {
            () => {
                if have == 0 {
                    break 'inf_leave;
                }
                have -= 1;
                hold += (*next as u64) << bits;
                next = next.add(1);
                bits += 8;
            };
        }

        match state.mode {
            HEAD => {
                if state.wrap == 0 {
                    state.mode = TYPEDO;
                    continue;
                }
                NEEDBITS!(16);
                #[cfg(not(feature = "no_gzip"))]
                {
                    if state.wrap & 2 != 0 && hold == 0x8b1f { /* gzip header */
                        if state.wbits == 0 {
                            state.wbits = MAX_WBITS as c_uint;
                        }
                        state.check = CRC32_INITIAL_VALUE as c_ulong;
                        CRC2!(state.check, hold);
                        INITBITS!();
                        state.mode = FLAGS;
                        continue;
                    }
                if !state.head.is_null() {
                    (*state.head).done = -1;
                }
                }
                if (cfg!(not(feature = "no_gzip")) && state.wrap & 1 == 0) || /* check if zlib header allowed */
                    ((BITS!(8) << 8) + (hold >> 8)) % 31 != 0 {
                    SET_BAD!(state, strm, c"incorrect header check");
                    continue;
                }
                if BITS!(4) != Z_DEFLATED as u64 {
                    SET_BAD!(state, strm, c"unknown compression method");
                    continue;
                }
                DROPBITS!(4);
                len = BITS!(4) as c_uint + 8;
                /* Reject before storing, so a bad CINFO cannot stick in wbits. */
                if len > MAX_WBITS as c_uint || (state.wbits != 0 && len > state.wbits) {
                    SET_BAD!(state, strm, c"invalid window size");
                    continue;
                }
                if state.wbits == 0 {
                    state.wbits = len;
                }
                #[cfg(feature = "inflate_strict")]
                {
                    state.dmax = 1 << len;
                }
                state.flags = 0; /* indicate zlib header */
                Tracev!("inflate:   zlib header ok\n");
                state.check = ADLER32_INITIAL_VALUE as c_ulong;
                strm.adler = state.check as _;
                state.mode = if hold & 0x200 != 0 { DICTID } else { TYPE };
                INITBITS!();
            }

            #[cfg(not(feature = "no_gzip"))]
            FLAGS => {
                NEEDBITS!(16);
                state.flags = hold as c_int;
                if (state.flags & 0xff) != Z_DEFLATED {
                    SET_BAD!(state, strm, c"unknown compression method");
                    continue;
                }
                if state.flags & 0xe000 != 0 {
                    SET_BAD!(state, strm, c"unknown header flags set");
                    continue;
                }
                if !state.head.is_null() {
                    (*state.head).text = ((hold >> 8) & 1) as c_int;
                }
                if state.flags & 0x0200 != 0 && state.wrap & 4 != 0 {
                    CRC2!(state.check, hold);
                }
                INITBITS!();
                state.mode = TIME;
            }

            #[cfg(not(feature = "no_gzip"))]
            TIME => {
                NEEDBITS!(32);
                if !state.head.is_null() {
                    (*state.head).time = hold as c_uint as c_ulong;
                }
                if state.flags & 0x0200 != 0 && state.wrap & 4 != 0 {
                    CRC4!(state.check, hold);
                }
                INITBITS!();
                state.mode = OS;
            }

            #[cfg(not(feature = "no_gzip"))]
            OS => {
                NEEDBITS!(16);
                if !state.head.is_null() {
                    (*state.head).xflags = (hold & 0xff) as c_int;
                    (*state.head).os = (hold >> 8) as c_int;
                }
                if state.flags & 0x0200 != 0 && state.wrap & 4 != 0 {
                    CRC2!(state.check, hold);
                }
                INITBITS!();
                state.mode = EXLEN;
            }

            #[cfg(not(feature = "no_gzip"))]
            EXLEN => {
                if state.flags & 0x0400 != 0 {
                    NEEDBITS!(16);
                    state.length = hold as u16 as u32;
                    if !state.head.is_null() {
                        (*state.head).extra_len = hold as u16 as c_uint;
                    }
                    if state.flags & 0x0200 != 0 && state.wrap & 4 != 0 {
                        CRC2!(state.check, hold);
                    }
                    INITBITS!();
                } else if !state.head.is_null() {
                    (*state.head).extra = null_mut();
                }
                state.mode = EXTRA;
            }

            #[cfg(not(feature = "no_gzip"))]
            EXTRA => {
                if state.flags & 0x0400 != 0 {
                    copy = state.length;
                    if copy > have {
                        copy = have;
                    }
                    if copy != 0 {
                        if !state.head.is_null() && !(*state.head).extra.is_null() {
                            let extra_max = (*state.head).extra_max;
                            len = (*state.head).extra_len - state.length;
                            if len < extra_max {
                                copy_nonoverlapping(next, (*state.head).extra.add(len as usize), (if len + copy > extra_max { extra_max - len } else { copy }) as usize);
                            }
                        }
                        if state.flags & 0x0200 != 0 && state.wrap & 4 != 0 {
                            state.check = crc32_small(state.check as u32, next, copy as usize) as c_ulong;
                        }
                        have -= copy;
                        next = next.add(copy as usize);
                        state.length -= copy;
                    }
                    if state.length != 0 {
                        break 'inf_leave;
                    }
                }
                state.length = 0;
                state.mode = NAME;
            }

            #[cfg(not(feature = "no_gzip"))]
            NAME => {
                if state.flags & 0x0800 != 0 {
                    if have == 0 {
                        break 'inf_leave;
                    }
                    copy = 0;
                    loop {
                        len = *next.add(copy as usize) as c_uint;
                        copy += 1;
                        if !state.head.is_null() &&
                            !(*state.head).name.is_null() &&
                            state.length < (*state.head).name_max {
                            *(*state.head).name.add(state.length as usize) = len as c_uchar;
                            state.length += 1;
                        }
                        if !(len != 0 && copy < have) {
                            break;
                        }
                    }
                    if state.flags & 0x0200 != 0 && state.wrap & 4 != 0 {
                        state.check = crc32_small(state.check as u32, next, copy as usize) as c_ulong;
                    }
                    have -= copy;
                    next = next.add(copy as usize);
                    if len != 0 {
                        break 'inf_leave;
                    }
                } else if !state.head.is_null() {
                    (*state.head).name = null_mut();
                }
                state.length = 0;
                state.mode = COMMENT;
            }

            #[cfg(not(feature = "no_gzip"))]
            COMMENT => {
                if state.flags & 0x1000 != 0 {
                    if have == 0 {
                        break 'inf_leave;
                    }
                    copy = 0;
                    loop {
                        len = *next.add(copy as usize) as c_uint;
                        copy += 1;
                        if !state.head.is_null() &&
                            !(*state.head).comment.is_null() &&
                            state.length < (*state.head).comm_max {
                            *(*state.head).comment.add(state.length as usize) = len as c_uchar;
                            state.length += 1;
                        }
                        if !(len != 0 && copy < have) {
                            break;
                        }
                    }
                    if state.flags & 0x0200 != 0 && state.wrap & 4 != 0 {
                        state.check = crc32_small(state.check as u32, next, copy as usize) as c_ulong;
                    }
                    have -= copy;
                    next = next.add(copy as usize);
                    if len != 0 {
                        break 'inf_leave;
                    }
                } else if !state.head.is_null() {
                    (*state.head).comment = null_mut();
                }
                state.mode = HCRC;
            }

            #[cfg(not(feature = "no_gzip"))]
            HCRC => {
                if state.flags & 0x0200 != 0 {
                    NEEDBITS!(16);
                    if state.wrap & 4 != 0 && hold as c_ulong != (state.check & 0xffff) {
                        SET_BAD!(state, strm, c"header crc mismatch");
                        continue;
                    }
                    INITBITS!();
                }
                if !state.head.is_null() {
                    (*state.head).hcrc = (state.flags >> 9) & 1;
                    (*state.head).done = 1;
                }
                /* compute crc32 checksum if not in raw mode */
                if state.wrap & 4 != 0 && state.flags != 0 {
                    state.check = CRC32_INITIAL_VALUE as c_ulong;
                    strm.adler = state.check as _;
                }
                state.mode = TYPE;
            }
            DICTID => {
                NEEDBITS!(32);
                state.check = ZSWAP32!(hold as u32) as c_ulong;
                strm.adler = state.check as _;
                INITBITS!();
                state.mode = DICT;
            }

            DICT => {
                if state.havedict == 0 {
                    RESTORE!();
                    strm.total_in = (strm.total_in as u64 + (r#in - strm.avail_in) as u64) as _;
                    return Z_NEED_DICT;
                }
                state.check = ADLER32_INITIAL_VALUE as c_ulong;
                strm.adler = state.check as _;
                state.mode = TYPE;
            }

            TYPE | TYPEDO => {
                if state.mode == TYPE && (flush == Z_BLOCK || flush == Z_TREES) {
                    break 'inf_leave;
                }
                /* determine and dispatch block type */
                INFLATE_TYPEDO_HOOK!('inf_leave, strm, state, flush, ret); /* hook for IBM Z DFLTCC */
                if state.last != 0 {
                    BYTEBITS!();
                    state.mode = CHECK;
                    continue;
                }
                NEEDBITS!(3);
                state.last = BITS!(1) as c_int;
                DROPBITS!(1);
                match BITS!(2) {
                    0 => { /* stored block */
                        Tracev!("inflate:     stored block{}\n", if state.last != 0 { " (last)" } else { "" });
                        state.mode = STORED;
                    }
                    1 => { /* fixed block */
                        fixedtables(state);
                        Tracev!("inflate:     fixed codes block{}\n", if state.last != 0 { " (last)" } else { "" });
                        state.mode = LEN_; /* decode codes */
                        if flush == Z_TREES {
                            DROPBITS!(2);
                            break 'inf_leave;
                        }
                    }
                    2 => { /* dynamic block */
                        Tracev!("inflate:     dynamic codes block{}\n", if state.last != 0 { " (last)" } else { "" });
                        state.mode = TABLE;
                    }
                    _ => {
                        SET_BAD!(state, strm, c"invalid block type");
                    }
                }
                DROPBITS!(2);
            }

            STORED => {
                /* get and verify stored block length */
                BYTEBITS!(); /* go to byte boundary */
                NEEDBITS!(32);
                if (hold & 0xffff) != ((hold >> 16) ^ 0xffff) {
                    SET_BAD!(state, strm, c"invalid stored block lengths");
                    continue;
                }
                state.length = hold as u16 as u32;
                Tracev!("inflate:       stored length {}\n", state.length);
                INITBITS!();
                state.mode = COPY_;
                if flush == Z_TREES {
                    break 'inf_leave;
                }
            }

            COPY_ => {
                state.mode = COPY;
            }

            COPY => {
                /* copy stored block from input to output */
                copy = state.length;
                if copy != 0 {
                    copy = MIN!(copy, have);
                    copy = MIN!(copy, left);
                    if copy == 0 {
                        break 'inf_leave;
                    }
                    copy_nonoverlapping(next, put, copy as usize);
                    have -= copy;
                    next = next.add(copy as usize);
                    left -= copy;
                    put = put.add(copy as usize);
                    state.length -= copy;
                    continue;
                }
                Tracev!("inflate:       stored end\n");
                state.mode = TYPE;
            }

            TABLE => {
                /* get dynamic table entries descriptor */
                NEEDBITS!(14);
                state.nlen = BITS!(5) as c_uint + 257;
                DROPBITS!(5);
                state.ndist = BITS!(5) as c_uint + 1;
                DROPBITS!(5);
                state.ncode = BITS!(4) as c_uint + 4;
                DROPBITS!(4);
                if cfg!(not(feature = "pkzip_bug_workaround")) && (state.nlen > 286 || state.ndist > 30) {
                    SET_BAD!(state, strm, c"too many length or distance symbols");
                    continue;
                }
                Tracev!("inflate:       table sizes ok\n");
                state.have = 0;
                state.mode = LENLENS;
            }

            LENLENS => {
                /* get code length code lengths (not a typo) */
                let tables: &mut inflate_tables = state.dynamic.set();
                while state.have < state.ncode {
                    NEEDBITS!(3);
                    tables.lens[order[state.have as usize] as usize] = BITS!(3) as u16;
                    state.have += 1;
                    DROPBITS!(3);
                }
                while state.have < 19 {
                    tables.lens[order[state.have as usize] as usize] = 0;
                    state.have += 1;
                }
                state.next = 0;
                state.fixed = false;
                state.lenbits = 7;
                ret = zng_inflate_table(CODES, &tables.lens[..19], &mut tables.codes, &mut state.next, &mut state.lenbits, &mut tables.work);
                if ret != 0 {
                    SET_BAD!(state, strm, c"invalid code lengths set");
                    continue;
                }
                Tracev!("inflate:       code lengths ok\n");
                state.have = 0;
                state.mode = CODELENS;
            }

            CODELENS => {
                /* get length and distance code code lengths */
                let tables: &mut inflate_tables = state.dynamic.set();
                while state.have < state.nlen + state.ndist {
                    loop {
                        here = tables.codes[BITS!(state.lenbits) as usize];
                        if here.bits as bits_t <= bits {
                            break;
                        }
                        PULLBYTE!();
                    }
                    if here.val < 16 {
                        DROPBITS!(here.bits);
                        tables.lens[state.have as usize] = here.val;
                        state.have += 1;
                    } else {
                        if here.val == 16 {
                            NEEDBITS!(here.bits + 2);
                            DROPBITS!(here.bits);
                            if state.have == 0 {
                                SET_BAD!(state, strm, c"invalid bit length repeat");
                                break;
                            }
                            len = tables.lens[state.have as usize - 1] as c_uint;
                            copy = 3 + BITS!(2) as c_uint;
                            DROPBITS!(2);
                        } else if here.val == 17 {
                            NEEDBITS!(here.bits + 3);
                            DROPBITS!(here.bits);
                            len = 0;
                            copy = 3 + BITS!(3) as c_uint;
                            DROPBITS!(3);
                        } else {
                            NEEDBITS!(here.bits + 7);
                            DROPBITS!(here.bits);
                            len = 0;
                            copy = 11 + BITS!(7) as c_uint;
                            DROPBITS!(7);
                        }
                        if state.have + copy > state.nlen + state.ndist {
                            SET_BAD!(state, strm, c"invalid bit length repeat");
                            break;
                        }
                        while copy != 0 {
                            copy -= 1;
                            tables.lens[state.have as usize] = len as u16;
                            state.have += 1;
                        }
                    }
                }

                /* handle error breaks in while */
                if state.mode == BAD {
                    continue;
                }

                /* check for end-of-block code (better have one) */
                if tables.lens[256] == 0 {
                    SET_BAD!(state, strm, c"invalid code -- missing end-of-block");
                    continue;
                }

                /* build code tables -- note: do not change the lenbits or distbits
                   values here (MAX_LEN_ROOT_BITS and 9) without reading the comments
                   in inftrees.rs concerning the ENOUGH constants, which depend on
                   those values, and the refill comments in inffast_tpl.rs, which
                   depend on lenbits never exceeding MAX_LEN_ROOT_BITS */
                state.next = 0;
                state.lenbits = MAX_LEN_ROOT_BITS;
                let (lens, dists) = tables.lens.split_at(state.nlen as usize);
                ret = zng_inflate_table(LENS, lens, &mut tables.codes, &mut state.next, &mut state.lenbits, &mut tables.work);
                if ret != 0 {
                    SET_BAD!(state, strm, c"invalid literal/lengths set");
                    continue;
                }
                /* A code for any length symbol above 272 allows matches over 34 bytes,
                   which the fast loop copies with the wide copy. */
                state.wide_len = 0;
                for sym in 273..state.nlen {
                    if lens[sym as usize] != 0 {
                        state.wide_len = 1;
                        break;
                    }
                }
                state.distcode = state.next as u32;
                state.distbits = 9;
                ret = zng_inflate_table(DISTS, &dists[..state.ndist as usize], &mut tables.codes, &mut state.next, &mut state.distbits, &mut tables.work);
                if ret != 0 {
                    SET_BAD!(state, strm, c"invalid distances set");
                    continue;
                }
                Tracev!("inflate:       codes ok\n");
                state.mode = LEN_;
                if flush == Z_TREES {
                    break 'inf_leave;
                }
            }

            LEN_ => {
                state.mode = LEN;
            }

            LEN => {
                /* use inflate_fast() if we have enough input and output */
                if have >= INFLATE_FAST_MIN_HAVE && left >= INFLATE_FAST_MIN_SAFE {
                    RESTORE!();
                    if LIKELY(left >= INFLATE_FAST_MIN_LEFT) {
                        FUNCTABLE_CALL!(inflate_fast)(strm, state, out);
                    } else {
                        FUNCTABLE_CALL!(inflate_fast_safe)(strm, state, out);
                    }
                    LOAD!();
                    if state.mode == TYPE {
                        state.back = -1;
                    }
                    continue;
                }
                state.back = 0;

                /* get a literal, length, or end-of-block code */
                let (lencode, _) = CODE_TABLES!(state);
                loop {
                    here = lencode.first(hold);
                    if CODE_BITS!(here) <= bits as c_uint {
                        break;
                    }
                    PULLBYTE!();
                }
                if here.op != 0 && (here.op & 0xf0) == 0 {
                    last = here;
                    let last_bits: c_uint = CODE_BITS!(last);
                    loop {
                        here = lencode.second(last.val as usize + (BITS!(last_bits + (last.op & 15) as c_uint) >> last_bits) as usize);
                        if last_bits + CODE_BITS!(here) <= bits as c_uint {
                            break;
                        }
                        PULLBYTE!();
                    }
                    DROPBITS!(last_bits);
                    state.back += last_bits as c_int;
                }
                code_bits = CODE_BITS!(here);
                DROPBITS!(code_bits);
                state.back += code_bits as c_int;
                state.length = here.val as c_uint;

                /* process literal */
                if here.op == 0 {
                    TRACE_LITERAL!(here.val);
                    state.mode = LIT;
                    continue;
                }

                /* process end of block */
                if here.op & 32 != 0 {
                    TRACE_END_OF_BLOCK!();
                    state.back = -1;
                    state.mode = TYPE;
                    continue;
                }

                /* invalid code */
                if here.op & 64 != 0 {
                    SET_BAD!(state, strm, c"invalid literal/length code");
                    continue;
                }

                /* length code */
                state.extra = CODE_EXTRA!(here);
                state.mode = LENEXT;
            }

            LENEXT => {
                /* get extra bits, if any */
                if state.extra != 0 {
                    NEEDBITS!(state.extra);
                    state.length += BITS!(state.extra) as u32;
                    DROPBITS!(state.extra);
                    state.back += state.extra as c_int;
                }
                TRACE_LENGTH!(state.length);
                state.was = state.length;
                state.mode = DIST;
            }

            DIST => {
                /* get distance code */
                let (_, distcode) = CODE_TABLES!(state);
                loop {
                    here = distcode.first(hold);
                    if CODE_BITS!(here) <= bits as c_uint {
                        break;
                    }
                    PULLBYTE!();
                }
                if (here.op & 0xf0) == 0 {
                    last = here;
                    let last_bits: c_uint = CODE_BITS!(last);
                    loop {
                        here = distcode.second(last.val as usize + (BITS!(last_bits + (last.op & 15) as c_uint) >> last_bits) as usize);
                        if last_bits + CODE_BITS!(here) <= bits as c_uint {
                            break;
                        }
                        PULLBYTE!();
                    }
                    DROPBITS!(last_bits);
                    state.back += last_bits as c_int;
                }
                code_bits = CODE_BITS!(here);
                DROPBITS!(code_bits);
                state.back += code_bits as c_int;
                if here.op & 64 != 0 {
                    SET_BAD!(state, strm, c"invalid distance code");
                    continue;
                }
                state.offset = here.val as c_uint;
                state.extra = CODE_EXTRA!(here);
                state.mode = DISTEXT;
            }

            DISTEXT => {
                /* get distance extra bits, if any */
                if state.extra != 0 {
                    NEEDBITS!(state.extra);
                    state.offset += BITS!(state.extra) as c_uint;
                    DROPBITS!(state.extra);
                    state.back += state.extra as c_int;
                }
                #[cfg(feature = "inflate_strict")]
                if state.offset > state.dmax {
                    SET_BAD!(state, strm, c"invalid distance too far back");
                    continue;
                }
                TRACE_DISTANCE!(state.offset);
                state.mode = MATCH;
            }

            MATCH => {
                /* copy match from window to output */
                if left == 0 {
                    break 'inf_leave;
                }
                copy = out - left;
                if state.offset > copy { /* copy from window */
                    copy = state.offset - copy;
                    if copy > state.whave {
                        #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
                        {
                            if state.sane != 0 {
                                SET_BAD!(state, strm, c"invalid distance too far back");
                                continue;
                            }
                            Trace!("inflate.rs too far\n");
                            copy -= state.whave;
                            copy = MIN!(copy, state.length);
                            copy = MIN!(copy, left);
                            left -= copy;
                            state.length -= copy;
                            loop {
                                *put = 0;
                                put = put.add(1);
                                copy -= 1;
                                if copy == 0 {
                                    break;
                                }
                            }
                            if state.length == 0 {
                                state.mode = LEN;
                            }
                        }
                        #[cfg(not(feature = "inflate_allow_invalid_distance_toofar_arrr"))]
                        {
                            SET_BAD!(state, strm, c"invalid distance too far back");
                        }
                        continue;
                    }
                    if copy > state.wnext {
                        copy -= state.wnext;
                        from = state.window.wrapping_add((state.wsize - copy) as usize);
                    } else {
                        from = state.window.wrapping_add((state.wnext - copy) as usize);
                    }
                    copy = MIN!(copy, state.length);
                    copy = MIN!(copy, left);

                    put = chunkcopy_safe(put, from, copy as usize, put.add(left as usize));
                } else {
                    copy = MIN!(state.length, left);

                    put = FUNCTABLE_CALL!(chunkmemset_safe)(put, put.wrapping_sub(state.offset as usize), copy as usize, left as usize);
                }
                left -= copy;
                state.length -= copy;
                if state.length == 0 {
                    state.mode = LEN;
                }
            }

            LIT => {
                if left == 0 {
                    break 'inf_leave;
                }
                *put = state.length as c_uchar;
                put = put.add(1);
                left -= 1;
                state.mode = LEN;
            }

            CHECK => {
                if state.wrap != 0 {
                    NEEDBITS!(32);
                    out -= left;
                    strm.total_out = (strm.total_out as u64 + out as u64) as _;
                    state.total += out as c_ulong;

                    /* compute crc32 checksum if not in raw mode */
                    if INFLATE_NEED_CHECKSUM!(state) && state.wrap & 4 != 0 {
                        if out != 0 {
                            inf_chksum(strm, state, put.sub(out as usize), out);
                        }
                    }
                    out = left;
                    if state.wrap & 4 != 0 && (if cfg!(not(feature = "no_gzip")) && state.flags != 0 {
                        hold as c_ulong
                    } else {
                        ZSWAP32!(hold as u32) as c_ulong
                    }) != state.check {
                        SET_BAD!(state, strm, c"incorrect data check");
                        continue;
                    }
                    INITBITS!();
                    Tracev!("inflate:   check matches trailer\n");
                }
                #[cfg(not(feature = "no_gzip"))]
                {
                    state.mode = LENGTH;
                }
                #[cfg(feature = "no_gzip")]
                {
                    state.mode = DONE;
                }
            }

            #[cfg(not(feature = "no_gzip"))]
            LENGTH => {
                if state.wrap != 0 && state.flags != 0 {
                    NEEDBITS!(32);
                    if state.wrap & 4 != 0 && hold as c_ulong != (state.total & 0xffffffff) {
                        SET_BAD!(state, strm, c"incorrect length check");
                        continue;
                    }
                    INITBITS!();
                    Tracev!("inflate:   length matches trailer\n");
                }
                state.mode = DONE;
            }

            DONE => {
                /* inflate stream terminated properly */
                ret = Z_STREAM_END;
                break 'inf_leave;
            }

            BAD => {
                ret = Z_DATA_ERROR;
                break 'inf_leave;
            }

            SYNC => return Z_STREAM_ERROR,

            #[cfg(feature = "no_gzip")]
            _ => return Z_STREAM_ERROR, /* can't happen, but makes compilers happy */
        }
    }

    /*
       Return from inflate(), updating the total counts and the check value.
       If there was no progress during the inflate() call, return a buffer
       error.  Call updatewindow() to create and/or update the window state.
     */
    RESTORE!();
    let check_bytes: u32 = out - strm.avail_out;
    if INFLATE_NEED_UPDATEWINDOW!(state) &&
        (state.wsize != 0 || (out != strm.avail_out && state.mode < BAD &&
            (state.mode < CHECK || flush != Z_FINISH))) {
        updatewindow(strm, state, strm.next_out, check_bytes, state.wrap & 4);
    }
    r#in = r#in.wrapping_sub(strm.avail_in);
    out -= strm.avail_out;
    strm.total_in = (strm.total_in as u64 + r#in as u64) as _;
    strm.total_out = (strm.total_out as u64 + out as u64) as _;
    state.total += out as c_ulong;

    strm.data_type = state.bits as c_int + (if state.last != 0 { 64 } else { 0 }) +
        (if state.mode == TYPE { 128 } else { 0 }) +
        (if state.mode == LEN_ || state.mode == COPY_ { 256 } else { 0 });
    if ((r#in == 0 && out == 0) || flush == Z_FINISH) && ret == Z_OK {
        /* when no sliding window is used, hash the output bytes if no CHECK state */
        if INFLATE_NEED_CHECKSUM!(state) && state.wsize == 0 && flush == Z_FINISH {
            inf_chksum(strm, state, put.wrapping_sub(check_bytes as usize), check_bytes);
        }
        ret = Z_BUF_ERROR;
    }
    ret
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateEnd")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateEnd")))]
pub unsafe extern "C" fn inflateEnd(strm: *mut z_stream) -> i32 {
    if inflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }

    /* Free allocated buffers */
    free_inflate(strm);

    Tracev!("inflate: end\n");
    Z_OK
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateGetDictionary")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateGetDictionary")))]
pub unsafe extern "C" fn inflateGetDictionary(strm: *mut z_stream, dictionary: *mut u8, dictLength: *mut u32) -> i32 {

    /* check state */
    let Some((strm, state)) = inflate_parts(strm) else {
        return Z_STREAM_ERROR;
    };

    INFLATE_GET_DICTIONARY_HOOK!(state, dictionary, dictLength); /* hook for IBM Z DFLTCC */

    /* copy dictionary */
    if state.whave != 0 && !dictionary.is_null() {
        copy_nonoverlapping(state.window.add(state.wnext as usize), dictionary, state.whave.wrapping_sub(state.wnext) as usize);
        copy_nonoverlapping(state.window, dictionary.wrapping_add(state.whave as usize).wrapping_sub(state.wnext as usize), state.wnext as usize);
    }
    if !dictLength.is_null() {
        *dictLength = state.whave;
    }
    Z_OK
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateSetDictionary")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateSetDictionary")))]
pub unsafe extern "C" fn inflateSetDictionary(strm: *mut z_stream, dictionary: *const u8, dictLength: u32) -> i32 {
    let dictid: c_ulong;

    /* check state */
    let Some((strm, state)) = inflate_parts(strm) else {
        return Z_STREAM_ERROR;
    };
    /* Reject any NULL dictionary, symmetric with deflateSetDictionary(): even
       a zero-length one would reach updatewindow() and the DFLTCC hook as a
       NULL pointer. */
    if dictionary.is_null() {
        return Z_STREAM_ERROR;
    }
    if state.wrap != 0 && state.mode != DICT {
        return Z_STREAM_ERROR;
    }

    /* check for correct dictionary identifier */
    if state.mode == DICT {
        dictid = FUNCTABLE_CALL!(adler32)(ADLER32_INITIAL_VALUE, dictionary, dictLength as usize) as c_ulong;
        if dictid != state.check {
            return Z_DATA_ERROR;
        }
    }

    INFLATE_SET_DICTIONARY_HOOK!(state, dictionary, dictLength); /* hook for IBM Z DFLTCC */

    /* copy dictionary to window using updatewindow(), which will amend the
       existing dictionary if appropriate */
    updatewindow(strm, state, dictionary.wrapping_add(dictLength as usize), dictLength, 0);

    state.havedict = 1;
    Tracev!("inflate:   dictionary set\n");
    Z_OK
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateGetHeader")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateGetHeader")))]
pub unsafe extern "C" fn inflateGetHeader(strm: *mut z_stream, head: gz_headerp) -> i32 {

    /* check state */
    let Some((strm, state)) = inflate_parts(strm) else {
        return Z_STREAM_ERROR;
    };
    if state.wrap & 2 == 0 {
        return Z_STREAM_ERROR;
    }

    /* Reject a NULL head before it is stored, so the caller cannot crash on
       the first header field write. */
    if head.is_null() {
        return Z_STREAM_ERROR;
    }

    /* save header structure */
    state.head = head;
    (*head).done = 0;
    Z_OK
}

/*
   Search buf[0..len-1] for the pattern: 0, 0, 0xff, 0xff.  Return when found
   or when out of input.  When called, *have is the number of pattern bytes
   found in order so far, in 0..3.  On return *have is updated to the new
   state.  If on return *have equals four, then the pattern was found and the
   return value is how many bytes were read including the last byte of the
   pattern.  If *have is less than four, then the pattern has not been found
   yet and the return value is len.  In the latter case, syncsearch() can be
   called again with more data and the *have state.  *have is initialized to
   zero for the first call.
 */
unsafe fn syncsearch(have: *mut u32, buf: *const u8, len: u32) -> u32 {
    let (mut got, mut next): (u32, u32);

    got = *have;
    next = 0;
    while next < len && got < 4 {
        if *buf.add(next as usize) == (if got < 2 { 0 } else { 0xff }) {
            got += 1;
        } else if *buf.add(next as usize) != 0 {
            got = 0;
        } else {
            got = 4 - got;
        }
        next += 1;
    }
    *have = got;
    next
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateSync")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateSync")))]
pub unsafe extern "C" fn inflateSync(strm: *mut z_stream) -> i32 {
    let r#in: usize;                  /* temporary to save total_in */
    let out: usize;                   /* temporary to save total_out */
    let mut len: c_uint;              /* number of bytes to look at or looked at */
    let flags: c_int;                 /* temporary to save header status */
    let mut buf: [c_uchar; 4] = [0; 4]; /* to restore bit buffer to byte string */

    /* check parameters */
    let Some((strm, state)) = inflate_parts(strm) else {
        return Z_STREAM_ERROR;
    };
    if strm.avail_in == 0 && state.bits < 8 {
        return Z_BUF_ERROR;
    }

    /* if first time, start search in bit buffer */
    if state.mode != SYNC {
        state.mode = SYNC;
        state.hold >>= state.bits & 7;
        state.bits -= state.bits & 7;
        len = 0;
        while state.bits >= 8 {
            buf[len as usize] = state.hold as c_uchar;
            len += 1;
            state.hold >>= 8;
            state.bits -= 8;
        }
        state.have = 0;
        syncsearch(&raw mut state.have, buf.as_ptr(), len);
    }

    /* search available input */
    len = syncsearch(&raw mut state.have, strm.next_in, strm.avail_in);
    strm.avail_in -= len;
    strm.next_in = strm.next_in.wrapping_add(len as usize);
    strm.total_in = (strm.total_in as u64 + len as u64) as _;

    /* return no joy or set up to restart inflate() on a new block */
    if state.have != 4 {
        return Z_DATA_ERROR;
    }
    flags = state.flags;
    r#in = strm.total_in as usize;
    out = strm.total_out as usize;
    reset(strm, state);
    strm.total_in = r#in as z_uintmax_t; /* Can't use z_size_t here as it will overflow on 64-bit Windows */
    strm.total_out = out as z_uintmax_t;
    state.flags = flags;
    if flags == -1 {
        state.wrap = 0;   /* if no header yet, treat as raw */
    } else {
        state.wrap &= !4; /* no point in computing a check value now */
    }
    /* we never got to see a header for the window size -- set to max */
    if state.wbits == 0 {
        state.wbits = MAX_WBITS as c_uint;
    }
    state.mode = TYPE;
    Z_OK
}

/*
   Returns true if inflate is currently at the end of a block generated by
   Z_SYNC_FLUSH or Z_FULL_FLUSH. This function is used by one PPP
   implementation to provide an additional safety check. PPP uses
   Z_SYNC_FLUSH but removes the length bytes of the resulting empty stored
   block. When decompressing, PPP checks that at the end of input packet,
   inflate is waiting for these length bytes.
 */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateSyncPoint")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateSyncPoint")))]
pub unsafe extern "C" fn inflateSyncPoint(strm: *mut z_stream) -> i32 {

    let Some((strm, state)) = inflate_parts(strm) else {
        return Z_STREAM_ERROR;
    };
    INFLATE_SYNC_POINT_HOOK!(state);
    (state.mode == STORED && state.bits == 0) as c_int
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateCopy")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateCopy")))]
pub unsafe extern "C" fn inflateCopy(dest: *mut z_stream, source: *mut z_stream) -> i32 {
    let state: *mut inflate_state;
    let copy: *mut inflate_state;

    /* check input */
    if inflateStateCheck(source) || dest.is_null() {
        return Z_STREAM_ERROR;
    }
    state = (*source).state as *mut inflate_state;

    /* copy stream */
    copy_nonoverlapping(source as *const c_uchar, dest as *mut c_uchar, size_of::<z_stream>());

    /* allocate space */
    let alloc_bufs: *mut inflate_allocs = alloc_inflate(dest);
    if alloc_bufs.is_null() {
        return Z_MEM_ERROR;
    }
    copy = (*alloc_bufs).state;

    /* copy state */
    copy_nonoverlapping(state as *const c_uchar, copy as *mut c_uchar, size_of::<inflate_state>());
    (*copy).strm = dest;
    (*copy).window = (*alloc_bufs).window;
    (*copy).alloc_bufs = alloc_bufs;

    /* window */
    copy_nonoverlapping((*state).window, (*copy).window, INFLATE_ADJUST_WINDOW_SIZE!((*state).wsize as usize));

    (*dest).state = copy as *mut internal_state;
    Z_OK
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateUndermine")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateUndermine")))]
pub unsafe extern "C" fn inflateUndermine(strm: *mut z_stream, subvert: i32) -> i32 {
    #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
    {

        let Some((strm, state)) = inflate_parts(strm) else {
            return Z_STREAM_ERROR;
        };
        state.sane = (subvert == 0) as c_int;
        Z_OK
    }
    #[cfg(not(feature = "inflate_allow_invalid_distance_toofar_arrr"))]
    {
        Z_DATA_ERROR
    }
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateValidate")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateValidate")))]
pub unsafe extern "C" fn inflateValidate(strm: *mut z_stream, check: i32) -> i32 {

    let Some((strm, state)) = inflate_parts(strm) else {
        return Z_STREAM_ERROR;
    };
    if check != 0 && state.wrap != 0 {
        state.wrap |= 4;
    } else {
        state.wrap &= !4;
    }
    if check != 0 && state.reqwrap != 0 {
        state.reqwrap |= 4;
    } else {
        state.reqwrap &= !4;
    }
    Z_OK
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateMark")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateMark")))]
pub unsafe extern "C" fn inflateMark(strm: *mut z_stream) -> c_long {

    let Some((strm, state)) = inflate_parts(strm) else {
        return -65536;
    };
    INFLATE_MARK_HOOK!(state); /* hook for IBM Z DFLTCC */
    ((state.back as c_long as c_ulong) << 16) as c_long +
        (if state.mode == COPY {
            state.length
        } else if state.mode == MATCH {
            state.was.wrapping_sub(state.length)
        } else {
            0
        }) as c_long
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateCodesUsed")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateCodesUsed")))]
pub unsafe extern "C" fn inflateCodesUsed(strm: *mut z_stream) -> c_ulong {
    if strm.is_null() || (*strm).state.is_null() {
        return c_ulong::MAX;
    }
    let state: &inflate_state = &*((*strm).state as *mut inflate_state);
    state.next as c_ulong
}
