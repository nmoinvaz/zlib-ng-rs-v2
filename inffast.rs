/* inffast.rs -- header to use inffast.rs
 * Copyright (C) 1995-2003, 2010 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

/* inffast.rs -- fast decoding
 * Copyright (C) 1995-2017 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::inflate::*;
use crate::inftrees::*;
use crate::memcopy::*;
use crate::zutil::*;
#[cfg(not(any(all(target_arch = "arm", target_feature = "neon"), all(target_arch = "aarch64", target_vendor = "apple"))))]
use core::ffi::c_int;
use core::ffi::{c_uchar, c_uint, c_ulong};
use inflate_mode::*;

/* The registers of a wide copy, on targets that have them. */
#[cfg(any(all(target_arch = "arm", target_feature = "neon"), all(target_arch = "aarch64", target_vendor = "apple")))]
pub type inffast_chunk_t = [u8; 16];
#[cfg(any(all(target_arch = "arm", target_feature = "neon"), all(target_arch = "aarch64", target_vendor = "apple")))]
pub const INFFAST_CHUNKSIZE: c_uint = size_of::<inffast_chunk_t>() as c_uint;

pub const INFLATE_FAST_MIN_HAVE: c_uint = 8;
pub const INFLATE_FAST_MIN_LEFT: c_uint = 258;

/* Return the low n bits of the bit accumulator (n < 16) */
macro_rules! BITS {
    ($hold:ident, $n:expr) => {
        $hold & ((1 << $n) - 1)
    };
}

/* Remove n bits from the bit accumulator */
macro_rules! DROPBITS {
    ($hold:ident, $bits:ident, $n:expr) => {
        $hold >>= $n;
        $bits -= $n as c_uint;
    };
}

/*
   Ask the compiler to perform a wide, unaligned load with an machine
   instruction appropriate for the inffast_chunk_t type.
 */
#[cfg(any(all(target_arch = "arm", target_feature = "neon"), all(target_arch = "aarch64", target_vendor = "apple")))]
#[inline(always)]
unsafe fn loadchunk(s: *const c_uchar) -> inffast_chunk_t {
    (s as *const inffast_chunk_t).read_unaligned()
}

/*
   Ask the compiler to perform a wide, unaligned store with an machine
   instruction appropriate for the inffast_chunk_t type.
 */
#[cfg(any(all(target_arch = "arm", target_feature = "neon"), all(target_arch = "aarch64", target_vendor = "apple")))]
#[inline(always)]
unsafe fn storechunk(d: *mut c_uchar, c: inffast_chunk_t) {
    (d as *mut inffast_chunk_t).write_unaligned(c);
}

/*
   Behave like memcpy, but assume that it's OK to overwrite at least
   INFFAST_CHUNKSIZE bytes of output even if the length is shorter than this,
   that the length is non-zero, and that `from` lags `out` by at least
   INFFAST_CHUNKSIZE bytes (or that they don't overlap at all or simply that
   the distance is less than the length of the copy).

   Aside from better memory bus utilisation, this means that short copies
   (INFFAST_CHUNKSIZE bytes or fewer) will fall straight through the loop
   without iteration, which will hopefully make the branch prediction more
   reliable.
 */
#[cfg(any(all(target_arch = "arm", target_feature = "neon"), all(target_arch = "aarch64", target_vendor = "apple")))]
#[inline]
unsafe fn chunkcopy(mut out: *mut c_uchar, mut from: *const c_uchar, mut len: c_uint) -> *mut c_uchar {
    len -= 1;
    storechunk(out, loadchunk(from));
    out = out.add((len % INFFAST_CHUNKSIZE) as usize + 1);
    from = from.add((len % INFFAST_CHUNKSIZE) as usize + 1);
    len /= INFFAST_CHUNKSIZE;
    while len > 0 {
        storechunk(out, loadchunk(from));
        out = out.add(INFFAST_CHUNKSIZE as usize);
        from = from.add(INFFAST_CHUNKSIZE as usize);
        len -= 1;
    }
    out
}

/*
   Behave like chunkcopy, but avoid writing beyond of legal output.
 */
#[cfg(any(all(target_arch = "arm", target_feature = "neon"), all(target_arch = "aarch64", target_vendor = "apple")))]
#[inline]
unsafe fn chunkcopysafe(mut out: *mut c_uchar, mut from: *const c_uchar, mut len: c_uint, safe: *mut c_uchar) -> *mut c_uchar {
    if out > safe {
        while len > 0 {
            *out = *from;
            out = out.add(1);
            from = from.add(1);
            len -= 1;
        }
        return out;
    }
    chunkcopy(out, from, len)
}

