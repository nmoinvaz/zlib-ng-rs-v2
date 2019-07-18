/* inflate.rs -- internal inflate state definition
 * Copyright (C) 1995-2016 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

#[cfg(any(target_arch = "arm", all(target_arch = "aarch64", not(target_env = "msvc"))))]
use crate::arm::arm_check_features;
#[cfg(not(feature = "no_gzip"))]
use crate::crc32::crc32;
#[cfg(feature = "s390_dfltcc_inflate")]
use crate::dfltcc_inflate::*;
use crate::functable::*;
use crate::inffast::*;
#[cfg(not(feature = "buildfixed"))]
use crate::inffixed::*;
use crate::inftrees::{codetype::*, *};
use crate::memcopy::*;
#[cfg(feature = "x86_cpuid")]
use crate::x86::x86_check_features;
use crate::zutil::*;
use core::ffi::{c_char, c_int, c_long, c_uchar, c_uint, c_ulong};
#[cfg(any(
    feature = "x86_sse2",
    all(target_arch = "arm", target_feature = "neon"),
    all(target_arch = "aarch64", target_vendor = "apple")
))]
use core::ptr::write_bytes;
use core::ptr::{copy_nonoverlapping, null, null_mut};
use inflate_mode::*;

/* define the no_gzip feature when compiling if you want to disable gzip header and
   trailer decoding by inflate().  no_gzip would be used to avoid linking in
   the crc code when it is not needed.  For shared libraries, gzip decoding
   should be left enabled. */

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
    MEM,        /* got an inflate() memory error -- remain here until reset */
    SYNC,       /* looking for synchronization bytes to restart inflate() */
}

/*
    State transitions between above modes -

    (most modes can go to BAD or MEM on error -- not shown for clarity)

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

/* State maintained between inflate() calls -- approximately 7K bytes, not
   including the allocated sliding window, which is up to 32K bytes. */
#[repr(C)]
#[derive(Clone, Copy)]
pub struct inflate_state {
    pub strm: *mut z_stream,    /* pointer back to this zlib stream */
    pub mode: inflate_mode,     /* current inflate mode */
    pub last: c_int,            /* true if processing last block */
    pub wrap: c_int,            /* bit 0 true for zlib, bit 1 true for gzip,
                                   bit 2 true to validate check value */
    pub havedict: c_int,        /* true if dictionary provided */
    pub flags: c_int,           /* gzip header method and flags (0 if zlib) */
    pub dmax: c_uint,           /* zlib header max distance (inflate_strict) */
    pub check: c_ulong,         /* protected copy of check value */
    pub total: c_ulong,         /* protected copy of output count */
    pub head: gz_headerp,       /* where to save gzip header information */
        /* sliding window */
    pub wbits: c_uint,          /* log base 2 of requested window size */
    pub wsize: u32,             /* window size or zero if not using window */
    pub whave: u32,             /* valid bytes in the window */
    pub wnext: u32,             /* window write index */
    pub window: *mut c_uchar,   /* allocated sliding window, if needed */
        /* bit accumulator */
    pub hold: u32,              /* input bit accumulator */
    pub bits: c_uint,           /* number of bits in "in" */
        /* for string and stored block copying */
    pub length: u32,            /* literal or length of data to copy */
    pub offset: c_uint,         /* distance back to copy string from */
        /* for table and code decoding */
    pub extra: c_uint,          /* extra bits needed */
        /* fixed and dynamic code tables */
    pub lencode: *const code,   /* starting table for length/literal codes */
    pub distcode: *const code,  /* starting table for distance codes */
    pub lenbits: c_uint,        /* index bits for lencode */
    pub distbits: c_uint,       /* index bits for distcode */
        /* dynamic table building */
    pub ncode: c_uint,          /* number of code length code lengths */
    pub nlen: c_uint,           /* number of length code lengths */
    pub ndist: c_uint,          /* number of distance code lengths */
    pub have: u32,              /* number of code lengths in lens[] */
    pub next: *mut code,        /* next available space in codes[] */
    pub lens: [u16; 320],  /* temporary storage for code lengths */
    pub work: [u16; 288],  /* work area for code table building */
    pub codes: [code; ENOUGH],  /* space for code tables */
    pub sane: c_int,            /* if false, allow invalid distance too far */
    pub back: c_int,            /* bits back of last unprocessed length/lit */
    pub was: c_uint,            /* initial length of match */
}

/* inflate.rs -- zlib decompression
 * Copyright (C) 1995-2016 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/*
 * Change history:
 *
 * 1.2.beta0    24 Nov 2002
 * - First version -- complete rewrite of inflate to simplify code, avoid
 *   creation of window when not needed, minimize use of window when it is
 *   needed, make inffast.rs even faster, implement gzip decoding, and to
 *   improve code readability and style over the previous zlib inflate code
 *
 * 1.2.beta1    25 Nov 2002
 * - Use pointers for available input and output checking in inffast.rs
 * - Remove input and output counters in inffast.rs
 * - Change inffast.rs entry and loop from avail_in >= 7 to >= 6
 * - Remove unnecessary second byte pull from length extra in inffast.rs
 * - Unroll direct copy to three copies per loop in inffast.rs
 *
 * 1.2.beta2    4 Dec 2002
 * - Change external routine names to reduce potential conflicts
 * - Correct filename to inffixed.rs for fixed tables in inflate.rs
 * - Make hbuf[] unsigned char to match parameter type in inflate.rs
 * - Change strm->next_out[-state->offset] to *(strm->next_out - state->offset)
 *   to avoid negation problem on Alphas (64 bit) in inflate.rs
 *
 * 1.2.beta3    22 Dec 2002
 * - Add comments on state->bits assertion in inffast.rs
 * - Add comments on op field in inftrees.rs
 * - Fix bug in reuse of allocated window after inflateReset()
 * - Remove bit fields--back to byte structure for speed
 * - Remove distance extra == 0 check in inflate_fast()--only helps for lengths
 * - Change post-increments to pre-increments in inflate_fast(), PPC biased?
 * - Add compile time option, POSTINC, to use post-increments instead (Intel?)
 * - Make MATCH copy in inflate() much faster for when inflate_fast() not used
 * - Use local copies of stream next and avail values, as well as local bit
 *   buffer and bit count in inflate()--for speed when inflate_fast() not used
 *
 * 1.2.beta4    1 Jan 2003
 * - Split ptr - 257 statements in inflate_table() to avoid compiler warnings
 * - Move a comment on output buffer sizes from inffast.rs to inflate.rs
 * - Add comments in inffast.rs to introduce the inflate_fast() routine
 * - Rearrange window copies in inflate_fast() for speed and simplification
 * - Unroll last copy for window match in inflate_fast()
 * - Use local copies of window variables in inflate_fast() for speed
 * - Pull out common wnext == 0 case for speed in inflate_fast()
 * - Make op and len in inflate_fast() unsigned for consistency
 * - Add FAR to lcode and dcode declarations in inflate_fast()
 * - Simplified bad distance check in inflate_fast()
 * - Added inflateBackInit(), inflateBack(), and inflateBackEnd() in new
 *   source file infback.rs to provide a call-back interface to inflate for
 *   programs like gzip and unzip -- uses window as output buffer to avoid
 *   window copying
 *
 * 1.2.beta5    1 Jan 2003
 * - Improved inflateBack() interface to allow the caller to provide initial
 *   input in strm.
 * - Fixed stored blocks bug in inflateBack()
 *
 * 1.2.beta6    4 Jan 2003
 * - Added comments in inffast.rs on effectiveness of POSTINC
 * - Typecasting all around to reduce compiler warnings
 * - Changed loops from while (1) or do {} while (1) to for (;;), again to
 *   make compilers happy
 * - Changed type of window in inflateBackInit() to unsigned char *
 *
 * 1.2.beta7    27 Jan 2003
 * - Changed many types to unsigned or unsigned short to avoid warnings
 * - Added inflateCopy() function
 *
 * 1.2.0        9 Mar 2003
 * - Changed inflateBack() interface to provide separate opaque descriptors
 *   for the in() and out() functions
 * - Changed inflateBack() argument and in_func typedef to swap the length
 *   and buffer address return values for the input function
 * - Check next_in and next_out for Z_NULL on entry to inflate()
 *
 * The history for versions after 1.2.0 are in ChangeLog in zlib distribution.
 */

