/* inffast.rs -- fast decoding
 * Copyright (C) 1995-2017 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* The first argument is a dollar sign. */
macro_rules! inffast_tpl {
    ($d:tt, $HAVE_MASKED_READWRITE:tt, $USE_SAFE_MODE:tt, $USE_WIDE_COPY:tt, $(#[$target:meta])* $vis:vis $INFLATE_FAST:ident, $CHUNKSIZE:ident, $CHUNKCOPY:ident, $CHUNKUNROLL:ident, $CHUNKMEMSET:ident $(, $DISPATCH_WIDE:ident)?) => {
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
                state->bits <= 32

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
        $vis unsafe fn $INFLATE_FAST(strm: *mut z_stream, start: u32) {
            use $crate::zbuild::{LIKELY, UNLIKELY};

            $(
                /* Blocks whose length codes allow matches over 34 bytes run the wide-copy
                   instantiation, chosen once per call so the hot loop stays branch-free. */
                if (*((*strm).state as *mut inflate_state)).wide_len != 0 {
                    $DISPATCH_WIDE(strm, start);
                    return;
                }
            )?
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
            let mut old: u64;           /* look-behind buffer for extra bits */

            bit_macros!($d, hold, bits);

            /* copy state to local variables */
            state = (*strm).state as *mut inflate_state;
            r#in = (*strm).next_in;
            last = r#in.wrapping_add(((*strm).avail_in - (INFLATE_FAST_MIN_HAVE - 1)) as usize);
            out = (*strm).next_out;
            beg = out.wrapping_sub((start - (*strm).avail_out) as usize);
            safe = out.wrapping_add((*strm).avail_out as usize);
            end = safe.wrapping_sub((if $USE_SAFE_MODE { INFLATE_FAST_MIN_SAFE } else { INFLATE_FAST_MIN_LEFT }) as usize).wrapping_add(1);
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

            /* Ensure enough bits for the first length table lookup. Every refill after
               this one is issued behind a table lookup that only needs bits already in
               hold, so the refill's load latency overlaps with the table load instead
               of feeding it. */
            REFILL!(r#in, hold, bits);

            /* decode literals and length/distances until end-of-block or not enough
               input data or output space */
            'decode: loop {
                /* This lookup needs bits >= MAX_LEN_ROOT_BITS, which every path here
                   guarantees: each refill leaves bits >= 56, the literal-only paths
                   loop after consuming at most 2*MAX_LEN_ROOT_BITS + MAX_BITS bits, and
                   the distance path refills to at least MAX_BITS + MAX_DIST_EXTRA_BITS
                   + MAX_LEN_ROOT_BITS before consuming at most MAX_BITS +
                   MAX_DIST_EXTRA_BITS. */
                here = *lcode.add((hold & lmask as u64) as usize);
                Z_TOUCH!(here);
                /* No-op on the first iteration: the pre-loop refill already filled hold
                   and the lookup above consumes nothing, so bits is still >= 56. Tops
                   hold back up on every later iteration. */
                REFILL!(r#in, hold, bits);
                old = hold;
                DROPBITS!(here.bits);
                let mut dolen: bool = false;
                if LIKELY(here.op == 0) {
                    TRACE_LITERAL!(here.val);
                    *out = here.val as c_uchar;
                    out = out.add(1);
                    here = *lcode.add((hold & lmask as u64) as usize);
                    Z_TOUCH!(here);
                    old = hold;
                    DROPBITS!(here.bits);
                    if LIKELY(here.op == 0) {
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
                        old = hold;
                        DROPBITS!(here.bits);
                        if LIKELY(here.op == 0) {
                            TRACE_LITERAL!(here.val);
                            *out = here.val as c_uchar;
                            out = out.add(1);
                            break;
                        }
                    }
                    op = here.op as c_uint;
                    if LIKELY(op & 16 != 0) { /* length base */
                        len = here.val as c_uint + EXTRA_BITS!(old, here, op) as c_uint;
                        TRACE_LENGTH!(len);
                        here = *dcode.add((hold & dmask as u64) as usize);
                        Z_TOUCH!(here);
                        /* Reserve bits for the distance code and its extra bits, plus the
                           next iteration's length table lookup, which happens before the
                           next refill. */
                        if UNLIKELY(bits < (MAX_BITS + MAX_DIST_EXTRA_BITS + MAX_LEN_ROOT_BITS as usize) as bits_t) {
                            REFILL!(r#in, hold, bits);
                        }
                        'dodist: loop {
                            old = hold;
                            DROPBITS!(here.bits);
                            op = here.op as c_uint;
                            if LIKELY(op & 16 != 0) { /* distance base */
                                dist = here.val as c_uint + EXTRA_BITS!(old, here, op) as c_uint;
                                #[cfg(feature = "inflate_strict")]
                                if UNLIKELY(dist > (*state).dmax) {
                                    SET_BAD!(state, strm, c"invalid distance too far back");
                                    break 'decode;
                                }
                                TRACE_DISTANCE!(dist);

                                /* If there isn't enough output space for the full copy, bail to the
                                   slow path's MATCH state which handles partial copies. */
                                #[cfg($USE_SAFE_MODE)]
                                if UNLIKELY(len > safe.offset_from(out) as c_uint) {
                                    (*state).mode = MATCH;
                                    (*state).length = len;
                                    (*state).was = len;
                                    (*state).offset = dist;
                                    break 'decode;
                                }

                                op = out.offset_from(beg) as c_uint; /* max distance in output */
                                if UNLIKELY(dist > op) { /* see if copy from window */
                                    op = dist - op; /* distance back in window */
                                    if UNLIKELY(op > whave) {
                                        #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
                                        {
                                            if LIKELY((*state).sane != 0) {
                                                SET_BAD!(state, strm, c"invalid distance too far back");
                                                break 'decode;
                                            }
                                            let gap: c_uint = op - whave;
                                            let zeros: c_uint = MIN!(len, gap);
                                            core::ptr::write_bytes(out, 0, zeros as usize); /* fill missing bytes with zeros */
                                            out = out.add(zeros as usize);
                                            len -= zeros;
                                            if UNLIKELY(len == 0) {
                                                break 'dolen;
                                            }
                                            op = whave;
                                            if UNLIKELY(op == 0) { /* copy from already-decoded output */
                                                out = chunkcopy_safe(out, out.wrapping_sub(dist as usize), len as usize, safe);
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
                                    if LIKELY(wnext == 0) { /* very common case */
                                        from = from.wrapping_add((wsize - op) as usize);
                                    } else if LIKELY(wnext >= op) { /* contiguous in window */
                                        from = from.wrapping_add((wnext - op) as usize);
                                    } else { /* wrap around window */
                                        op -= wnext;
                                        from = from.wrapping_add((wsize - op) as usize);
                                        if UNLIKELY(op < len) { /* some from end of window */
                                            len -= op;
                                            out = CHUNKCOPY_SAFE(out, from, op as usize, safe);
                                            from = window; /* more from start of window */
                                            op = wnext;
                                            /* This (rare) case can create a situation where
                                               the first chunkcopy below must be checked.
                                             */
                                        }
                                    }
                                    if UNLIKELY(op < len) { /* still need some from output */
                                        len -= op;
                                        #[cfg(not($USE_SAFE_MODE))]
                                        {
                                            out = CHUNKCOPY_SAFE(out, from, op as usize, safe);
                                            out = $CHUNKUNROLL(out, &mut dist, &mut len);
                                            out = CHUNKCOPY_SAFE(out, out.wrapping_sub(dist as usize), len as usize, safe);
                                        }
                                        #[cfg($USE_SAFE_MODE)]
                                        if cfg!($HAVE_MASKED_READWRITE) {
                                            out = CHUNKCOPY_SAFE(out, from, op as usize, safe);
                                            out = CHUNKCOPY_SAFE(out, out.wrapping_sub(dist as usize), len as usize, safe);
                                        } else {
                                            out = chunkcopy_safe(out, from, op as usize, safe);
                                            out = chunkcopy_safe(out, out.wrapping_sub(dist as usize), len as usize, safe);
                                        }
                                    } else {
                                        if cfg!(any(not($USE_SAFE_MODE), $HAVE_MASKED_READWRITE)) {
                                            out = CHUNKCOPY_SAFE(out, from, len as usize, safe);
                                        } else {
                                            out = chunkcopy_safe(out, from, len as usize, safe);
                                        }
                                    }
                                } else {
                                    #[cfg(not($USE_SAFE_MODE))]
                                    {
                                        /* Whole reference is in range of current output.  No range checks are
                                           necessary because we start with room for at least 258 bytes of output,
                                           so unroll and roundoff operations can write beyond `out+len` so long
                                           as they stay within 258 bytes of `out`.
                                        */
                                        #[cfg($USE_WIDE_COPY)]
                                        if LIKELY(dist >= len || dist as usize >= 2 * $CHUNKSIZE()) {
                                            out = DOUBLECHUNKCOPY(out, out.wrapping_sub(dist as usize), len as usize);
                                        } else {
                                            out = $CHUNKMEMSET(out, out.wrapping_sub(dist as usize), len as usize);
                                        }
                                        #[cfg(not($USE_WIDE_COPY))]
                                        if LIKELY(dist >= len || dist as usize > $CHUNKSIZE()) {
                                            out = $CHUNKCOPY(out, out.wrapping_sub(dist as usize), len as usize);
                                        } else {
                                            out = $CHUNKMEMSET(out, out.wrapping_sub(dist as usize), len as usize);
                                        }
                                    }
                                    #[cfg($USE_SAFE_MODE)]
                                    if cfg!($HAVE_MASKED_READWRITE) {
                                        out = CHUNKCOPY_SAFE(out, out.wrapping_sub(dist as usize), len as usize, safe);
                                    } else {
                                        out = chunkcopy_safe(out, out.wrapping_sub(dist as usize), len as usize, safe);
                                    }
                                }
                            } else if UNLIKELY(op & 64 == 0) { /* 2nd level distance code */
                                here = *dcode.add(here.val as usize + BITS!(op) as usize);
                                Z_TOUCH!(here);
                                continue 'dodist;
                            } else {
                                SET_BAD!(state, strm, c"invalid distance code");
                                break 'decode;
                            }
                            break;
                        }
                    } else if UNLIKELY(op & 64 == 0) { /* 2nd level length code */
                        here = *lcode.add(here.val as usize + BITS!(op) as usize);
                        Z_TOUCH!(here);
                        dolen = true;
                        continue 'dolen;
                    } else if UNLIKELY(op & 32 != 0) { /* end-of-block */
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

            /* return unused bytes, but no more than this call loaded from next_in */
            len = MIN!((bits >> 3) as c_uint, r#in.offset_from((*strm).next_in) as c_uint);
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
            (*strm).avail_out = safe.offset_from(out) as c_uint;

            Assert!(bits <= 32, c"Remaining bits greater than 32");
            (*state).hold = hold as u32 as u64;
            (*state).bits = bits as c_uint;
        }
    };
}
pub(crate) use inffast_tpl;
