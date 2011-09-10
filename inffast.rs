/* inffast.rs -- header to use inffast.rs
 * Copyright (C) 1995 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

/* inffast.rs -- process literals and length/distance pairs fast
 * Copyright (C) 1995 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::inftrees::*;
use crate::infutil::*;
use crate::zutil::*;
use core::ffi::c_int;

/* Called with number of bytes left to write in window at least 258
   (the maximum string length) and number of input bytes available
   at least ten.  The ten bytes are six bytes for the longest length/
   distance pair plus four bytes for overloading the bit buffer. */

pub unsafe fn inflate_fast(
    bl: uInt,
    bd: uInt,
    tl: *mut inflate_huft,
    td: *mut inflate_huft,
    s: *mut inflate_blocks_state,
    z: *mut z_stream,
) -> c_int {
    let mut t: *mut inflate_huft; /* temporary pointer */
    let mut e: c_int;             /* extra bits or operation */
    let mut b: uLong;             /* bit buffer */
    let mut k: uInt;              /* bits in bit buffer */
    let mut p: *mut Byte;         /* input data pointer */
    let mut n: uInt;              /* bytes available there */
    let mut q: *mut Byte;         /* output window write pointer */
    let mut m: uInt;              /* bytes to end of window or read pointer */
    let ml: uInt;                 /* mask for literal/length tree */
    let md: uInt;                 /* mask for distance tree */
    let mut c: uInt;              /* bytes to copy */
    let mut d: uInt;              /* distance back to copy from */
    let mut r: *mut Byte;         /* copy source pointer */

    infutil_defines!($, s, z, r, b, k, p, n, q, m);

    /* macros for bit input with no checking and for returning unused bytes */
    #[cfg(feature = "debug")]
    macro_rules! NEXTBYTE {
        () => {{
            if n == 0 {
                eprint!("inffast underrun\n");
            }
            n = n.wrapping_sub(1);
            p = p.add(1);
            *p.sub(1)
        }};
    }
    macro_rules! GRABBITS {
        ($j:expr) => {
            while k < ($j) {
                b |= (NEXTBYTE!() as uLong) << k;
                k += 8;
            }
        };
    }
    macro_rules! UNGRAB {
        () => {
            c = k >> 3;
            n += c;
            p = p.sub(c as usize);
            k &= 7;
        };
    }
    macro_rules! COPYBYTE {
        () => {
            *q = *r;
            q = q.add(1);
            r = r.add(1);
        };
    }

    /* load input, output, bit values */
    LOAD!();

    /* initialize masks in registers */
    ml = inflate_mask[bl as usize];
    md = inflate_mask[bd as usize];

    /* do until not enough input or output space for fast loop */
    loop { /* assume called with m >= 258 && n >= 10 */
        /* get literal/length code */
        GRABBITS!(20); /* max bits for literal/length code */
        t = tl.add((b as uInt & ml) as usize);
        e = (*t).word.what.Exop as c_int;
        while e < 0 {
            if e == -128 {
                (*z).msg = c"invalid literal/length code".as_ptr().cast_mut();
                UNGRAB!();
                UPDATE!();
                return Z_DATA_ERROR;
            }
            DUMPBITS!((*t).word.what.Bits as uInt);
            e = -e;
            if e & 64 != 0 { /* end of block */
                Tracevv!("inflate:         * end of block\n");
                UNGRAB!();
                UPDATE!();
                return Z_STREAM_END;
            }
            t = (*t).more.Next.add((b as uInt & inflate_mask[e as usize]) as usize);
            e = (*t).word.what.Exop as c_int;
        }
        DUMPBITS!((*t).word.what.Bits as uInt);

        /* process literal or length (end of block already trapped) */
        if e & 16 != 0 { /* then it's a literal */
            Tracecv!((*t).more.Base >= 0x20 && (*t).more.Base < 0x7f, "inflate:         * literal '{}'\n", (*t).more.Base as u8 as char);
            Tracecv!((*t).more.Base < 0x20 || (*t).more.Base >= 0x7f, "inflate:         * literal 0x{:02x}\n", (*t).more.Base);
            *q = (*t).more.Base as Byte;
            q = q.add(1);
            m -= 1;
        } else { /* it's a length */
            /* get length of block to copy (already have extra bits) */
            c = (*t).more.Base + (b as uInt & inflate_mask[e as usize]);
            DUMPBITS!(e as uInt);
            Tracevv!("inflate:         * length {}\n", c);

            /* decode distance base of block to copy */
            GRABBITS!(15); /* max bits for distance code */
            t = td.add((b as uInt & md) as usize);
            e = (*t).word.what.Exop as c_int;
            while e < 0 {
                if e == -128 {
                    (*z).msg = c"invalid distance code".as_ptr().cast_mut();
                    UNGRAB!();
                    UPDATE!();
                    return Z_DATA_ERROR;
                }
                DUMPBITS!((*t).word.what.Bits as uInt);
                e = -e;
                t = (*t).more.Next.add((b as uInt & inflate_mask[e as usize]) as usize);
                e = (*t).word.what.Exop as c_int;
            }
            DUMPBITS!((*t).word.what.Bits as uInt);

            /* get extra bits to add to distance base */
            GRABBITS!(e as uInt); /* get extra bits (up to 13) */
            d = (*t).more.Base + (b as uInt & inflate_mask[e as usize]);
            DUMPBITS!(e as uInt);
            Tracevv!("inflate:         * distance {}\n", d);

            /* do the copy */
            m -= c;
            if q.offset_from((*s).window) as uInt >= d { /* if offset before destination, */
                /*  just copy */
                r = q.sub(d as usize);
                COPYBYTE!(); /* minimum count is three, */
                c -= 1;
                COPYBYTE!(); /*  so unroll loop a little */
                c -= 1;
                loop {
                    COPYBYTE!();
                    c -= 1;
                    if c == 0 {
                        break;
                    }
                }
            } else { /* else offset after destination */
                e = (d as isize - q.offset_from((*s).window)) as c_int; /* bytes from offset to end */
                r = (*s).end.offset(-(e as isize)); /* pointer to offset */
                if c > e as uInt { /* if source crosses, */
                    c -= e as uInt; /* copy to end of window */
                    loop {
                        COPYBYTE!();
                        e -= 1;
                        if e == 0 {
                            break;
                        }
                    }
                    r = (*s).window; /* copy rest from start of window */
                }
                loop { /* copy all or what's left */
                    COPYBYTE!();
                    c -= 1;
                    if c == 0 {
                        break;
                    }
                }
            }
        }
        if !(m >= 258 && n >= 10) {
            break;
        }
    }

    /* not enough input or output--restore pointers and return */
    UNGRAB!();
    UPDATE!();
    Z_OK
}
