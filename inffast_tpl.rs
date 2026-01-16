/* inffast.rs -- fast decoding
 * Copyright (C) 1995-2017 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* The first argument is a dollar sign. */
macro_rules! inffast_tpl {
    ($d:tt, $HAVE_MASKED_READWRITE:tt, $(#[$target:meta])* $INFLATE_FAST:ident, $CHUNKSIZE:ident, $CHUNKCOPY:ident, $CHUNKUNROLL:ident, $CHUNKMEMSET:ident) => {
        /*
           Decode literal, length, and distance codes and write out the resulting
           literal and match bytes until either not enough input or output is
           available, an end-of-block is encountered, or a data error is encountered.
           When large enough input and output buffers are supplied to inflate(), for
           example, a 16K input buffer and a 64K output buffer, more than 95% of the
           inflate execution time is spent in this routine.

           Entry assumptions:

                state->mode == LEN
                strm->avail_in >= INFLATE_FAST_MIN_HAVE
                strm->avail_out >= INFLATE_FAST_MIN_LEFT
                start >= strm->avail_out
                state->bits < 8

           On return, state->mode is one of:

                LEN -- ran out of enough output space or enough available input
                TYPE -- reached end of block code, inflate() to interpret next block
                BAD -- error in block data

           Notes:

            - The maximum input bits used by a length/distance pair is 15 bits for the
              length code, 5 bits for the length extra, 15 bits for the distance code,
              and 13 bits for the distance extra.  This totals 48 bits, or six bytes.
              Therefore if strm->avail_in >= 6, then there is enough input to avoid
              checking for available input while decoding.

            - On some architectures, it can be significantly faster (e.g. up to 1.2x
              faster on x86_64) to load from strm->next_in 64 bits, or 8 bytes, at a
              time, so INFLATE_FAST_MIN_HAVE == 8.

            - The maximum bytes that a single length/distance pair can output is 258
              bytes, which is the maximum length that can be coded.  inflate_fast()
              requires strm->avail_out >= 258 for each loop to avoid checking for
              output space.
         */
        $(#[$target])*
        pub unsafe fn $INFLATE_FAST(strm: *mut z_stream, start: u32) {
            /* start: inflate()'s starting value for strm->avail_out */
            let state: *mut inflate_state;
            let mut r#in: *const c_uchar; /* local strm->next_in */
            let last: *const c_uchar;     /* have enough input while in < last */
            let mut out: *mut c_uchar;  /* local strm->next_out */
            let beg: *mut c_uchar;      /* inflate()'s initial strm->next_out */
            let end: *mut c_uchar;      /* while out < end, enough space available */
            let safe: *mut c_uchar;     /* can use chunkcopy provided out < safe */
            let window: *mut c_uchar;   /* allocated sliding window, if wsize != 0 */
            let wsize: c_uint;          /* window size or zero if not using window */
            let whave: c_uint;          /* valid bytes in the window */
            let wnext: c_uint;          /* window write index */

            /* hold is a local copy of strm->hold. By default, hold satisfies the same
               invariants that strm->hold does, namely that (hold >> bits) == 0. This
               invariant is kept by loading bits into hold one byte at a time, like:

               hold |= next_byte_of_input << bits; in++; bits += 8;

               If we need to ensure that bits >= 15 then this code snippet is simply
               repeated. Over one iteration of the outermost do/while loop, this
               happens up to six times (48 bits of input), as described in the NOTES
               above.

               However, on some little endian architectures, it can be significantly
               faster to load 64 bits once instead of 8 bits six times:

               if (bits <= 16) {
                 hold |= next_8_bytes_of_input << bits; in += 6; bits += 48;
               }

               Unlike the simpler one byte load, shifting the next_8_bytes_of_input
               by bits will overflow and lose those high bits, up to 2 bytes' worth.
               The conservative estimate is therefore that we have read only 6 bytes
               (48 bits). Again, as per the NOTES above, 48 bits is sufficient for the
               rest of the iteration, and we will not need to load another 8 bytes.

               Inside this function, we no longer satisfy (hold >> bits) == 0, but
               this is not problematic, even if that overflow does not land on an 8 bit
               byte boundary. Those excess bits will eventually shift down lower as the
               Huffman decoder consumes input, and when new input bits need to be loaded
               into the bits variable, the same input bits will be or'ed over those
               existing bits. A bitwise or is idempotent: (a | b | b) equals (a | b).
               Note that we therefore write that load operation as "hold |= etc" and not
               "hold += etc".

               Outside that loop, at the end of the function, hold is bitwise and'ed
               with (1<<bits)-1 to drop those excess bits so that, on function exit, we
               keep the invariant that (state->hold >> state->bits) == 0.
            */
            let mut bits: bits_t;       /* local strm->bits */
            let mut hold: u64;          /* local strm->hold */
            let lmask: c_uint;          /* mask for first level of length codes */
            let dmask: c_uint;          /* mask for first level of distance codes */
            let lcode: *const code;     /* local strm->lencode */
            let dcode: *const code;     /* local strm->distcode */
            let mut here: code;         /* retrieved table entry */
            let mut op: c_uint;         /* code bits, operation, extra bits, or */
                                        /*  window position, window bytes to copy */
            let mut len: c_uint;        /* match length, unused bytes */
            let mut from: *mut c_uchar; /* where to copy match from */
            let mut dist: c_uint;       /* match distance */
            let extra_safe: bool;       /* copy chunks safely in all cases */

            bit_macros!($d, hold, bits);

            /* copy state to local variables */
            state = (*strm).state as *mut inflate_state;
            r#in = (*strm).next_in;
            last = r#in.wrapping_add(((*strm).avail_in - (INFLATE_FAST_MIN_HAVE - 1)) as usize);
            out = (*strm).next_out;
            beg = out.wrapping_sub((start - (*strm).avail_out) as usize);
            end = out.wrapping_add(((*strm).avail_out - (INFLATE_FAST_MIN_LEFT - 1)) as usize);
            safe = out.wrapping_add((*strm).avail_out as usize);
            wsize = (*state).wsize;
            whave = (*state).whave;
            wnext = (*state).wnext;
            window = (*state).window;
            hold = (*state).hold;
            bits = (*state).bits as bits_t;
            lcode = (*state).lencode;
            dcode = (*state).distcode;
            lmask = (1 << (*state).lenbits) - 1;
            dmask = (1 << (*state).distbits) - 1;

            /* Detect if out and window point to the same memory allocation. In this instance it is
               necessary to use safe chunk copy functions to prevent overwriting the window. If the
               window is overwritten then future matches with far distances will fail to copy correctly. */
            extra_safe = wsize != 0 && out >= window && out.wrapping_add(INFLATE_FAST_MIN_LEFT as usize) <= window.wrapping_add((*state).wbufsize as usize);

            macro_rules! REFILL {
                () => {
                    hold |= load_64_bits(r#in, bits as u32);
                    r#in = r#in.add(((63 ^ bits) >> 3) as usize);
                    bits |= 56;
                };
            }

            /* decode literals and length/distances until end-of-block or not enough
               input data or output space */
            'decode: loop {
                REFILL!();
                here = *lcode.add((hold & lmask as u64) as usize);
                Z_TOUCH!(here);
                DROPBITS!(here.bits);
                let mut dolen: bool = false;
                if here.op == 0 {
                    TRACE_LITERAL!(here.val);
                    *out = here.val as c_uchar;
                    out = out.add(1);
                    here = *lcode.add((hold & lmask as u64) as usize);
                    Z_TOUCH!(here);
                    DROPBITS!(here.bits);
                    if here.op == 0 {
                        TRACE_LITERAL!(here.val);
                        *out = here.val as c_uchar;
                        out = out.add(1);
                        here = *lcode.add((hold & lmask as u64) as usize);
                        Z_TOUCH!(here);
                        dolen = true;
                    }
                }
                'dolen: loop {
                    if dolen {
                        DROPBITS!(here.bits);
                        if here.op == 0 {
                            TRACE_LITERAL!(here.val);
                            *out = here.val as c_uchar;
                            out = out.add(1);
                            break;
                        }
                    }
                    op = here.op as c_uint;
                    if op & 16 != 0 { /* length base */
                        len = here.val as c_uint;
                        op &= MAX_BITS as c_uint; /* number of extra bits */
                        len += BITS!(op) as c_uint;
                        DROPBITS!(op);
                        TRACE_LENGTH!(len);
                        here = *dcode.add((hold & dmask as u64) as usize);
                        Z_TOUCH!(here);
                        if bits < (MAX_BITS + MAX_DIST_EXTRA_BITS) as bits_t {
                            REFILL!();
                        }
                        'dodist: loop {
                            DROPBITS!(here.bits);
                            op = here.op as c_uint;
                            if op & 16 != 0 { /* distance base */
                                dist = here.val as c_uint;
                                op &= MAX_BITS as c_uint; /* number of extra bits */
                                dist += BITS!(op) as c_uint;
                                #[cfg(feature = "inflate_strict")]
                                if dist > (*state).dmax {
                                    SET_BAD!(state, strm, c"invalid distance too far back");
                                    break 'decode;
                                }
                                DROPBITS!(op);
                                TRACE_DISTANCE!(dist);
                                op = out.offset_from(beg) as c_uint; /* max distance in output */
                                if dist > op { /* see if copy from window */
                                    op = dist - op; /* distance back in window */
                                    if op > whave {
                                        #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
                                        {
                                            if (*state).sane != 0 {
                                                SET_BAD!(state, strm, c"invalid distance too far back");
                                                break 'decode;
                                            }
                                            if len <= op - whave {
                                                loop {
                                                    *out = 0;
                                                    out = out.add(1);
                                                    len -= 1;
                                                    if len == 0 {
                                                        break;
                                                    }
                                                }
                                                break 'dolen;
                                            }
                                            len -= op - whave;
                                            loop {
                                                *out = 0;
                                                out = out.add(1);
                                                op -= 1;
                                                if op <= whave {
                                                    break;
                                                }
                                            }
                                            if op == 0 {
                                                from = out.wrapping_sub(dist as usize);
                                                loop {
                                                    *out = *from;
                                                    out = out.add(1);
                                                    from = from.add(1);
                                                    len -= 1;
                                                    if len == 0 {
                                                        break;
                                                    }
                                                }
                                                break 'dolen;
                                            }
                                        }
                                        #[cfg(not(feature = "inflate_allow_invalid_distance_toofar_arrr"))]
                                        {
                                            SET_BAD!(state, strm, c"invalid distance too far back");
                                            break 'decode;
                                        }
                                    }
                                    from = window;
                                    if wnext == 0 { /* very common case */
                                        from = from.wrapping_add((wsize - op) as usize);
                                    } else if wnext >= op { /* contiguous in window */
                                        from = from.wrapping_add((wnext - op) as usize);
                                    } else { /* wrap around window */
                                        op -= wnext;
                                        from = from.wrapping_add((wsize - op) as usize);
                                        if op < len { /* some from end of window */
                                            len -= op;
                                            out = CHUNKCOPY_SAFE(out, from, op as u64, safe);
                                            from = window; /* more from start of window */
                                            op = wnext;
                                            /* This (rare) case can create a situation where
                                               the first chunkcopy below must be checked.
                                             */
                                        }
                                    }
                                    if op < len { /* still need some from output */
                                        len -= op;
                                        if !extra_safe {
                                            out = CHUNKCOPY_SAFE(out, from, op as u64, safe);
                                            out = $CHUNKUNROLL(out, &mut dist, &mut len);
                                            out = CHUNKCOPY_SAFE(out, out.wrapping_sub(dist as usize), len as u64, safe);
                                        } else {
                                            out = chunkcopy_safe(out, from, op as u64, safe);
                                            out = chunkcopy_safe(out, out.wrapping_sub(dist as usize), len as u64, safe);
                                        }
                                    } else {
                                        if cfg!(not($HAVE_MASKED_READWRITE)) && extra_safe {
                                            out = chunkcopy_safe(out, from, len as u64, safe);
                                        } else {
                                            out = CHUNKCOPY_SAFE(out, from, len as u64, safe);
                                        }
                                    }
                                } else if cfg!(not($HAVE_MASKED_READWRITE)) && extra_safe {
                                    /* Whole reference is in range of current output. */
                                    out = chunkcopy_safe(out, out.wrapping_sub(dist as usize), len as u64, safe);
                                } else {
                                    /* Whole reference is in range of current output.  No range checks are
                                       necessary because we start with room for at least 258 bytes of output,
                                       so unroll and roundoff operations can write beyond `out+len` so long
                                       as they stay within 258 bytes of `out`.
                                    */
                                    if dist >= len || dist as usize >= $CHUNKSIZE() {
                                        out = $CHUNKCOPY(out, out.wrapping_sub(dist as usize), len);
                                    } else {
                                        out = $CHUNKMEMSET(out, out.wrapping_sub(dist as usize), len);
                                    }
                                }
                            } else if op & 64 == 0 { /* 2nd level distance code */
                                here = *dcode.add(here.val as usize + BITS!(op) as usize);
                                Z_TOUCH!(here);
                                continue 'dodist;
                            } else {
                                SET_BAD!(state, strm, c"invalid distance code");
                                break 'decode;
                            }
                            break;
                        }
                    } else if op & 64 == 0 { /* 2nd level length code */
                        here = *lcode.add(here.val as usize + BITS!(op) as usize);
                        Z_TOUCH!(here);
                        dolen = true;
                        continue 'dolen;
                    } else if op & 32 != 0 { /* end-of-block */
                        TRACE_END_OF_BLOCK!();
                        (*state).mode = TYPE;
                        break 'decode;
                    } else {
                        SET_BAD!(state, strm, c"invalid literal/length code");
                        break 'decode;
                    }
                    break;
                }
                if !(r#in < last && out < end) {
                    break;
                }
            }

            /* return unused bytes (on entry, bits < 8, so in won't go too far back) */
            len = (bits >> 3) as c_uint;
            r#in = r#in.wrapping_sub(len as usize);
            bits -= (len << 3) as bits_t;
            hold &= (1 << bits) - 1;

            /* update state and return */
            (*strm).next_in = r#in;
            (*strm).next_out = out;
            (*strm).avail_in = (if r#in < last {
                (INFLATE_FAST_MIN_HAVE - 1) as isize + last.offset_from(r#in)
            } else {
                (INFLATE_FAST_MIN_HAVE - 1) as isize - r#in.offset_from(last)
            }) as c_uint;
            (*strm).avail_out = (if out < end {
                (INFLATE_FAST_MIN_LEFT - 1) as isize + end.offset_from(out)
            } else {
                (INFLATE_FAST_MIN_LEFT - 1) as isize - out.offset_from(end)
            }) as c_uint;

            Assert!(bits <= 32, c"Remaining bits greater than 32");
            (*state).hold = hold as u32 as u64;
            (*state).bits = bits as c_uint;
        }
    };
}
pub(crate) use inffast_tpl;