/*
   Perform short copies until distance can be rewritten as being at least
   INFFAST_CHUNKSIZE.

   This assumes that it's OK to overwrite at least the first
   2*INFFAST_CHUNKSIZE bytes of output even if the copy is shorter than this.
   This assumption holds because inflate_fast() starts every iteration with at
   least 258 bytes of output space available (258 being the maximum length
   output from a single token; see inflate_fast()'s assumptions below).
 */
#[cfg(any(all(target_arch = "arm", target_feature = "neon"), all(target_arch = "aarch64", target_vendor = "apple")))]
#[inline]
unsafe fn chunkunroll(mut out: *mut c_uchar, dist: &mut c_uint, len: &mut c_uint) -> *mut c_uchar {
    let from: *const c_uchar = out.wrapping_sub(*dist as usize);
    while *dist < *len && *dist < INFFAST_CHUNKSIZE {
        storechunk(out, loadchunk(from));
        out = out.add(*dist as usize);
        *len -= *dist;
        *dist += *dist;
    }
    out
}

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
pub unsafe fn inflate_fast(
    strm: *mut z_stream,
    start: c_ulong, /* inflate()'s starting value for strm->avail_out */
) {
    let state: *mut inflate_state;
    let mut r#in: *const c_uchar; /* local strm->next_in */
    let last: *const c_uchar;     /* have enough input while in < last */
    let mut out: *mut c_uchar;  /* local strm->next_out */
    let beg: *mut c_uchar;      /* inflate()'s initial strm->next_out */
    let end: *mut c_uchar;      /* while out < end, enough space available */
    #[cfg(any(all(target_arch = "arm", target_feature = "neon"), all(target_arch = "aarch64", target_vendor = "apple")))]
    let safe: *mut c_uchar;     /* can use chunkcopy provided out < safe */
    #[cfg(feature = "inflate_strict")]
    let dmax: c_uint;                 /* maximum distance from zlib header */
    let wsize: c_uint;          /* window size or zero if not using window */
    let whave: c_uint;          /* valid bytes in the window */
    let wnext: c_uint;          /* window write index */
    let window: *mut c_uchar;   /* allocated sliding window, if wsize != 0 */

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
    let mut hold: u64;          /* local strm->hold */
    let mut bits: c_uint;       /* local strm->bits */
    let lcode: *const code;     /* local strm->lencode */
    let dcode: *const code;     /* local strm->distcode */
    let lmask: c_uint;          /* mask for first level of length codes */
    let dmask: c_uint;          /* mask for first level of distance codes */
    let mut here: *const code;  /* retrieved table entry */
    let mut op: c_uint;         /* code bits, operation, extra bits, or */
                                /*  window position, window bytes to copy */
    let mut len: c_uint;        /* match length, unused bytes */
    let mut dist: c_uint;       /* match distance */
    let mut from: *mut c_uchar; /* where to copy match from */

    /* copy state to local variables */
    state = (*strm).state as *mut inflate_state;
    r#in = (*strm).next_in;
    last = r#in.wrapping_add(((*strm).avail_in - (INFLATE_FAST_MIN_HAVE - 1)) as usize);
    out = (*strm).next_out;
    beg = out.wrapping_sub((start - (*strm).avail_out as c_ulong) as usize);
    end = out.wrapping_add(((*strm).avail_out - (INFLATE_FAST_MIN_LEFT - 1)) as usize);
    #[cfg(any(all(target_arch = "arm", target_feature = "neon"), all(target_arch = "aarch64", target_vendor = "apple")))]
    {
        safe = out.wrapping_add(((*strm).avail_out - INFFAST_CHUNKSIZE) as usize);
    }
    #[cfg(feature = "inflate_strict")]
    {
        dmax = (*state).dmax;
    }
    wsize = (*state).wsize;
    whave = (*state).whave;
    wnext = (*state).wnext;
    window = (*state).window;
    hold = (*state).hold as u64;
    bits = (*state).bits;
    lcode = (*state).lencode;
    dcode = (*state).distcode;
    lmask = (1 << (*state).lenbits) - 1;
    dmask = (1 << (*state).distbits) - 1;

    /* decode literals and length/distances until end-of-block or not enough
       input data or output space */
    'decode: loop {
        if bits < 15 {
            hold |= load_64_bits(r#in, bits);
            r#in = r#in.add(6);
            bits += 48;
        }
        here = lcode.add((hold & lmask as u64) as usize);
        'dolen: loop {
            DROPBITS!(hold, bits, (*here).bits);
            op = (*here).op as c_uint;
            if op == 0 { /* literal */
                Tracecv!((*here).val >= 0x20 && (*here).val < 0x7f, "inflate:         literal '{}'\n", (*here).val as u8 as char);
                Tracecv!((*here).val < 0x20 || (*here).val >= 0x7f, "inflate:         literal 0x{:02x}\n", (*here).val);
                *out = (*here).val as c_uchar;
                out = out.add(1);
            } else if op & 16 != 0 { /* length base */
                len = (*here).val as c_uint;
                op &= 15; /* number of extra bits */
                if op != 0 {
                    if bits < op {
                        hold |= load_64_bits(r#in, bits);
                        r#in = r#in.add(6);
                        bits += 48;
                    }
                    len += BITS!(hold, op) as c_uint;
                    DROPBITS!(hold, bits, op);
                }
                Tracevv!("inflate:         length {}\n", len);
                if bits < 15 {
                    hold |= load_64_bits(r#in, bits);
                    r#in = r#in.add(6);
                    bits += 48;
                }
                here = dcode.add((hold & dmask as u64) as usize);
                'dodist: loop {
                    DROPBITS!(hold, bits, (*here).bits);
                    op = (*here).op as c_uint;
                    if op & 16 != 0 { /* distance base */
                        dist = (*here).val as c_uint;
                        op &= 15; /* number of extra bits */
                        if bits < op {
                            hold |= load_64_bits(r#in, bits);
                            r#in = r#in.add(6);
                            bits += 48;
                        }
                        dist += BITS!(hold, op) as c_uint;
                        #[cfg(feature = "inflate_strict")]
                        if dist > dmax {
                            (*strm).msg = c"invalid distance too far back".as_ptr();
                            (*state).mode = BAD;
                            break 'decode;
                        }
                        DROPBITS!(hold, bits, op);
                        Tracevv!("inflate:         distance {}\n", dist);
                        op = out.offset_from(beg) as c_uint; /* max distance in output */
                        if dist > op { /* see if copy from window */
                            op = dist - op; /* distance back in window */
                            if op > whave {
                                if (*state).sane != 0 {
                                    (*strm).msg = c"invalid distance too far back".as_ptr();
                                    (*state).mode = BAD;
                                    break 'decode;
                                }
                                #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
                                {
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
                            }
                            #[cfg(any(all(target_arch = "arm", target_feature = "neon"), all(target_arch = "aarch64", target_vendor = "apple")))]
                            {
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
                                        out = chunkcopysafe(out, from, op, safe);
                                        from = window; /* more from start of window */
                                        op = wnext;
                                        /* This (rare) case can create a situation where
                                           the first chunkcopy below must be checked.
                                         */
                                    }
                                }
                                if op < len { /* still need some from output */
                                    len -= op;
                                    out = chunkcopysafe(out, from, op, safe);
                                    if dist == 1 {
                                        out = byte_memset(out, len);
                                    } else {
                                        out = chunkunroll(out, &mut dist, &mut len);
                                        out = chunkcopysafe(out, out.wrapping_sub(dist as usize), len, safe);
                                    }
                                } else {
                                    if (from as isize).wrapping_sub(out as isize) == 1 {
                                        out = byte_memset(out, len);
                                    } else {
                                        out = chunkcopysafe(out, from, len, safe);
                                    }
                                }
                            }
                            #[cfg(not(any(all(target_arch = "arm", target_feature = "neon"), all(target_arch = "aarch64", target_vendor = "apple"))))]
                            {
                                from = window;
                                if wnext == 0 { /* very common case */
                                    from = from.wrapping_add((wsize - op) as usize);
                                    if op < len { /* some from window */
                                        len -= op;
                                        loop {
                                            *out = *from;
                                            out = out.add(1);
                                            from = from.add(1);
                                            op -= 1;
                                            if op == 0 {
                                                break;
                                            }
                                        }
                                        from = out.wrapping_sub(dist as usize); /* rest from output */
                                    }
                                } else if wnext < op { /* wrap around window */
                                    from = from.wrapping_add((wsize + wnext - op) as usize);
                                    op -= wnext;
                                    if op < len { /* some from end of window */
                                        len -= op;
                                        loop {
                                            *out = *from;
                                            out = out.add(1);
                                            from = from.add(1);
                                            op -= 1;
                                            if op == 0 {
                                                break;
                                            }
                                        }
                                        from = window;
                                        if wnext < len { /* some from start of window */
                                            op = wnext;
                                            len -= op;
                                            loop {
                                                *out = *from;
                                                out = out.add(1);
                                                from = from.add(1);
                                                op -= 1;
                                                if op == 0 {
                                                    break;
                                                }
                                            }
                                            from = out.wrapping_sub(dist as usize); /* rest from output */
                                        }
                                    }
                                } else { /* contiguous in window */
                                    from = from.wrapping_add((wnext - op) as usize);
                                    if op < len { /* some from window */
                                        len -= op;
                                        loop {
                                            *out = *from;
                                            out = out.add(1);
                                            from = from.add(1);
                                            op -= 1;
                                            if op == 0 {
                                                break;
                                            }
                                        }
                                        from = out.wrapping_sub(dist as usize); /* rest from output */
                                    }
                                }

                                out = chunk_copy(out, from, (out as isize).wrapping_sub(from as isize) as c_int, len);
                            }
                        } else {
                            #[cfg(any(all(target_arch = "arm", target_feature = "neon"), all(target_arch = "aarch64", target_vendor = "apple")))]
                            {
                                if dist == 1 && len >= size_of::<u64>() as c_uint {
                                    out = byte_memset(out, len);
                                } else {
                                    /* Whole reference is in range of current output.  No
                                       range checks are necessary because we start with room
                                       for at least 258 bytes of output, so unroll and roundoff
                                       operations can write beyond `out+len` so long as they
                                       stay within 258 bytes of `out`.
                                     */
                                    out = chunkunroll(out, &mut dist, &mut len);
                                    out = chunkcopy(out, out.wrapping_sub(dist as usize), len);
                                }
                            }
                            #[cfg(not(any(all(target_arch = "arm", target_feature = "neon"), all(target_arch = "aarch64", target_vendor = "apple"))))]
                            {
                                if len < size_of::<u64>() as c_uint {
                                    out = set_bytes(out, out.wrapping_sub(dist as usize), dist, len);
                                } else if dist == 1 {
                                    out = byte_memset(out, len);
                                } else {
                                    out = chunk_memset(out, out.wrapping_sub(dist as usize), dist, len);
                                }
                            }
                        }
                    } else if op & 64 == 0 { /* 2nd level distance code */
                        here = dcode.add((*here).val as usize + BITS!(hold, op) as usize);
                        continue 'dodist;
                    } else {
                        (*strm).msg = c"invalid distance code".as_ptr();
                        (*state).mode = BAD;
                        break 'decode;
                    }
                    break;
                }
            } else if op & 64 == 0 { /* 2nd level length code */
                here = lcode.add((*here).val as usize + BITS!(hold, op) as usize);
                continue 'dolen;
            } else if op & 32 != 0 { /* end-of-block */
                Tracevv!("inflate:         end of block\n");
                (*state).mode = TYPE;
                break 'decode;
            } else {
                (*strm).msg = c"invalid literal/length code".as_ptr();
                (*state).mode = BAD;
                break 'decode;
            }
            break;
        }
        if !(r#in < last && out < end) {
            break;
        }
    }

    /* return unused bytes (on entry, bits < 8, so in won't go too far back) */
    len = bits >> 3;
    r#in = r#in.wrapping_sub(len as usize);
    bits -= len << 3;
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
    (*state).hold = hold as u32;
    (*state).bits = bits;
}

/*
   inflate_fast() speedups that turned out slower (on a PowerPC G3 750CXe):
   - Using bit fields for code structure
   - Different op definition to avoid & for extra bits (do & for table bits)
   - Three separate decoding do-loops for direct, window, and wnext == 0
   - Special case for distance > 1 copies to do overlapped load and store copy
   - Explicit branch predictions (based on measured branch probabilities)
   - Deferring match copy and interspersed it with decoding subsequent codes
   - Swapping literal/length else
   - Swapping window/direct else
   - Larger unrolled copy loops (three is about right)
   - Moving len -= 3 statement into middle of loop
 */