/* Architecture-specific hooks. */
#[cfg(not(feature = "s390_dfltcc_inflate"))]
#[macro_use]
mod hooks {
    /* Memory management for the inflate state. Useful for allocating arch-specific extension blocks. */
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
    macro_rules! ZFREE_WINDOW {
        ($strm:expr, $addr:expr) => { ZFREE!($strm, $addr) };
    }
    /* Invoked at the end of inflateResetKeep(). Useful for initializing arch-specific extension blocks. */
    macro_rules! INFLATE_RESET_KEEP_HOOK {
        ($strm:expr) => {};
    }
    /* Invoked at the beginning of inflatePrime(). Useful for updating arch-specific buffers. */
    macro_rules! INFLATE_PRIME_HOOK {
        ($strm:expr, $bits:expr, $value:expr) => {};
    }
    /* Invoked at the beginning of each block. Useful for plugging arch-specific inflation code. */
    macro_rules! INFLATE_TYPEDO_HOOK {
        ($inf_leave:lifetime, $strm:expr, $flush:expr, $ret:ident) => {};
    }
    /* Returns whether zlib-ng should compute a checksum. Set to 0 if arch-specific inflation code already does that. */
    macro_rules! INFLATE_NEED_CHECKSUM {
        ($strm:expr) => { true };
    }
    /* Returns whether zlib-ng should update a window. Set to 0 if arch-specific inflation code already does that. */
    macro_rules! INFLATE_NEED_UPDATEWINDOW {
        ($strm:expr) => { true };
    }
    /* Invoked at the beginning of inflateMark(). Useful for updating arch-specific pointers and offsets. */
    macro_rules! INFLATE_MARK_HOOK {
        ($strm:expr) => {};
    }
}

