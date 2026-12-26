/* infback.rs -- inflate using a call-back interface
 * Copyright (C) 1995-2026 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#![deny(unsafe_op_in_unsafe_fn)]

/*
   This code is largely copied from inflate.rs.  Normally either infback.o or
   inflate.o would be linked into an application--not both.  The interface
   with inffast.rs is retained so that optimized assembler-coded versions of
   inflate_fast() can be used with either inflate.rs or infback.rs.
 */

use crate::functable::*;
use crate::inflate::{inflate_mode::*, *};
use crate::inflate_buffers::*;
use crate::inflate_p::*;
use crate::inftrees::{codetype::*, *};
use crate::zutil::*;
use core::ffi::{c_char, c_int, c_uchar, c_uint, c_void};
use core::ptr::{null, null_mut};

/*
   strm provides memory allocation functions in zalloc and zfree, or
   NULL to use the library memory allocation functions.

   windowBits is in the range 8..15, and window is a user-supplied
   window and output buffer that is 2**windowBits bytes.

   This function is hidden in ZLIB_COMPAT builds.
 */
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateBackInit")))]
pub unsafe extern "C" fn inflateBackInit(strm: *mut z_stream, windowBits: i32, window: *mut u8) -> i32 {
    unsafe {
        let state: *mut inflate_state;

        if strm.is_null() || window.is_null() ||
            windowBits < MIN_WBITS || windowBits > MAX_WBITS {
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

        state = (*alloc_bufs).state;
        Tracev!("inflate: allocated\n");

        (*strm).state = state as *mut internal_state;
        (*state).wbits = windowBits as c_uint;
        (*state).wsize = 1 << windowBits;
        (*state).window = inflate_window::new(window, 1 << windowBits);
        (*state).wnext = 0;
        (*state).whave = 0;
        #[cfg(feature = "inflate_strict")]
        {
            (*state).dmax = 32768;
        }
        #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
        {
            (*state).sane = 1;
        }
        Z_OK
    }
}

/* Function used by zlib.h and zlib-ng version 2.0 macros */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateBackInit_")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateBackInit_")))]
pub unsafe extern "C" fn inflateBackInit_(
    strm: *mut z_stream,
    windowBits: i32,
    window: *mut u8,
    version: *const c_char,
    stream_size: i32,
) -> i32 {
    if unsafe { CHECK_VER_STSIZE!(version, stream_size) } {
        return Z_VERSION_ERROR;
    }
    unsafe { inflateBackInit(strm, windowBits, window) }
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
   Z_BUF_ERROR.  strm->next_in can be checked for NULL to see whether it
   was in() or out() that caused in the error.  Otherwise, inflateBack()
   returns Z_STREAM_END on success, Z_DATA_ERROR for an deflate format
   error, or Z_MEM_ERROR if it could not allocate memory for the state.
   inflateBack() can also return Z_STREAM_ERROR if the input parameters
   are not correct, i.e. strm is NULL or the state was not initialized.
 */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateBack")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateBack")))]
