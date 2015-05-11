/* infback.rs -- inflate using a call-back interface
 * Copyright (C) 1995-2011 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/*
   This code is largely copied from inflate.rs.  Normally either infback.o or
   inflate.o would be linked into an application--not both.  The interface
   with inffast.rs is retained so that optimized assembler-coded versions of
   inflate_fast() can be used with either inflate.rs or infback.rs.
 */

use crate::inffast::*;
#[cfg(not(feature = "buildfixed"))]
use crate::inffixed::*;
use crate::inflate::{inflate_mode::*, *};
use crate::inftrees::{codetype::*, *};
use crate::zutil::*;
use core::ffi::{c_char, c_int, c_uchar, c_uint, c_ulong, c_ushort, c_void};
use core::ptr::{copy_nonoverlapping, null_mut};

/*
   strm provides memory allocation functions in zalloc and zfree, or
   Z_NULL to use the library memory allocation functions.

   windowBits is in the range 8..15, and window is a user-supplied
   window and output buffer that is 2**windowBits bytes.
 */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflateBackInit_(
    strm: *mut z_stream,
    windowBits: c_int,
    window: *mut c_uchar,
    version: *const c_char,
    stream_size: c_int,
) -> c_int {
    let state: *mut inflate_state;

    if version.is_null() || *version != *ZLIB_VERSION.as_ptr() ||
        stream_size != size_of::<z_stream>() as c_int {
        return Z_VERSION_ERROR;
    }
    if strm.is_null() || window.is_null() ||
        windowBits < 8 || windowBits > 15 {
        return Z_STREAM_ERROR;
    }
    (*strm).msg = null_mut(); /* in case we return an error */
    if (*strm).zalloc.is_none() {
        #[cfg(feature = "z_solo")]
        return Z_STREAM_ERROR;
        #[cfg(not(feature = "z_solo"))]
        {
            (*strm).zalloc = Some(zcalloc);
            (*strm).opaque = null_mut();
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
    state = ZALLOC!(strm, 1, size_of::<inflate_state>()) as *mut inflate_state;
    if state.is_null() {
        return Z_MEM_ERROR;
    }
    Tracev!("inflate: allocated\n");
    (*strm).state = state as *mut internal_state;
    (*state).dmax = 32768;
    (*state).wbits = windowBits as c_uint;
    (*state).wsize = 1 << windowBits;
    (*state).window = window;
    (*state).wnext = 0;
    (*state).whave = 0;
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
            let lens = &raw mut (*state).lens as *mut c_ushort;
            let work = &raw mut (*state).work as *mut c_ushort;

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
            inflate_table(LENS, lens, 288, &raw mut next, &raw mut bits, work);

            /* distance table */
            sym = 0;
            while sym < 32 {
                *lens.add(sym) = 5;
                sym += 1;
            }
            distfix = next;
            bits = 5;
            inflate_table(DISTS, lens, 32, &raw mut next, &raw mut bits, work);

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
   strm provides the memory allocation functions and window buffer on input,
   and provides information on the unused input on return.  For Z_DATA_ERROR
   returns, strm will also provide an error message.

   in() and out() are the call-back input and output functions.  When
   inflateBack() needs more input, it calls in().  When inflateBack() has
   filled the window with output, or when it completes with data in the
   window, it calls out() to write out the data.  The application must not
   change the provided input until in() is called again or inflateBack()
   returns.  The application must not change the window/output buffer until
   inflateBack() returns.

   in() and out() are called with a descriptor parameter provided in the
   inflateBack() call.  This parameter can be a structure that provides the
   information required to do the read or write, as well as accumulated
   information on the input and output such as totals and check values.

   in() should return zero on failure.  out() should return non-zero on
   failure.  If either in() or out() fails, than inflateBack() returns a
   Z_BUF_ERROR.  strm->next_in can be checked for Z_NULL to see whether it
   was in() or out() that caused in the error.  Otherwise,  inflateBack()
   returns Z_STREAM_END on success, Z_DATA_ERROR for an deflate format
   error, or Z_MEM_ERROR if it could not allocate memory for the state.
   inflateBack() can also return Z_STREAM_ERROR if the input parameters
   are not correct, i.e. strm is Z_NULL or the state was not initialized.
 */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflateBack(
    strm: *mut z_stream,
    r#in: in_func,
    in_desc: *mut c_void,
    out: out_func,
    out_desc: *mut c_void,
) -> c_int {
    let state: *mut inflate_state;
    let mut next: *mut c_uchar; /* next input */
    let mut put: *mut c_uchar;  /* next output */
    let mut have: c_uint;       /* available input */
    let mut left: c_uint;       /* available output */
    let mut hold: c_ulong;      /* bit buffer */
    let mut bits: c_uint;       /* bits in bit buffer */
    let mut copy: c_uint;       /* number of stored or match bytes to copy */
    let mut from: *mut c_uchar; /* where to copy match bytes from */
    let mut here: code;         /* current decoding table entry */
    let mut last: code;         /* parent table entry */
    let mut len: c_uint;        /* length to copy for repeats, bits to drop */
    let mut ret: c_int;         /* return code */
    static order: [c_ushort; 19] = /* permutation of code lengths */
        [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

    /* Macros for inflateBack(): */

    /* Load returned state from inflate_fast() */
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

    /* Set state from registers for inflate_fast() */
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
            (hold as c_uint & ((1 << ($n)) - 1))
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

    /* Check that the strm exists and that the state was initialized */
    if strm.is_null() || (*strm).state.is_null() {
        return Z_STREAM_ERROR;
    }
    state = (*strm).state as *mut inflate_state;

    /* Reset the state */
    (*strm).msg = null_mut();
    (*state).mode = TYPE;
    (*state).last = 0;
    (*state).whave = 0;
    next = (*strm).next_in;
    have = if !next.is_null() { (*strm).avail_in } else { 0 };
    hold = 0;
    bits = 0;
    put = (*state).window;
    left = (*state).wsize;

    /* Inflate until end of block marked as last */
    'inf_leave: loop {
        /* Assure that some input is available.  If input is requested, but denied,
           then return a Z_BUF_ERROR from inflateBack(). */
        macro_rules! PULL {
            () => {
                if have == 0 {
                    have = r#in.unwrap()(in_desc, &raw mut next);
                    if have == 0 {
                        next = null_mut();
                        ret = Z_BUF_ERROR;
                        break 'inf_leave;
                    }
                }
            };
        }

        /* Get a byte of input into the bit accumulator, or return from inflateBack()
           with an error if there is no input available. */
        macro_rules! PULLBYTE {
            () => {
                PULL!();
                have -= 1;
                hold += (*next as c_ulong) << bits;
                next = next.add(1);
                bits += 8;
            };
        }

        /* Assure that there are at least n bits in the bit accumulator.  If there is
           not enough available input to do that, then return from inflateBack() with
           an error. */
        macro_rules! NEEDBITS {
            ($n:expr) => {
                while bits < ($n) as c_uint {
                    PULLBYTE!();
                }
            };
        }

        /* Assure that some output space is available, by writing out the window
           if it's full.  If the write fails, return from inflateBack() with a
           Z_BUF_ERROR. */
        macro_rules! ROOM {
            () => {
                if left == 0 {
                    put = (*state).window;
                    left = (*state).wsize;
                    (*state).whave = left;
                    if out.unwrap()(out_desc, put, left) != 0 {
                        ret = Z_BUF_ERROR;
                        break 'inf_leave;
                    }
                }
            };
        }

        match (*state).mode {
            TYPE => {
                /* determine and dispatch block type */
                if (*state).last != 0 {
                    BYTEBITS!();
                    (*state).mode = DONE;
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
                        (*state).mode = LEN; /* decode codes */
                    }
                    2 => { /* dynamic block */
                        Tracev!("inflate:     dynamic codes block{}\n", if (*state).last != 0 { " (last)" } else { "" });
                        (*state).mode = TABLE;
                    }
                    _ => {
                        (*strm).msg = c"invalid block type".as_ptr().cast_mut();
                        (*state).mode = BAD;
                    }
                }
                DROPBITS!(2);
            }

            STORED => {
                /* get and verify stored block length */
                BYTEBITS!(); /* go to byte boundary */
                NEEDBITS!(32);
                if (hold & 0xffff) != ((hold >> 16) ^ 0xffff) {
                    (*strm).msg = c"invalid stored block lengths".as_ptr().cast_mut();
                    (*state).mode = BAD;
                    continue;
                }
                (*state).length = hold as c_uint & 0xffff;
                Tracev!("inflate:       stored length {}\n", (*state).length);
                INITBITS!();

                /* copy stored block from input to output */
                while (*state).length != 0 {
                    copy = (*state).length;
                    PULL!();
                    ROOM!();
                    if copy > have {
                        copy = have;
                    }
                    if copy > left {
                        copy = left;
                    }
                    copy_nonoverlapping(next, put, copy as usize);
                    have -= copy;
                    next = next.add(copy as usize);
                    left -= copy;
                    put = put.add(copy as usize);
                    (*state).length -= copy;
                }
                Tracev!("inflate:       stored end\n");
                (*state).mode = TYPE;
            }

            TABLE => {
                /* get dynamic table entries descriptor */
                NEEDBITS!(14);
                (*state).nlen = BITS!(5) + 257;
                DROPBITS!(5);
                (*state).ndist = BITS!(5) + 1;
                DROPBITS!(5);
                (*state).ncode = BITS!(4) + 4;
                DROPBITS!(4);
                if cfg!(not(feature = "pkzip_bug_workaround")) && ((*state).nlen > 286 || (*state).ndist > 30) {
                    (*strm).msg = c"too many length or distance symbols".as_ptr().cast_mut();
                    (*state).mode = BAD;
                    continue;
                }
                Tracev!("inflate:       table sizes ok\n");

                /* get code length code lengths (not a typo) */
                (*state).have = 0;
                while (*state).have < (*state).ncode {
                    NEEDBITS!(3);
                    (*state).lens[order[(*state).have as usize] as usize] = BITS!(3) as c_ushort;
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
                ret = inflate_table(CODES, &raw mut (*state).lens as *mut c_ushort, 19, &raw mut (*state).next,
                                    &raw mut (*state).lenbits, &raw mut (*state).work as *mut c_ushort);
                if ret != 0 {
                    (*strm).msg = c"invalid code lengths set".as_ptr().cast_mut();
                    (*state).mode = BAD;
                    continue;
                }
                Tracev!("inflate:       code lengths ok\n");

                /* get length and distance code code lengths */
                (*state).have = 0;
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
                                (*strm).msg = c"invalid bit length repeat".as_ptr().cast_mut();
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
                            (*strm).msg = c"invalid bit length repeat".as_ptr().cast_mut();
                            (*state).mode = BAD;
                            break;
                        }
                        while copy != 0 {
                            copy -= 1;
                            (*state).lens[(*state).have as usize] = len as c_ushort;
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
                    (*strm).msg = c"invalid code -- missing end-of-block".as_ptr().cast_mut();
                    (*state).mode = BAD;
                    continue;
                }

                /* build code tables -- note: do not change the lenbits or distbits
                   values here (9 and 6) without reading the comments in inftrees.rs
                   concerning the ENOUGH constants, which depend on those values */
                (*state).next = &raw mut (*state).codes as *mut code;
                (*state).lencode = (*state).next;
                (*state).lenbits = 9;
                ret = inflate_table(LENS, &raw mut (*state).lens as *mut c_ushort, (*state).nlen, &raw mut (*state).next,
                                    &raw mut (*state).lenbits, &raw mut (*state).work as *mut c_ushort);
                if ret != 0 {
                    (*strm).msg = c"invalid literal/lengths set".as_ptr().cast_mut();
                    (*state).mode = BAD;
                    continue;
                }
                (*state).distcode = (*state).next;
                (*state).distbits = 6;
                ret = inflate_table(DISTS, (&raw mut (*state).lens as *mut c_ushort).add((*state).nlen as usize), (*state).ndist,
                                    &raw mut (*state).next, &raw mut (*state).distbits, &raw mut (*state).work as *mut c_ushort);
                if ret != 0 {
                    (*strm).msg = c"invalid distances set".as_ptr().cast_mut();
                    (*state).mode = BAD;
                    continue;
                }
                Tracev!("inflate:       codes ok\n");
                (*state).mode = LEN;
            }

            LEN => {
                /* use inflate_fast() if we have enough input and output */
                if have >= 6 && left >= 258 {
                    RESTORE!();
                    if (*state).whave < (*state).wsize {
                        (*state).whave = (*state).wsize - left;
                    }
                    inflate_fast(strm, (*state).wsize);
                    LOAD!();
                    continue;
                }

                /* get a literal, length, or end-of-block code */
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
                }
                DROPBITS!(here.bits);
                (*state).length = here.val as c_uint;

                /* process literal */
                if here.op == 0 {
                    Tracecv!(here.val >= 0x20 && here.val < 0x7f, "inflate:         literal '{}'\n", here.val as u8 as char);
                    Tracecv!(here.val < 0x20 || here.val >= 0x7f, "inflate:         literal 0x{:02x}\n", here.val);
                    ROOM!();
                    *put = (*state).length as c_uchar;
                    put = put.add(1);
                    left -= 1;
                    (*state).mode = LEN;
                    continue;
                }

                /* process end of block */
                if here.op & 32 != 0 {
                    Tracevv!("inflate:         end of block\n");
                    (*state).mode = TYPE;
                    continue;
                }

                /* invalid code */
                if here.op & 64 != 0 {
                    (*strm).msg = c"invalid literal/length code".as_ptr().cast_mut();
                    (*state).mode = BAD;
                    continue;
                }

                /* length code -- get extra bits, if any */
                (*state).extra = here.op as c_uint & 15;
                if (*state).extra != 0 {
                    NEEDBITS!((*state).extra);
                    (*state).length += BITS!((*state).extra);
                    DROPBITS!((*state).extra);
                }
                Tracevv!("inflate:         length {}\n", (*state).length);

                /* get distance code */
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
                }
                DROPBITS!(here.bits);
                if here.op & 64 != 0 {
                    (*strm).msg = c"invalid distance code".as_ptr().cast_mut();
                    (*state).mode = BAD;
                    continue;
                }
                (*state).offset = here.val as c_uint;

                /* get distance extra bits, if any */
                (*state).extra = here.op as c_uint & 15;
                if (*state).extra != 0 {
                    NEEDBITS!((*state).extra);
                    (*state).offset += BITS!((*state).extra);
                    DROPBITS!((*state).extra);
                }
                if (*state).offset > (*state).wsize - (if (*state).whave < (*state).wsize { left } else { 0 }) {
                    (*strm).msg = c"invalid distance too far back".as_ptr().cast_mut();
                    (*state).mode = BAD;
                    continue;
                }
                Tracevv!("inflate:         distance {}\n", (*state).offset);

                /* copy match from window to output */
                loop {
                    ROOM!();
                    copy = (*state).wsize - (*state).offset;
                    if copy < left {
                        from = put.wrapping_add(copy as usize);
                        copy = left - copy;
                    } else {
                        from = put.wrapping_sub((*state).offset as usize);
                        copy = left;
                    }
                    if copy > (*state).length {
                        copy = (*state).length;
                    }
                    (*state).length -= copy;
                    left -= copy;
                    loop {
                        *put = *from;
                        put = put.add(1);
                        from = from.add(1);
                        copy -= 1;
                        if copy == 0 {
                            break;
                        }
                    }
                    if (*state).length == 0 {
                        break;
                    }
                }
            }

            DONE => {
                /* inflate stream terminated properly -- write leftover output */
                ret = Z_STREAM_END;
                if left < (*state).wsize {
                    if out.unwrap()(out_desc, (*state).window, (*state).wsize - left) != 0 {
                        ret = Z_BUF_ERROR;
                    }
                }
                break 'inf_leave;
            }

            BAD => {
                ret = Z_DATA_ERROR;
                break 'inf_leave;
            }

            _ => { /* can't happen, but makes compilers happy */
                ret = Z_STREAM_ERROR;
                break 'inf_leave;
            }
        }
    }

    /* Return unused input */
    (*strm).next_in = next;
    (*strm).avail_in = have;
    ret
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflateBackEnd(strm: *mut z_stream) -> c_int {
    if strm.is_null() || (*strm).state.is_null() || (*strm).zfree.is_none() {
        return Z_STREAM_ERROR;
    }
    ZFREE!(strm, (*strm).state);
    (*strm).state = null_mut();
    Tracev!("inflate: end\n");
    Z_OK
}