unsafe fn inflateStateCheck(strm: *mut z_stream) -> bool {
    let state: *mut inflate_state;
    if strm.is_null() || (*strm).zalloc.is_none() || (*strm).zfree.is_none() {
        return true;
    }
    state = (*strm).state as *mut inflate_state;
    if state.is_null() || (*state).strm != strm {
        return true;
    }
    /* An overwritten mode may not be one of the enum. */
    let mode = (&raw const (*state).mode as *const c_int).read();
    mode < HEAD as c_int || mode > SYNC as c_int
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateResetKeep"))]
pub unsafe extern "C" fn inflateResetKeep(strm: *mut z_stream) -> c_int {
    let state: *mut inflate_state;

    if inflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    state = (*strm).state as *mut inflate_state;
    (*state).total = 0;
    (*strm).total_out = 0;
    (*strm).total_in = 0;
    (*strm).msg = null();
    if (*state).wrap != 0 { /* to support ill-conceived Java test suite */
        (*strm).adler = ((*state).wrap & 1) as _;
    }
    (*state).mode = HEAD;
    (*state).check = (functable.get().adler32)(0, null(), 0) as _;
    (*state).last = 0;
    (*state).havedict = 0;
    (*state).dmax = 32768;
    (*state).head = null_mut();
    (*state).hold = 0;
    (*state).bits = 0;
    (*state).next = &raw mut (*state).codes as *mut code;
    (*state).distcode = (*state).next;
    (*state).lencode = (*state).next;
    (*state).sane = 1;
    (*state).back = -1;
    INFLATE_RESET_KEEP_HOOK!(strm); /* hook for IBM Z DFLTCC */
    Tracev!("inflate: reset\n");
    Z_OK
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateReset"))]
pub unsafe extern "C" fn inflateReset(strm: *mut z_stream) -> c_int {
    let state: *mut inflate_state;

    if inflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    state = (*strm).state as *mut inflate_state;
    (*state).wsize = 0;
    (*state).whave = 0;
    (*state).wnext = 0;
    inflateResetKeep(strm)
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateReset2"))]
pub unsafe extern "C" fn inflateReset2(strm: *mut z_stream, mut windowBits: c_int) -> c_int {
    let wrap: c_int;
    let state: *mut inflate_state;

    /* get the state */
    if inflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    state = (*strm).state as *mut inflate_state;

    /* extract wrap request from windowBits parameter */
    if windowBits < 0 {
        wrap = 0;
        windowBits = windowBits.wrapping_neg();
    } else {
        wrap = (windowBits >> 4) + 5;
        #[cfg(not(feature = "no_gzip"))]
        if windowBits < 48 {
            windowBits &= 15;
        }
    }

    /* set number of window bits, free window if different */
    if windowBits != 0 && (windowBits < 8 || windowBits > 15) {
        return Z_STREAM_ERROR;
    }
    if !(*state).window.is_null() && (*state).wbits != windowBits as c_uint {
        ZFREE_WINDOW!(strm, (*state).window);
        (*state).window = null_mut();
    }

    /* update state and reset the rest of it */
    (*state).wrap = wrap;
    (*state).wbits = windowBits as c_uint;
    inflateReset(strm)
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateInit2_"))]
pub unsafe extern "C" fn inflateInit2_(
    strm: *mut z_stream,
    windowBits: c_int,
    version: *const c_char,
    stream_size: c_int,
) -> c_int {
    let ret: c_int;
    let state: *mut inflate_state;

    #[cfg(feature = "x86_cpuid")]
    x86_check_features();
    #[cfg(any(target_arch = "arm", all(target_arch = "aarch64", not(target_env = "msvc"))))]
    arm_check_features();

    if version.is_null() || *version != *crate::PREFIX2!(VERSION).as_ptr() ||
        stream_size != size_of::<z_stream>() as c_int {
        return Z_VERSION_ERROR;
    }
    if strm.is_null() {
        return Z_STREAM_ERROR;
    }
    (*strm).msg = null(); /* in case we return an error */
    if (*strm).zalloc.is_none() {
        (*strm).zalloc = Some(zng_calloc);
        (*strm).opaque = null_mut();
    }
    if (*strm).zfree.is_none() {
        (*strm).zfree = Some(zng_cfree);
    }
    state = ZALLOC_STATE!(strm, 1, size_of::<inflate_state>()) as *mut inflate_state;
    if state.is_null() {
        return Z_MEM_ERROR;
    }
    Tracev!("inflate: allocated\n");
    (*strm).state = state as *mut internal_state;
    (*state).strm = strm;
    (*state).window = null_mut();
    (*state).mode = HEAD; /* to pass state test in inflateReset2() */
    ret = inflateReset2(strm, windowBits);
    if ret != Z_OK {
        ZFREE_STATE!(strm, state);
        (*strm).state = null_mut();
    }
    ret
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateInit_"))]
pub unsafe extern "C" fn inflateInit_(strm: *mut z_stream, version: *const c_char, stream_size: c_int) -> c_int {
    inflateInit2_(strm, DEF_WBITS, version, stream_size)
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflatePrime"))]
pub unsafe extern "C" fn inflatePrime(strm: *mut z_stream, bits: c_int, mut value: c_int) -> c_int {
    let state: *mut inflate_state;

    if inflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    INFLATE_PRIME_HOOK!(strm, bits, value); /* hook for IBM Z DFLTCC */
    state = (*strm).state as *mut inflate_state;
    if bits < 0 {
        (*state).hold = 0;
        (*state).bits = 0;
        return Z_OK;
    }
    if bits > 16 || (*state).bits + bits as c_uint > 32 {
        return Z_STREAM_ERROR;
    }
    value &= ((1 as c_long) << bits) as c_int - 1;
    (*state).hold = (*state).hold.wrapping_add((value as c_uint).wrapping_shl((*state).bits));
    (*state).bits += bits as c_uint;
    Z_OK
}

/*
   Return state with length and distance decoding tables and index sizes set to
   fixed code decoding.  Normally this returns fixed tables from inffixed.rs.
   If BUILDFIXED is defined, then instead this routine builds the tables the
   first time it's called, and returns those tables the first time and
   thereafter.  This reduces the size of the code by about 2K bytes, in
   exchange for a little execution time.  However, BUILDFIXED should not be
   used for threaded applications, since the rewriting of the tables and virgin
   may not be thread-safe.
 */
unsafe fn fixedtables(state: *mut inflate_state) {
    #[cfg(feature = "buildfixed")]
    let (lencode, distcode): (*const code, *const code) = {
        static mut virgin: bool = true;
        static mut lenfix: *mut code = null_mut();
        static mut distfix: *mut code = null_mut();
        static mut fixed: [code; 544] = [code(0, 0, 0); 544];

        /* build fixed huffman tables if first call (may not be thread safe) */
        if virgin {
            let mut sym: usize;
            let mut bits: c_uint;
            static mut next: *mut code = null_mut();
            let lens = &raw mut (*state).lens as *mut u16;
            let work = &raw mut (*state).work as *mut u16;

            /* literal/length table */
            sym = 0;
            while sym < 144 {
                *lens.add(sym) = 8;
                sym += 1;
            }
            while sym < 256 {
                *lens.add(sym) = 9;
                sym += 1;
            }
            while sym < 280 {
                *lens.add(sym) = 7;
                sym += 1;
            }
            while sym < 288 {
                *lens.add(sym) = 8;
                sym += 1;
            }
            next = &raw mut fixed as *mut code;
            lenfix = next;
            bits = 9;
            zng_inflate_table(LENS, lens, 288, &raw mut next, &raw mut bits, work);

            /* distance table */
            sym = 0;
            while sym < 32 {
                *lens.add(sym) = 5;
                sym += 1;
            }
            distfix = next;
            bits = 5;
            zng_inflate_table(DISTS, lens, 32, &raw mut next, &raw mut bits, work);

            /* do this just once */
            virgin = false;
        }
        (lenfix, distfix)
    };
    #[cfg(not(feature = "buildfixed"))]
    let (lencode, distcode) = (&raw const lenfix as *const code, &raw const distfix as *const code);
    (*state).lencode = lencode;
    (*state).lenbits = 9;
    (*state).distcode = distcode;
    (*state).distbits = 5;
}

/*
   Write out the inffixed.rs that is #include'd above.  Defining MAKEFIXED also
   defines BUILDFIXED, so the tables are built on the fly.  makefixed() writes
   those tables to stdout, which would be piped to inffixed.rs.  A small program
   can simply call makefixed to do this:

    void makefixed(void);

    int main(void)
    {
        makefixed();
        return 0;
    }

   Then that can be linked with zlib built with MAKEFIXED defined and run:

    a.out > inffixed.rs
 */
#[cfg(feature = "makefixed")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn makefixed() {
    let mut low: c_uint;
    let mut size: c_uint;
    let mut room: core::mem::MaybeUninit<inflate_state> = core::mem::MaybeUninit::uninit();
    let state: *mut inflate_state = room.as_mut_ptr();

    fixedtables(state);
    println!("/* inffixed.rs -- table for decoding fixed codes");
    println!(" * Generated automatically by makefixed().");
    println!(" */");
    println!();
    println!("/* WARNING: this file should *not* be used by applications.");
    println!("   It is part of the implementation of this library and is");
    println!("   subject to change. Applications should only use zlib.rs.");
    println!(" */");
    println!();
    println!("use crate::inftrees::code;");
    println!();
    size = 1 << 9;
    print!("pub static lenfix: [code; {}] = [", size);
    low = 0;
    loop {
        if (low % 7) == 0 {
            print!("\n    ");
        }
        let this = *(*state).lencode.add(low as usize);
        print!("code({},{},{})", if (low & 127) == 99 { 64 } else { this.op }, this.bits, this.val);
        low += 1;
        if low == size {
            break;
        }
        print!(",");
    }
    println!("\n];");
    size = 1 << 5;
    print!("\npub static distfix: [code; {}] = [", size);
    low = 0;
    loop {
        if (low % 6) == 0 {
            print!("\n    ");
        }
        let this = *(*state).distcode.add(low as usize);
        print!("code({},{},{})", this.op, this.bits, this.val);
        low += 1;
        if low == size {
            break;
        }
        print!(",");
    }
    println!("\n];");
}

pub unsafe fn inflate_ensure_window(state: *mut inflate_state) -> c_int {
    /* if it hasn't been done already, allocate space for the window */
    if (*state).window.is_null() {
        #[cfg(any(
            feature = "x86_sse2",
            all(target_arch = "arm", target_feature = "neon"),
            all(target_arch = "aarch64", target_vendor = "apple")
        ))]
        {
            let wsize: c_uint = 1 << (*state).wbits;
            (*state).window = ZALLOC_WINDOW!((*state).strm, wsize + INFFAST_CHUNKSIZE, size_of::<c_uchar>()) as *mut c_uchar;
            if (*state).window.is_null() {
                return 1;
            }
            write_bytes((*state).window.add(wsize as usize), 0, INFFAST_CHUNKSIZE as usize);
        }
        #[cfg(not(any(
            feature = "x86_sse2",
            all(target_arch = "arm", target_feature = "neon"),
            all(target_arch = "aarch64", target_vendor = "apple")
        )))]
        {
            (*state).window = ZALLOC_WINDOW!((*state).strm, 1 << (*state).wbits, size_of::<c_uchar>()) as *mut c_uchar;
            if (*state).window.is_null() {
                return 1;
            }
        }
    }

    /* if window not in use yet, initialize */
    if (*state).wsize == 0 {
        (*state).wsize = 1 << (*state).wbits;
        (*state).wnext = 0;
        (*state).whave = 0;
    }

    0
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
unsafe fn updatewindow(strm: *mut z_stream, end: *const c_uchar, mut copy: u32) -> c_int {
    let state: *mut inflate_state;
    let mut dist: u32;

    state = (*strm).state as *mut inflate_state;

    if inflate_ensure_window(state) != 0 {
        return 1;
    }

    /* copy state->wsize or less output bytes into the circular window */
    if copy >= (*state).wsize {
        copy_nonoverlapping(end.sub((*state).wsize as usize), (*state).window, (*state).wsize as usize);
        (*state).wnext = 0;
        (*state).whave = (*state).wsize;
    } else {
        dist = (*state).wsize - (*state).wnext;
        if dist > copy {
            dist = copy;
        }
        copy_nonoverlapping(end.wrapping_sub(copy as usize), (*state).window.add((*state).wnext as usize), dist as usize);
        copy -= dist;
        if copy != 0 {
            copy_nonoverlapping(end.sub(copy as usize), (*state).window, copy as usize);
            (*state).wnext = copy;
            (*state).whave = (*state).wsize;
        } else {
            (*state).wnext += dist;
            if (*state).wnext == (*state).wsize {
                (*state).wnext = 0;
            }
            if (*state).whave < (*state).wsize {
                (*state).whave += dist;
            }
        }
    }
    0
}

/* Macros for inflate(): */

