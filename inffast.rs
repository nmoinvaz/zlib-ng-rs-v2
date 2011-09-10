/* inffast.rs -- header to use inffast.rs
 * Copyright (C) 1995-2002 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

/* inffast.rs -- process literals and length/distance pairs fast
 * Copyright (C) 1995-2002 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::infblock::*;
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
    s: *mut inflate_blocks_statef,
    z: z_streamp,
) -> c_int {
    let mut t: *mut inflate_huft; /* temporary pointer */
    let mut e: uInt;              /* extra bits or operation */
    let mut b: uLong;             /* bit buffer */
    let mut k: uInt;              /* bits in bit buffer */
    let mut p: *mut Bytef;        /* input data pointer */
    let mut n: uInt;              /* bytes available there */
    let mut q: *mut Bytef;        /* output window write pointer */
    let mut m: uInt;              /* bytes to end of window or read pointer */
    let ml: uInt;                 /* mask for literal/length tree */
    let md: uInt;                 /* mask for distance tree */
    let mut c: uInt;              /* bytes to copy */
    let mut d: uInt;              /* distance back to copy from */
    let mut r: *mut Bytef;        /* copy source pointer */

    infutil_defines!($, s, z, r, b, k, p, n, q, m);

    /* macros for bit input with no checking and for returning unused bytes */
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
            c = (*z).avail_in - n;
            c = if (k >> 3) < c { k >> 3 } else { c };
            n += c;
            p = p.sub(c as usize);
            k -= c << 3;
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

    /* initialize masks */
    ml = inflate_mask[bl as usize];
    md = inflate_mask[bd as usize];

    /* do until not enough input or output space for fast loop */
    loop { /* assume called with m >= 258 && n >= 10 */
        'symbol: {
            /* get literal/length code */
            GRABBITS!(20); /* max bits for literal/length code */
            t = tl.add((b as uInt & ml) as usize);
            e = (*t).word.what.Exop as uInt;
            if e == 0 {
                DUMPBITS!((*t).word.what.Bits as uInt);
                Tracecv!((*t).base >= 0x20 && (*t).base < 0x7f, "inflate:         * literal '{}'\n", (*t).base as u8 as char);
                Tracecv!((*t).base < 0x20 || (*t).base >= 0x7f, "inflate:         * literal 0x{:02x}\n", (*t).base);
                *q = (*t).base as Byte;
                q = q.add(1);
                m -= 1;
                break 'symbol;
            }
            loop {
                DUMPBITS!((*t).word.what.Bits as uInt);
                if e & 16 != 0 {
                    /* get extra bits for length */
                    e &= 15;
                    c = (*t).base + (b as uInt & inflate_mask[e as usize]);
                    DUMPBITS!(e);
                    Tracevv!("inflate:         * length {}\n", c);

                    /* decode distance base of block to copy */
                    GRABBITS!(15); /* max bits for distance code */
                    t = td.add((b as uInt & md) as usize);
                    e = (*t).word.what.Exop as uInt;
                    loop {
                        DUMPBITS!((*t).word.what.Bits as uInt);
                        if e & 16 != 0 {
                            /* get extra bits to add to distance base */
                            e &= 15;
                            GRABBITS!(e); /* get extra bits (up to 13) */
                            d = (*t).base + (b as uInt & inflate_mask[e as usize]);
                            DUMPBITS!(e);
                            Tracevv!("inflate:         * distance {}\n", d);

                            /* do the copy */
                            m -= c;
                            r = q.wrapping_sub(d as usize);
                            if r < (*s).window { /* wrap if needed */
                                loop {
                                    r = r.wrapping_offset((*s).end.offset_from((*s).window)); /* force pointer in window */
                                    if !(r < (*s).window) { /* covers invalid distances */
                                        break;
                                    }
                                }
                                e = (*s).end.offset_from(r) as uInt;
                                if c > e {
                                    c -= e; /* wrapped copy */
                                    loop {
                                        COPYBYTE!();
                                        e -= 1;
                                        if e == 0 {
                                            break;
                                        }
                                    }
                                    r = (*s).window;
                                    loop {
                                        COPYBYTE!();
                                        c -= 1;
                                        if c == 0 {
                                            break;
                                        }
                                    }
                                } else { /* normal copy */
                                    COPYBYTE!();
                                    c -= 1;
                                    COPYBYTE!();
                                    c -= 1;
                                    loop {
                                        COPYBYTE!();
                                        c -= 1;
                                        if c == 0 {
                                            break;
                                        }
                                    }
                                }
                            } else { /* normal copy */
                                COPYBYTE!();
                                c -= 1;
                                COPYBYTE!();
                                c -= 1;
                                loop {
                                    COPYBYTE!();
                                    c -= 1;
                                    if c == 0 {
                                        break;
                                    }
                                }
                            }
                            break;
                        } else if e & 64 == 0 {
                            t = t.add((*t).base as usize);
                            t = t.add((b as uInt & inflate_mask[e as usize]) as usize);
                            e = (*t).word.what.Exop as uInt;
                        } else {
                            (*z).msg = c"invalid distance code".as_ptr().cast_mut();
                            UNGRAB!();
                            UPDATE!();
                            return Z_DATA_ERROR;
                        }
                    }
                    break;
                }
                if e & 64 == 0 {
                    t = t.add((*t).base as usize);
                    t = t.add((b as uInt & inflate_mask[e as usize]) as usize);
                    e = (*t).word.what.Exop as uInt;
                    if e == 0 {
                        DUMPBITS!((*t).word.what.Bits as uInt);
                        Tracecv!((*t).base >= 0x20 && (*t).base < 0x7f, "inflate:         * literal '{}'\n", (*t).base as u8 as char);
                        Tracecv!((*t).base < 0x20 || (*t).base >= 0x7f, "inflate:         * literal 0x{:02x}\n", (*t).base);
                        *q = (*t).base as Byte;
                        q = q.add(1);
                        m -= 1;
                        break;
                    }
                } else if e & 32 != 0 {
                    Tracevv!("inflate:         * end of block\n");
                    UNGRAB!();
                    UPDATE!();
                    return Z_STREAM_END;
                } else {
                    (*z).msg = c"invalid literal/length code".as_ptr().cast_mut();
                    UNGRAB!();
                    UPDATE!();
                    return Z_DATA_ERROR;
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