pub unsafe extern "C" fn inflateBack(
    strm: *mut z_stream,
    r#in: in_func,
    in_desc: *mut c_void,
    out: out_func,
    out_desc: *mut c_void,
) -> i32 {
    let mut input: inflate_input; /* available input */
    let mut output: inflate_output; /* available output, which is the window */
    let mut hold: u64;          /* bit buffer */
    let mut bits: bits_t;       /* bits in bit buffer */
    let mut copy: c_uint;       /* number of stored or match bytes to copy */
    let mut from: c_uint;       /* where to copy match bytes from in the window */
    let mut here: code;         /* current decoding table entry */
    let mut last: code;         /* parent table entry */
    let mut len: c_uint;        /* length to copy for repeats, bits to drop */
    let mut ret: i32;           /* return code */
    static order: [u16; 19] = /* permutation of code lengths */
        [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

    bit_macros!($, hold, bits);

    /* Check that the strm exists, that the state was initialized, and that
       both callbacks are provided: a NULL callback is called through as soon
       as input runs out or the window fills. */
    if strm.is_null() || unsafe { (*strm).state.is_null() } || r#in.is_none() || out.is_none() {
        return Z_STREAM_ERROR;
    }
    let strm_ptr: *mut z_stream = strm;
    let state_ptr: *mut inflate_state = unsafe { (*strm).state as *mut inflate_state };
    let mut strm: &mut z_stream = unsafe { &mut *strm_ptr };
    let mut state: &mut inflate_state = unsafe { &mut *state_ptr };
    state_macros!(strm, state, input, output, hold, bits);

    /* Reset the state */
    strm.msg = null();
    state.mode = TYPE;
    state.last = 0;
    state.whave = 0;
    input = unsafe { inflate_input::new(strm.next_in, if !strm.next_in.is_null() { strm.avail_in } else { 0 }) };
    hold = 0;
    bits = 0;
    output = unsafe { inflate_output::new(state.window.data(), state.wsize) };

    /* Inflate until end of block marked as last */
    'inf_leave: loop {
        /*
           Private macros for inflateBack()
           Look in inflate_p.rs for macros shared with inflate()
        */

        /* The callbacks may use the stream themselves, so take the references again. Borrowing the
           state first makes it an error to keep a reference into the state across a callback. */
        macro_rules! AFTER_CALLBACK {
            () => {
                let _: &mut inflate_state = &mut *state;
                strm = unsafe { &mut *strm_ptr };
                state = unsafe { &mut *state_ptr };
            };
        }

        /* Assure that some input is available.  If input is requested, but denied,
           then return a Z_BUF_ERROR from inflateBack(). */
        macro_rules! PULL {
            () => {
                if input.have() == 0 {
                    let mut next: *const c_uchar = input.next();
                    let have: c_uint = unsafe { r#in.unwrap()(in_desc, &raw mut next) };
                    AFTER_CALLBACK!();
                    input = unsafe { inflate_input::new(if have != 0 { next } else { null() }, have) };
                    if have == 0 {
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
                let Some(byte) = input.byte() else {
                    unreachable!();
                };
                hold += (byte as u64) << bits;
                bits += 8;
            };
        }

        /* Assure that some output space is available, by writing out the window
           if it's full.  If the write fails, return from inflateBack() with a
           Z_BUF_ERROR. */
        macro_rules! ROOM {
            () => {
                if output.left() == 0 {
                    output.rewind();
                    unsafe { state.window.wrote(state.wsize) };
                    state.whave = state.wsize;
                    let failed: bool = unsafe { out.unwrap()(out_desc, state.window.data(), state.wsize) } != 0;
                    AFTER_CALLBACK!();
                    if failed {
                        ret = Z_BUF_ERROR;
                        break 'inf_leave;
                    }
                }
            };
        }

        match state.mode {
            TYPE => {
                /* determine and dispatch block type */
                if state.last != 0 {
                    BYTEBITS!();
                    state.mode = DONE;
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
                        state.mode = LEN; /* decode codes */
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

                /* copy stored block from input to output */
                while state.length != 0 {
                    copy = state.length;
                    PULL!();
                    ROOM!();
                    copy = MIN!(copy, input.have());
                    copy = MIN!(copy, output.left());
                    output.write(input.take(copy));
                    state.length -= copy;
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

                /* get code length code lengths (not a typo) */
                while state.have < state.ncode {
                    NEEDBITS!(3);
                    state.dynamic.set().lens[order[state.have as usize] as usize] = BITS!(3) as u16;
                    state.have += 1;
                    DROPBITS!(3);
                }
                while state.have < 19 {
                    state.dynamic.set().lens[order[state.have as usize] as usize] = 0;
                    state.have += 1;
                }
                let tables: &mut inflate_tables = state.dynamic.set();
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

                /* get length and distance code code lengths */
                while state.have < state.nlen + state.ndist {
                    loop {
                        here = state.dynamic.codes()[BITS!(state.lenbits) as usize];
                        if here.bits as bits_t <= bits {
                            break;
                        }
                        PULLBYTE!();
                    }
                    if here.val < 16 {
                        DROPBITS!(here.bits);
                        state.dynamic.set().lens[state.have as usize] = here.val;
                        state.have += 1;
                    } else {
                        if here.val == 16 {
                            NEEDBITS!(here.bits + 2);
                            DROPBITS!(here.bits);
                            if state.have == 0 {
                                SET_BAD!(state, strm, c"invalid bit length repeat");
                                break;
                            }
                            len = state.dynamic.set().lens[state.have as usize - 1] as c_uint;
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
                            state.dynamic.set().lens[state.have as usize] = len as u16;
                            state.have += 1;
                        }
                    }
                }

                /* handle error breaks in while */
                if state.mode == BAD {
                    continue;
                }

                /* check for end-of-block code (better have one) */
                let tables: &mut inflate_tables = state.dynamic.set();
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
                state.mode = LEN;
            }

            LEN => {
                /* use inflate_fast() if we have enough input and output */
                if input.have() >= INFLATE_FAST_MIN_HAVE && output.left() >= INFLATE_FAST_MIN_SAFE {
                    state.hold = hold;
                    state.bits = bits as c_uint;
                    /* inflateBack() writes directly into the window, so out and window
                       always overlap. Use the safe variant, whose chunk copy functions
                       never overwrite window data needed by future back-references. */
                    unsafe { FUNCTABLE_CALL!(inflate_fast_safe)(strm, state, &mut input, &mut output) };
                    LOAD!();
                    RESTORE!();
                    continue;
                }

                /* get a literal, length, or end-of-block code */
                loop {
                    here = CODE_TABLES!(state).0.first(hold);
                    if CODE_BITS!(here) <= bits as c_uint {
                        break;
                    }
                    PULLBYTE!();
                }
                if here.op != 0 && (here.op & 0xf0) == 0 {
                    last = here;
                    let last_bits: c_uint = CODE_BITS!(last);
                    loop {
                        here = CODE_TABLES!(state).0.second(last.val as usize + (BITS!(last_bits + (last.op & 15) as c_uint) >> last_bits) as usize);
                        if last_bits + CODE_BITS!(here) <= bits as c_uint {
                            break;
                        }
                        PULLBYTE!();
                    }
                    DROPBITS!(last_bits);
                }
                DROPBITS!(CODE_BITS!(here));
                state.length = here.val as c_uint;

                /* process literal */
                if here.op == 0 {
                    TRACE_LITERAL!(here.val);
                    ROOM!();
                    output.put(state.length as c_uchar);
                    state.mode = LEN;
                    continue;
                }

                /* process end of block */
                if here.op & 32 != 0 {
                    TRACE_END_OF_BLOCK!();
                    state.mode = TYPE;
                    continue;
                }

                /* invalid code */
                if here.op & 64 != 0 {
                    SET_BAD!(state, strm, c"invalid literal/length code");
                    continue;
                }

                /* length code -- get extra bits, if any */
                state.extra = CODE_EXTRA!(here);
                if state.extra != 0 {
                    NEEDBITS!(state.extra);
                    state.length += BITS!(state.extra) as u32;
                    DROPBITS!(state.extra);
                }
                TRACE_LENGTH!(state.length);

                /* get distance code */
                loop {
                    here = CODE_TABLES!(state).1.first(hold);
                    if CODE_BITS!(here) <= bits as c_uint {
                        break;
                    }
                    PULLBYTE!();
                }
                if (here.op & 0xf0) == 0 {
                    last = here;
                    let last_bits: c_uint = CODE_BITS!(last);
                    loop {
                        here = CODE_TABLES!(state).1.second(last.val as usize + (BITS!(last_bits + (last.op & 15) as c_uint) >> last_bits) as usize);
                        if last_bits + CODE_BITS!(here) <= bits as c_uint {
                            break;
                        }
                        PULLBYTE!();
                    }
                    DROPBITS!(last_bits);
                }
                DROPBITS!(CODE_BITS!(here));
                if here.op & 64 != 0 {
                    SET_BAD!(state, strm, c"invalid distance code");
                    continue;
                }
                state.offset = here.val as c_uint;
                state.extra = CODE_EXTRA!(here);

                /* get distance extra bits, if any */
                if state.extra != 0 {
                    NEEDBITS!(state.extra);
                    state.offset += BITS!(state.extra) as c_uint;
                    DROPBITS!(state.extra);
                }
                if state.offset > state.wsize - (if state.whave < state.wsize { output.left() } else { 0 }) {
                    SET_BAD!(state, strm, c"invalid distance too far back");
                    continue;
                }
                TRACE_DISTANCE!(state.offset);

                /* copy match from window to output */
                loop {
                    ROOM!();
                    copy = state.wsize - state.offset;
                    if copy < output.left() {
                        from = output.written() + copy;
                        copy = MIN!(output.left() - copy, state.length);
                        output.copy_window(&state.window, from, copy);
                    } else {
                        copy = MIN!(output.left(), state.length);
                        output.copy_exact_match(state.offset, copy);
                    }
                    state.length -= copy;
                    if state.length == 0 {
                        break;
                    }
                }
            }

            MATCH => {
                /* Copy back-reference that inflate_fast() could not complete due to
                   insufficient output space. state->length and state->offset were set
                   by the safe_mode MATCH bailout in inflate_fast(), which bails out
                   before validating the distance, so check it here. */
                if state.offset > state.wsize - (if state.whave < state.wsize { output.left() } else { 0 }) {
                    SET_BAD!(state, strm, c"invalid distance too far back");
                    continue;
                }
                loop {
                    ROOM!();
                    copy = state.wsize - state.offset;
                    if copy < output.left() {
                        from = output.written() + copy;
                        copy = MIN!(output.left() - copy, state.length);
                        output.copy_window(&state.window, from, copy);
                    } else {
                        copy = MIN!(output.left(), state.length);
                        output.copy_match(state.offset, copy);
                    }
                    state.length -= copy;
                    if state.length == 0 {
                        break;
                    }
                }
                state.mode = LEN;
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

            _ => { /* can't happen, but makes compilers happy */
                ret = Z_STREAM_ERROR;
                break 'inf_leave;
            }
        }
    }

    /* Write leftover output and return unused input */
    if output.written() != 0 {
        if unsafe { out.unwrap()(out_desc, state.window.data(), output.written()) } != 0 && ret == Z_STREAM_END {
            ret = Z_BUF_ERROR;
        }
        strm = unsafe { &mut *strm_ptr };
    }
    strm.next_in = input.next();
    strm.avail_in = input.have();
    ret
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("inflateBackEnd")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_inflateBackEnd")))]
pub unsafe extern "C" fn inflateBackEnd(strm: *mut z_stream) -> i32 {
    if strm.is_null() || unsafe { (*strm).state.is_null() || (*strm).zfree.is_none() } {
        return Z_STREAM_ERROR;
    }

    /* Free allocated buffers */
    unsafe { free_inflate(strm) };

    Tracev!("inflate: end\n");
    Z_OK
}