/* check function to use adler32() for zlib or crc32() for gzip */
#[cfg(not(feature = "no_gzip"))]
macro_rules! UPDATE {
    ($state:expr, $check:expr, $buf:expr, $len:expr) => {
        if (*$state).flags != 0 { crc32($check as u32, $buf, $len) as c_ulong } else { (functable.get().adler32)($check as u32, $buf, $len as usize) as c_ulong }
    };
}
#[cfg(feature = "no_gzip")]
macro_rules! UPDATE {
    ($state:expr, $check:expr, $buf:expr, $len:expr) => {
        (functable.get().adler32)($check as u32, $buf, $len as usize) as c_ulong
    };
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

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflate"))]
pub unsafe extern "C" fn inflate(strm: *mut z_stream, flush: c_int) -> c_int {
    let state: *mut inflate_state;
    let mut next: *const c_uchar; /* next input */
    let mut put: *mut c_uchar;  /* next output */
    let mut have: c_uint;       /* available input */
    let mut left: c_uint;       /* available output */
    let mut hold: u32;          /* bit buffer */
    let mut bits: c_uint;       /* bits in bit buffer */
    let mut r#in: u32;          /* save starting available input */
    let mut out: u32;           /* save starting available output */
    let mut copy: c_uint;       /* number of stored or match bytes to copy */
    let mut from: *mut c_uchar; /* where to copy match bytes from */
    let mut here: code;         /* current decoding table entry */
    let mut last: code;         /* parent table entry */
    let mut len: c_uint;        /* length to copy for repeats, bits to drop */
    let mut ret: c_int;         /* return code */
    #[cfg(not(feature = "no_gzip"))]
    let mut hbuf: [c_uchar; 4] = [0; 4]; /* buffer for gzip header crc calculation */
    static order: [u16; 19] = /* permutation of code lengths */
        [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

    /* check macros for header crc */
    #[cfg(not(feature = "no_gzip"))]
    macro_rules! CRC2 {
        ($check:expr, $word:expr) => {
            hbuf[0] = ($word) as c_uchar;
            hbuf[1] = (($word) >> 8) as c_uchar;
            $check = crc32($check as u32, hbuf.as_ptr(), 2) as c_ulong;
        };
    }

    #[cfg(not(feature = "no_gzip"))]
    macro_rules! CRC4 {
        ($check:expr, $word:expr) => {
            hbuf[0] = ($word) as c_uchar;
            hbuf[1] = (($word) >> 8) as c_uchar;
            hbuf[2] = (($word) >> 16) as c_uchar;
            hbuf[3] = (($word) >> 24) as c_uchar;
            $check = crc32($check as u32, hbuf.as_ptr(), 4) as c_ulong;
        };
    }

    /* Load registers with state in inflate() for speed */
    macro_rules! LOAD {
        () => {
            put = (*strm).next_out;
            left = (*strm).avail_out;
            next = (*strm).next_in;
            have = (*strm).avail_in;
            hold = (*state).hold;
            bits = (*state).bits;
        };
    }

    /* Restore state from registers in inflate() */
    macro_rules! RESTORE {
        () => {
            (*strm).next_out = put;
            (*strm).avail_out = left;
            (*strm).next_in = next;
            (*strm).avail_in = have;
            (*state).hold = hold;
            (*state).bits = bits;
        };
    }

    /* Clear the input bit accumulator */
    macro_rules! INITBITS {
        () => {
            hold = 0;
            bits = 0;
        };
    }

    /* Return the low n bits of the bit accumulator (n < 16) */
    macro_rules! BITS {
        ($n:expr) => {
            (hold & ((1 << ($n)) - 1))
        };
    }

    /* Remove n bits from the bit accumulator */
    macro_rules! DROPBITS {
        ($n:expr) => {
            hold >>= $n;
            bits -= ($n) as c_uint;
        };
    }

    /* Remove zero to seven bits as needed to go to a byte boundary */
    macro_rules! BYTEBITS {
        () => {
            hold >>= bits & 7;
            bits -= bits & 7;
        };
    }

    if inflateStateCheck(strm) || (*strm).next_out.is_null() ||
        ((*strm).next_in.is_null() && (*strm).avail_in != 0) {
        return Z_STREAM_ERROR;
    }

    state = (*strm).state as *mut inflate_state;
    if (*state).mode == TYPE {
        (*state).mode = TYPEDO; /* skip check */
    }
    LOAD!();
    r#in = have;
    out = left;
    ret = Z_OK;
    'inf_leave: loop {
        /* Get a byte of input into the bit accumulator, or return from inflate()
           if there is no input available. */
        macro_rules! PULLBYTE {
            () => {
                if have == 0 {
                    break 'inf_leave;
                }
                have -= 1;
                hold += (*next as u32) << bits;
                next = next.add(1);
                bits += 8;
            };
        }

        /* Assure that there are at least n bits in the bit accumulator.  If there is
           not enough available input to do that, then return from inflate(). */
        macro_rules! NEEDBITS {
            ($n:expr) => {
                while bits < ($n) as c_uint {
                    PULLBYTE!();
                }
            };
        }

        match (*state).mode {
            HEAD => {
                if (*state).wrap == 0 {
                    (*state).mode = TYPEDO;
                    continue;
                }
                NEEDBITS!(16);
                #[cfg(not(feature = "no_gzip"))]
                {
                    if (*state).wrap & 2 != 0 && hold == 0x8b1f { /* gzip header */
                        if (*state).wbits == 0 {
                            (*state).wbits = 15;
                        }
                        (*state).check = crc32(0, null_mut(), 0) as c_ulong;
                        CRC2!((*state).check, hold);
                        INITBITS!();
                        (*state).mode = FLAGS;
                        continue;
                    }
                    (*state).flags = 0; /* expect zlib header */
                if !(*state).head.is_null() {
                    (*(*state).head).done = -1;
                }
                }
                if (cfg!(not(feature = "no_gzip")) && (*state).wrap & 1 == 0) || /* check if zlib header allowed */
                    ((BITS!(8) << 8) + (hold >> 8)) % 31 != 0 {
                    (*strm).msg = c"incorrect header check".as_ptr();
                    (*state).mode = BAD;
                    continue;
                }
                if BITS!(4) != Z_DEFLATED as c_uint {
                    (*strm).msg = c"unknown compression method".as_ptr();
                    (*state).mode = BAD;
                    continue;
                }
                DROPBITS!(4);
                len = BITS!(4) + 8;
                if (*state).wbits == 0 {
                    (*state).wbits = len;
                }
                if len > 15 || len > (*state).wbits {
                    (*strm).msg = c"invalid window size".as_ptr();
                    (*state).mode = BAD;
                    continue;
                }
                (*state).dmax = 1 << len;
                Tracev!("inflate:   zlib header ok\n");
                (*state).check = (functable.get().adler32)(0, null_mut(), 0) as c_ulong;
                (*strm).adler = (*state).check as _;
                (*state).mode = if hold & 0x200 != 0 { DICTID } else { TYPE };
                INITBITS!();
            }
            #[cfg(not(feature = "no_gzip"))]
            FLAGS => {
                NEEDBITS!(16);
                (*state).flags = hold as c_int;
                if ((*state).flags & 0xff) != Z_DEFLATED {
                    (*strm).msg = c"unknown compression method".as_ptr();
                    (*state).mode = BAD;
                    continue;
                }
                if (*state).flags & 0xe000 != 0 {
                    (*strm).msg = c"unknown header flags set".as_ptr();
                    (*state).mode = BAD;
                    continue;
                }
                if !(*state).head.is_null() {
                    (*(*state).head).text = ((hold >> 8) & 1) as c_int;
                }
                if (*state).flags & 0x0200 != 0 && (*state).wrap & 4 != 0 {
                    CRC2!((*state).check, hold);
                }
                INITBITS!();
                (*state).mode = TIME;
            }
            #[cfg(not(feature = "no_gzip"))]
            TIME => {
                NEEDBITS!(32);
                if !(*state).head.is_null() {
                    (*(*state).head).time = hold as c_ulong;
                }
                if (*state).flags & 0x0200 != 0 && (*state).wrap & 4 != 0 {
                    CRC4!((*state).check, hold);
                }
                INITBITS!();
                (*state).mode = OS;
            }
            #[cfg(not(feature = "no_gzip"))]
            OS => {
                NEEDBITS!(16);
                if !(*state).head.is_null() {
                    (*(*state).head).xflags = (hold & 0xff) as c_int;
                    (*(*state).head).os = (hold >> 8) as c_int;
                }
                if (*state).flags & 0x0200 != 0 && (*state).wrap & 4 != 0 {
                    CRC2!((*state).check, hold);
                }
                INITBITS!();
                (*state).mode = EXLEN;
            }
            #[cfg(not(feature = "no_gzip"))]
            EXLEN => {
                if (*state).flags & 0x0400 != 0 {
                    NEEDBITS!(16);
                    (*state).length = hold as u16 as u32;
                    if !(*state).head.is_null() {
                        (*(*state).head).extra_len = hold as u16 as c_uint;
                    }
                    if (*state).flags & 0x0200 != 0 && (*state).wrap & 4 != 0 {
                        CRC2!((*state).check, hold);
                    }
                    INITBITS!();
                } else if !(*state).head.is_null() {
                    (*(*state).head).extra = null_mut();
                }
                (*state).mode = EXTRA;
            }
            #[cfg(not(feature = "no_gzip"))]
            EXTRA => {
                if (*state).flags & 0x0400 != 0 {
                    copy = (*state).length;
                    if copy > have {
                        copy = have;
                    }
                    if copy != 0 {
                        if !(*state).head.is_null() && !(*(*state).head).extra.is_null() {
                            let extra_max = (*(*state).head).extra_max;
                            len = (*(*state).head).extra_len - (*state).length;
                            copy_nonoverlapping(next, (*(*state).head).extra.add(len as usize), (if len + copy > extra_max { extra_max.wrapping_sub(len) } else { copy }) as usize);
                        }
                        if (*state).flags & 0x0200 != 0 && (*state).wrap & 4 != 0 {
                            (*state).check = crc32((*state).check as u32, next, copy) as c_ulong;
                        }
                        have -= copy;
                        next = next.add(copy as usize);
                        (*state).length -= copy;
                    }
                    if (*state).length != 0 {
                        break 'inf_leave;
                    }
                }
                (*state).length = 0;
                (*state).mode = NAME;
            }
            #[cfg(not(feature = "no_gzip"))]
            NAME => {
                if (*state).flags & 0x0800 != 0 {
                    if have == 0 {
                        break 'inf_leave;
                    }
                    copy = 0;
                    loop {
                        len = *next.add(copy as usize) as c_uint;
                        copy += 1;
                        if !(*state).head.is_null() &&
                            !(*(*state).head).name.is_null() &&
                            (*state).length < (*(*state).head).name_max {
                            *(*(*state).head).name.add((*state).length as usize) = len as c_uchar;
                            (*state).length += 1;
                        }
                        if !(len != 0 && copy < have) {
                            break;
                        }
                    }
                    if (*state).flags & 0x0200 != 0 && (*state).wrap & 4 != 0 {
                        (*state).check = crc32((*state).check as u32, next, copy) as c_ulong;
                    }
                    have -= copy;
                    next = next.add(copy as usize);
                    if len != 0 {
                        break 'inf_leave;
                    }
                } else if !(*state).head.is_null() {
                    (*(*state).head).name = null_mut();
                }
                (*state).length = 0;
                (*state).mode = COMMENT;
            }
            #[cfg(not(feature = "no_gzip"))]
            COMMENT => {
                if (*state).flags & 0x1000 != 0 {
                    if have == 0 {
                        break 'inf_leave;
                    }
                    copy = 0;
                    loop {
                        len = *next.add(copy as usize) as c_uint;
                        copy += 1;
                        if !(*state).head.is_null() &&
                            !(*(*state).head).comment.is_null() &&
                            (*state).length < (*(*state).head).comm_max {
                            *(*(*state).head).comment.add((*state).length as usize) = len as c_uchar;
                            (*state).length += 1;
                        }
                        if !(len != 0 && copy < have) {
                            break;
                        }
                    }
                    if (*state).flags & 0x0200 != 0 && (*state).wrap & 4 != 0 {
                        (*state).check = crc32((*state).check as u32, next, copy) as c_ulong;
                    }
                    have -= copy;
                    next = next.add(copy as usize);
                    if len != 0 {
                        break 'inf_leave;
                    }
                } else if !(*state).head.is_null() {
                    (*(*state).head).comment = null_mut();
                }
                (*state).mode = HCRC;
            }
            #[cfg(not(feature = "no_gzip"))]
            HCRC => {
                if (*state).flags & 0x0200 != 0 {
                    NEEDBITS!(16);
                    if (*state).wrap & 4 != 0 && hold as c_ulong != ((*state).check & 0xffff) {
                        (*strm).msg = c"header crc mismatch".as_ptr();
                        (*state).mode = BAD;
                        continue;
                    }
                    INITBITS!();
                }
                if !(*state).head.is_null() {
                    (*(*state).head).hcrc = ((*state).flags >> 9) & 1;
                    (*(*state).head).done = 1;
                }
                (*state).check = crc32(0, null_mut(), 0) as c_ulong;
                (*strm).adler = (*state).check as _;
                (*state).mode = TYPE;
            }
            DICTID => {
                NEEDBITS!(32);
                (*state).check = ZSWAP32!(hold) as c_ulong;
                (*strm).adler = (*state).check as _;
                INITBITS!();
                (*state).mode = DICT;
            }
            DICT => {
                if (*state).havedict == 0 {
                    RESTORE!();
                    return Z_NEED_DICT;
                }
                (*state).check = (functable.get().adler32)(0, null_mut(), 0) as c_ulong;
                (*strm).adler = (*state).check as _;
                (*state).mode = TYPE;
            }
            TYPE | TYPEDO => {
                if (*state).mode == TYPE && (flush == Z_BLOCK || flush == Z_TREES) {
                    break 'inf_leave;
                }
                INFLATE_TYPEDO_HOOK!('inf_leave, strm, flush, ret); /* hook for IBM Z DFLTCC */
                if (*state).last != 0 {
                    BYTEBITS!();
                    (*state).mode = CHECK;
                    continue;
                }
                NEEDBITS!(3);
                (*state).last = BITS!(1) as c_int;
                DROPBITS!(1);
                match BITS!(2) {
                    0 => { /* stored block */
                        Tracev!("inflate:     stored block{}\n", if (*state).last != 0 { " (last)" } else { "" });
                        (*state).mode = STORED;
                    }
                    1 => { /* fixed block */
                        fixedtables(state);
                        Tracev!("inflate:     fixed codes block{}\n", if (*state).last != 0 { " (last)" } else { "" });
                        (*state).mode = LEN_; /* decode codes */
                        if flush == Z_TREES {
                            DROPBITS!(2);
                            break 'inf_leave;
                        }
                    }
                    2 => { /* dynamic block */
                        Tracev!("inflate:     dynamic codes block{}\n", if (*state).last != 0 { " (last)" } else { "" });
                        (*state).mode = TABLE;
                    }
                    _ => {
                        (*strm).msg = c"invalid block type".as_ptr();
                        (*state).mode = BAD;
                    }
                }
                DROPBITS!(2);
            }
            STORED => {
                BYTEBITS!(); /* go to byte boundary */
                NEEDBITS!(32);
                if (hold & 0xffff) != ((hold >> 16) ^ 0xffff) {
                    (*strm).msg = c"invalid stored block lengths".as_ptr();
                    (*state).mode = BAD;
                    continue;
                }
                (*state).length = hold as u16 as u32;
                Tracev!("inflate:       stored length {}\n", (*state).length);
                INITBITS!();
                (*state).mode = COPY_;
                if flush == Z_TREES {
                    break 'inf_leave;
                }
            }
            COPY_ => {
                (*state).mode = COPY;
            }
            COPY => {
                copy = (*state).length;
                if copy != 0 {
                    if copy > have {
                        copy = have;
                    }
                    if copy > left {
                        copy = left;
                    }
                    if copy == 0 {
                        break 'inf_leave;
                    }
                    copy_nonoverlapping(next, put, copy as usize);
                    have -= copy;
                    next = next.add(copy as usize);
                    left -= copy;
                    put = put.add(copy as usize);
                    (*state).length -= copy;
                    continue;
                }
                Tracev!("inflate:       stored end\n");
                (*state).mode = TYPE;
            }
            TABLE => {
                NEEDBITS!(14);
                (*state).nlen = BITS!(5) + 257;
                DROPBITS!(5);
                (*state).ndist = BITS!(5) + 1;
                DROPBITS!(5);
                (*state).ncode = BITS!(4) + 4;
                DROPBITS!(4);
                if cfg!(not(feature = "pkzip_bug_workaround")) && ((*state).nlen > 286 || (*state).ndist > 30) {
                    (*strm).msg = c"too many length or distance symbols".as_ptr();
                    (*state).mode = BAD;
                    continue;
                }
                Tracev!("inflate:       table sizes ok\n");
                (*state).have = 0;
                (*state).mode = LENLENS;
            }
            LENLENS => {
                while (*state).have < (*state).ncode {
                    NEEDBITS!(3);
                    (*state).lens[order[(*state).have as usize] as usize] = BITS!(3) as u16;
                    (*state).have += 1;
                    DROPBITS!(3);
                }
                while (*state).have < 19 {
                    (*state).lens[order[(*state).have as usize] as usize] = 0;
                    (*state).have += 1;
                }
                (*state).next = &raw mut (*state).codes as *mut code;
                (*state).lencode = (*state).next;
                (*state).lenbits = 7;
                ret = zng_inflate_table(CODES, &raw mut (*state).lens as *mut u16, 19, &raw mut (*state).next,
                                    &raw mut (*state).lenbits, &raw mut (*state).work as *mut u16);
                if ret != 0 {
                    (*strm).msg = c"invalid code lengths set".as_ptr();
                    (*state).mode = BAD;
                    continue;
                }
                Tracev!("inflate:       code lengths ok\n");
                (*state).have = 0;
                (*state).mode = CODELENS;
            }
            CODELENS => {
                while (*state).have < (*state).nlen + (*state).ndist {
                    loop {
                        here = *(*state).lencode.add(BITS!((*state).lenbits) as usize);
                        if here.bits as c_uint <= bits {
                            break;
                        }
                        PULLBYTE!();
                    }
                    if here.val < 16 {
                        DROPBITS!(here.bits);
                        (*state).lens[(*state).have as usize] = here.val;
                        (*state).have += 1;
                    } else {
                        if here.val == 16 {
                            NEEDBITS!(here.bits + 2);
                            DROPBITS!(here.bits);
                            if (*state).have == 0 {
                                (*strm).msg = c"invalid bit length repeat".as_ptr();
                                (*state).mode = BAD;
                                break;
                            }
                            len = (*state).lens[(*state).have as usize - 1] as c_uint;
                            copy = 3 + BITS!(2);
                            DROPBITS!(2);
                        } else if here.val == 17 {
                            NEEDBITS!(here.bits + 3);
                            DROPBITS!(here.bits);
                            len = 0;
                            copy = 3 + BITS!(3);
                            DROPBITS!(3);
                        } else {
                            NEEDBITS!(here.bits + 7);
                            DROPBITS!(here.bits);
                            len = 0;
                            copy = 11 + BITS!(7);
                            DROPBITS!(7);
                        }
                        if (*state).have + copy > (*state).nlen + (*state).ndist {
                            (*strm).msg = c"invalid bit length repeat".as_ptr();
                            (*state).mode = BAD;
                            break;
                        }
                        while copy != 0 {
                            copy -= 1;
                            (*state).lens[(*state).have as usize] = len as u16;
                            (*state).have += 1;
                        }
                    }
                }

                /* handle error breaks in while */
                if (*state).mode == BAD {
                    continue;
                }

                /* check for end-of-block code (better have one) */
                if (*state).lens[256] == 0 {
                    (*strm).msg = c"invalid code -- missing end-of-block".as_ptr();
                    (*state).mode = BAD;
                    continue;
                }

                /* build code tables -- note: do not change the lenbits or distbits
                   values here (9 and 6) without reading the comments in inftrees.rs
                   concerning the ENOUGH constants, which depend on those values */
                (*state).next = &raw mut (*state).codes as *mut code;
                (*state).lencode = (*state).next;
                (*state).lenbits = 9;
                ret = zng_inflate_table(LENS, &raw mut (*state).lens as *mut u16, (*state).nlen, &raw mut (*state).next,
                                    &raw mut (*state).lenbits, &raw mut (*state).work as *mut u16);
                if ret != 0 {
                    (*strm).msg = c"invalid literal/lengths set".as_ptr();
                    (*state).mode = BAD;
                    continue;
                }
                (*state).distcode = (*state).next;
                (*state).distbits = 6;
                ret = zng_inflate_table(DISTS, (&raw mut (*state).lens as *mut u16).add((*state).nlen as usize), (*state).ndist,
                                    &raw mut (*state).next, &raw mut (*state).distbits, &raw mut (*state).work as *mut u16);
                if ret != 0 {
                    (*strm).msg = c"invalid distances set".as_ptr();
                    (*state).mode = BAD;
                    continue;
                }
                Tracev!("inflate:       codes ok\n");
                (*state).mode = LEN_;
                if flush == Z_TREES {
                    break 'inf_leave;
                }
            }
            LEN_ => {
                (*state).mode = LEN;
            }
            LEN => {
                if have >= INFLATE_FAST_MIN_HAVE &&
                    left >= INFLATE_FAST_MIN_LEFT {
                    RESTORE!();
                    zng_inflate_fast(strm, out as c_ulong);
                    LOAD!();
                    if (*state).mode == TYPE {
                        (*state).back = -1;
                    }
                    continue;
                }
                (*state).back = 0;
                loop {
                    here = *(*state).lencode.add(BITS!((*state).lenbits) as usize);
                    if here.bits as c_uint <= bits {
                        break;
                    }
                    PULLBYTE!();
                }
                if here.op != 0 && (here.op & 0xf0) == 0 {
                    last = here;
                    loop {
                        here = *(*state).lencode.add(last.val as usize +
                                                     (BITS!(last.bits + last.op) >> last.bits) as usize);
                        if last.bits as c_uint + here.bits as c_uint <= bits {
                            break;
                        }
                        PULLBYTE!();
                    }
                    DROPBITS!(last.bits);
                    (*state).back += last.bits as c_int;
                }
                DROPBITS!(here.bits);
                (*state).back += here.bits as c_int;
                (*state).length = here.val as c_uint;
                if here.op == 0 {
                    Tracecv!(here.val >= 0x20 && here.val < 0x7f, "inflate:         literal '{}'\n", here.val as u8 as char);
                    Tracecv!(here.val < 0x20 || here.val >= 0x7f, "inflate:         literal 0x{:02x}\n", here.val);
                    (*state).mode = LIT;
                    continue;
                }
                if here.op & 32 != 0 {
                    Tracevv!("inflate:         end of block\n");
                    (*state).back = -1;
                    (*state).mode = TYPE;
                    continue;
                }
                if here.op & 64 != 0 {
                    (*strm).msg = c"invalid literal/length code".as_ptr();
                    (*state).mode = BAD;
                    continue;
                }
                (*state).extra = here.op as c_uint & 15;
                (*state).mode = LENEXT;
            }
            LENEXT => {
                if (*state).extra != 0 {
                    NEEDBITS!((*state).extra);
                    (*state).length += BITS!((*state).extra);
                    DROPBITS!((*state).extra);
                    (*state).back += (*state).extra as c_int;
                }
                Tracevv!("inflate:         length {}\n", (*state).length);
                (*state).was = (*state).length;
                (*state).mode = DIST;
            }
            DIST => {
                loop {
                    here = *(*state).distcode.add(BITS!((*state).distbits) as usize);
                    if here.bits as c_uint <= bits {
                        break;
                    }
                    PULLBYTE!();
                }
                if (here.op & 0xf0) == 0 {
                    last = here;
                    loop {
                        here = *(*state).distcode.add(last.val as usize +
                                                      (BITS!(last.bits + last.op) >> last.bits) as usize);
                        if last.bits as c_uint + here.bits as c_uint <= bits {
                            break;
                        }
                        PULLBYTE!();
                    }
                    DROPBITS!(last.bits);
                    (*state).back += last.bits as c_int;
                }
                DROPBITS!(here.bits);
                (*state).back += here.bits as c_int;
                if here.op & 64 != 0 {
                    (*strm).msg = c"invalid distance code".as_ptr();
                    (*state).mode = BAD;
                    continue;
                }
                (*state).offset = here.val as c_uint;
                (*state).extra = here.op as c_uint & 15;
                (*state).mode = DISTEXT;
            }
            DISTEXT => {
                if (*state).extra != 0 {
                    NEEDBITS!((*state).extra);
                    (*state).offset += BITS!((*state).extra);
                    DROPBITS!((*state).extra);
                    (*state).back += (*state).extra as c_int;
                }
                #[cfg(feature = "inflate_strict")]
                if (*state).offset > (*state).dmax {
                    (*strm).msg = c"invalid distance too far back".as_ptr();
                    (*state).mode = BAD;
                    continue;
                }
                Tracevv!("inflate:         distance {}\n", (*state).offset);
                (*state).mode = MATCH;
            }
            MATCH => {
                if left == 0 {
                    break 'inf_leave;
                }
                copy = out - left;
                if (*state).offset > copy { /* copy from window */
                    copy = (*state).offset - copy;
                    if copy > (*state).whave {
                        if (*state).sane != 0 {
                            (*strm).msg = c"invalid distance too far back".as_ptr();
                            (*state).mode = BAD;
                            continue;
                        }
                        #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
                        {
                            Trace!("inflate.rs too far\n");
                            copy -= (*state).whave;
                            if copy > (*state).length {
                                copy = (*state).length;
                            }
                            if copy > left {
                                copy = left;
                            }
                            left -= copy;
                            (*state).length -= copy;
                            loop {
                                *put = 0;
                                put = put.add(1);
                                copy -= 1;
                                if copy == 0 {
                                    break;
                                }
                            }
                            if (*state).length == 0 {
                                (*state).mode = LEN;
                            }
                            continue;
                        }
                    }
                    if copy > (*state).wnext {
                        copy -= (*state).wnext;
                        from = (*state).window.wrapping_add(((*state).wsize - copy) as usize);
                    } else {
                        from = (*state).window.wrapping_add(((*state).wnext - copy) as usize);
                    }
                    if copy > (*state).length {
                        copy = (*state).length;
                    }
                    if copy > left {
                        copy = left;
                    }
                    #[cfg(any(
                        feature = "x86_sse2",
                        all(target_arch = "arm", target_feature = "neon"),
                        all(target_arch = "aarch64", target_vendor = "apple")
                    ))]
                    {
                        put = chunkcopysafe(put, from, copy, put.add(left as usize));
                    }
                    #[cfg(not(any(
                        feature = "x86_sse2",
                        all(target_arch = "arm", target_feature = "neon"),
                        all(target_arch = "aarch64", target_vendor = "apple")
                    )))]
                    if copy >= size_of::<u64>() as c_uint {
                        put = chunk_memcpy(put, from, copy);
                    } else {
                        put = copy_bytes(put, from, copy);
                    }
                } else { /* copy from output */
                    copy = (*state).length;
                    if copy > left {
                        copy = left;
                    }
                    #[cfg(any(
                        feature = "x86_sse2",
                        all(target_arch = "arm", target_feature = "neon"),
                        all(target_arch = "aarch64", target_vendor = "apple")
                    ))]
                    {
                        put = chunkmemsetsafe(put, (*state).offset, copy, left);
                    }
                    #[cfg(not(any(
                        feature = "x86_sse2",
                        all(target_arch = "arm", target_feature = "neon"),
                        all(target_arch = "aarch64", target_vendor = "apple")
                    )))]
                    if copy >= size_of::<u64>() as c_uint {
                        put = chunk_memset(put, put.sub((*state).offset as usize), (*state).offset, copy);
                    } else {
                        put = set_bytes(put, put.sub((*state).offset as usize), (*state).offset, copy);
                    }
                }
                left -= copy;
                (*state).length -= copy;
                if (*state).length == 0 {
                    (*state).mode = LEN;
                }
            }
            LIT => {
                if left == 0 {
                    break 'inf_leave;
                }
                *put = (*state).length as c_uchar;
                put = put.add(1);
                left -= 1;
                (*state).mode = LEN;
            }
            CHECK => {
                if (*state).wrap != 0 {
                    NEEDBITS!(32);
                    out -= left;
                    (*strm).total_out += out as usize;
                    (*state).total += out as c_ulong;
                    if INFLATE_NEED_CHECKSUM!(strm) && (*state).wrap & 4 != 0 && out != 0 {
                        (*state).check = UPDATE!(state, (*state).check, put.sub(out as usize), out);
                        (*strm).adler = (*state).check as _;
                    }
                    out = left;
                    if (*state).wrap & 4 != 0 && (if cfg!(not(feature = "no_gzip")) && (*state).flags != 0 {
                        hold as c_ulong
                    } else {
                        ZSWAP32!(hold) as c_ulong
                    }) != (*state).check {
                        (*strm).msg = c"incorrect data check".as_ptr();
                        (*state).mode = BAD;
                        continue;
                    }
                    INITBITS!();
                    Tracev!("inflate:   check matches trailer\n");
                }
                #[cfg(not(feature = "no_gzip"))]
                {
                    (*state).mode = LENGTH;
                }
                #[cfg(feature = "no_gzip")]
                {
                    (*state).mode = DONE;
                }
            }
            #[cfg(not(feature = "no_gzip"))]
            LENGTH => {
                if (*state).wrap != 0 && (*state).flags != 0 {
                    NEEDBITS!(32);
                    if hold as c_ulong != ((*state).total & 0xffffffff) {
                        (*strm).msg = c"incorrect length check".as_ptr();
                        (*state).mode = BAD;
                        continue;
                    }
                    INITBITS!();
                    Tracev!("inflate:   length matches trailer\n");
                }
                (*state).mode = DONE;
            }
            DONE => {
                ret = Z_STREAM_END;
                break 'inf_leave;
            }
            BAD => {
                ret = Z_DATA_ERROR;
                break 'inf_leave;
            }
            MEM => return Z_MEM_ERROR,
            SYNC => return Z_STREAM_ERROR,
            #[cfg(feature = "no_gzip")]
            _ => return Z_STREAM_ERROR,
        }
    }

    /*
       Return from inflate(), updating the total counts and the check value.
       If there was no progress during the inflate() call, return a buffer
       error.  Call updatewindow() to create and/or update the window state.
       Note: a memory error from inflate() is non-recoverable.
     */
    RESTORE!();
    if INFLATE_NEED_UPDATEWINDOW!(strm) &&
        ((*state).wsize != 0 || (out != (*strm).avail_out && (*state).mode < BAD &&
            ((*state).mode < CHECK || flush != Z_FINISH))) {
        if updatewindow(strm, (*strm).next_out, out - (*strm).avail_out) != 0 {
            (*state).mode = MEM;
            return Z_MEM_ERROR;
        }
    }
    r#in = r#in.wrapping_sub((*strm).avail_in);
    out -= (*strm).avail_out;
    (*strm).total_in += r#in as usize;
    (*strm).total_out += out as usize;
    (*state).total += out as c_ulong;
    if INFLATE_NEED_CHECKSUM!(strm) && (*state).wrap & 4 != 0 && out != 0 {
        (*state).check = UPDATE!(state, (*state).check, (*strm).next_out.sub(out as usize), out);
        (*strm).adler = (*state).check as _;
    }
    (*strm).data_type = (*state).bits as c_int + (if (*state).last != 0 { 64 } else { 0 }) +
        (if (*state).mode == TYPE { 128 } else { 0 }) +
        (if (*state).mode == LEN_ || (*state).mode == COPY_ { 256 } else { 0 });
    if ((r#in == 0 && out == 0) || flush == Z_FINISH) && ret == Z_OK {
        ret = Z_BUF_ERROR;
    }
    ret
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateEnd"))]
pub unsafe extern "C" fn inflateEnd(strm: *mut z_stream) -> c_int {
    let state: *mut inflate_state;
    if inflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    state = (*strm).state as *mut inflate_state;
    if !(*state).window.is_null() {
        ZFREE_WINDOW!(strm, (*state).window);
    }
    ZFREE_STATE!(strm, (*strm).state);
    (*strm).state = null_mut();
    Tracev!("inflate: end\n");
    Z_OK
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateGetDictionary"))]
pub unsafe extern "C" fn inflateGetDictionary(strm: *mut z_stream, dictionary: *mut c_uchar, dictLength: *mut c_uint) -> c_int {
    let state: *mut inflate_state;

    /* check state */
    if inflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    state = (*strm).state as *mut inflate_state;

    /* copy dictionary */
    if (*state).whave != 0 && !dictionary.is_null() {
        copy_nonoverlapping((*state).window.add((*state).wnext as usize), dictionary, (*state).whave.wrapping_sub((*state).wnext) as usize);
        copy_nonoverlapping((*state).window, dictionary.wrapping_add((*state).whave as usize).wrapping_sub((*state).wnext as usize), (*state).wnext as usize);
    }
    if !dictLength.is_null() {
        *dictLength = (*state).whave;
    }
    Z_OK
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateSetDictionary"))]
pub unsafe extern "C" fn inflateSetDictionary(strm: *mut z_stream, dictionary: *const c_uchar, dictLength: c_uint) -> c_int {
    let state: *mut inflate_state;
    let mut dictid: c_ulong;
    let ret: c_int;

    /* check state */
    if inflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    state = (*strm).state as *mut inflate_state;
    if (*state).wrap != 0 && (*state).mode != DICT {
        return Z_STREAM_ERROR;
    }

    /* check for correct dictionary identifier */
    if (*state).mode == DICT {
        dictid = (functable.get().adler32)(0, null_mut(), 0) as c_ulong;
        dictid = (functable.get().adler32)(dictid as u32, dictionary, dictLength as usize) as c_ulong;
        if dictid != (*state).check {
            return Z_DATA_ERROR;
        }
    }

    /* copy dictionary to window using updatewindow(), which will amend the
       existing dictionary if appropriate */
    ret = updatewindow(strm, dictionary.wrapping_add(dictLength as usize), dictLength);
    if ret != 0 {
        (*state).mode = MEM;
        return Z_MEM_ERROR;
    }
    (*state).havedict = 1;
    Tracev!("inflate:   dictionary set\n");
    Z_OK
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateGetHeader"))]
pub unsafe extern "C" fn inflateGetHeader(strm: *mut z_stream, head: gz_headerp) -> c_int {
    let state: *mut inflate_state;

    /* check state */
    if inflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    state = (*strm).state as *mut inflate_state;
    if (*state).wrap & 2 == 0 {
        return Z_STREAM_ERROR;
    }

    /* save header structure */
    (*state).head = head;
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
unsafe fn syncsearch(have: *mut u32, buf: *const c_uchar, len: u32) -> u32 {
    let mut got: u32;
    let mut next: u32;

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

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateSync"))]
pub unsafe extern "C" fn inflateSync(strm: *mut z_stream) -> c_int {
    let mut len: c_uint;              /* number of bytes to look at or looked at */
    let r#in: usize;                  /* temporary to save total_in */
    let out: usize;                   /* temporary to save total_out */
    let mut buf: [c_uchar; 4] = [0; 4]; /* to restore bit buffer to byte string */
    let state: *mut inflate_state;

    /* check parameters */
    if inflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    state = (*strm).state as *mut inflate_state;
    if (*strm).avail_in == 0 && (*state).bits < 8 {
        return Z_BUF_ERROR;
    }

    /* if first time, start search in bit buffer */
    if (*state).mode != SYNC {
        (*state).mode = SYNC;
        (*state).hold <<= (*state).bits & 7;
        (*state).bits -= (*state).bits & 7;
        len = 0;
        while (*state).bits >= 8 {
            buf[len as usize] = (*state).hold as c_uchar;
            len += 1;
            (*state).hold >>= 8;
            (*state).bits -= 8;
        }
        (*state).have = 0;
        syncsearch(&raw mut (*state).have, buf.as_ptr(), len);
    }

    /* search available input */
    len = syncsearch(&raw mut (*state).have, (*strm).next_in, (*strm).avail_in);
    (*strm).avail_in -= len;
    (*strm).next_in = (*strm).next_in.wrapping_add(len as usize);
    (*strm).total_in += len as usize;

    /* return no joy or set up to restart inflate() on a new block */
    if (*state).have != 4 {
        return Z_DATA_ERROR;
    }
    if (*state).mode == HEAD {
        (*state).wrap = 0; /* never processed header, so assume raw */
    }
    r#in = (*strm).total_in;
    out = (*strm).total_out;
    inflateReset(strm);
    (*strm).total_in = r#in;
    (*strm).total_out = out;
    (*state).mode = TYPE;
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
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateSyncPoint"))]
pub unsafe extern "C" fn inflateSyncPoint(strm: *mut z_stream) -> c_int {
    let state: *mut inflate_state;

    if inflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    state = (*strm).state as *mut inflate_state;
    ((*state).mode == STORED && (*state).bits == 0) as c_int
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateCopy"))]
pub unsafe extern "C" fn inflateCopy(dest: *mut z_stream, source: *mut z_stream) -> c_int {
    let state: *mut inflate_state;
    let copy: *mut inflate_state;
    let mut window: *mut c_uchar;
    let wsize: c_uint;

    /* check input */
    if inflateStateCheck(source) || dest.is_null() {
        return Z_STREAM_ERROR;
    }
    state = (*source).state as *mut inflate_state;

    /* allocate space */
    copy = ZALLOC_STATE!(source, 1, size_of::<inflate_state>()) as *mut inflate_state;
    if copy.is_null() {
        return Z_MEM_ERROR;
    }
    window = null_mut();
    if !(*state).window.is_null() {
        window = ZALLOC_WINDOW!(source, 1 << (*state).wbits, size_of::<c_uchar>()) as *mut c_uchar;
        if window.is_null() {
            ZFREE_STATE!(source, copy);
            return Z_MEM_ERROR;
        }
    }

    /* copy state */
    copy_nonoverlapping(source as *const c_uchar, dest as *mut c_uchar, size_of::<z_stream>());
    ZCOPY_STATE!(copy, state, size_of::<inflate_state>());
    (*copy).strm = dest;
    let codes = &raw const (*state).codes as usize;
    let copied = &raw mut (*copy).codes as *mut u8;
    if (*state).lencode >= codes as *const code &&
        (*state).lencode <= (codes as *const code).wrapping_add(ENOUGH - 1) {
        (*copy).lencode = copied.wrapping_add(((*state).lencode as usize).wrapping_sub(codes)) as *const code;
        (*copy).distcode = copied.wrapping_add(((*state).distcode as usize).wrapping_sub(codes)) as *const code;
    }
    (*copy).next = copied.wrapping_add(((*state).next as usize).wrapping_sub(codes)) as *mut code;
    if !window.is_null() {
        wsize = 1 << (*state).wbits;
        copy_nonoverlapping((*state).window, window, wsize as usize);
    }
    (*copy).window = window;
    (*dest).state = copy as *mut internal_state;
    Z_OK
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateUndermine"))]
pub unsafe extern "C" fn inflateUndermine(strm: *mut z_stream, subvert: c_int) -> c_int {
    let state: *mut inflate_state;

    if inflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    state = (*strm).state as *mut inflate_state;
    #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
    {
        (*state).sane = (subvert == 0) as c_int;
        Z_OK
    }
    #[cfg(not(feature = "inflate_allow_invalid_distance_toofar_arrr"))]
    {
        (*state).sane = 1;
        Z_DATA_ERROR
    }
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateValidate"))]
pub unsafe extern "C" fn inflateValidate(strm: *mut z_stream, check: c_int) -> c_int {
    let state: *mut inflate_state;

    if inflateStateCheck(strm) {
        return Z_STREAM_ERROR;
    }
    state = (*strm).state as *mut inflate_state;
    if check != 0 && (*state).wrap != 0 {
        (*state).wrap |= 4;
    } else {
        (*state).wrap &= !4;
    }
    Z_OK
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateMark"))]
pub unsafe extern "C" fn inflateMark(strm: *mut z_stream) -> c_long {
    let state: *mut inflate_state;

    if inflateStateCheck(strm) {
        return -65536;
    }
    INFLATE_MARK_HOOK!(strm); /* hook for IBM Z DFLTCC */
    state = (*strm).state as *mut inflate_state;
    (((*state).back as c_long) << 16) +
        (if (*state).mode == COPY {
            (*state).length
        } else if (*state).mode == MATCH {
            (*state).was - (*state).length
        } else {
            0
        }) as c_long
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_inflateCodesUsed"))]
pub unsafe extern "C" fn inflateCodesUsed(strm: *mut z_stream) -> c_ulong {
    let state: *mut inflate_state;
    if strm.is_null() || (*strm).state.is_null() {
        return c_ulong::MAX;
    }
    state = (*strm).state as *mut inflate_state;
    (*state).next.offset_from(&raw const (*state).codes as *const code) as c_ulong
}
