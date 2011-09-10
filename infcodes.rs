/* infcodes.rs -- header to use infcodes.rs
 * Copyright (C) 1995-1998 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

/* infcodes.rs -- process literals and length/distance pairs
 * Copyright (C) 1995-1998 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::infblock::*;
#[cfg(not(feature = "slow"))]
use crate::inffast::*;
use crate::inftrees::*;
use crate::infutil::*;
use crate::zutil::*;
use core::ffi::c_int;
use inflate_codes_mode::*;

pub type inflate_codes_statef = inflate_codes_state;

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
enum inflate_codes_mode { /* waiting for "i:"=input, "o:"=output, "x:"=nothing */
    START,   /* x: set up for LEN */
    LEN,     /* i: get length/literal/eob next */
    LENEXT,  /* i: getting length extra (have base) */
    DIST,    /* i: get distance next */
    DISTEXT, /* i: getting distance extra */
    COPY,    /* o: copying bytes in window, waiting for space */
    LIT,     /* o: got literal, waiting for output space */
    WASH,    /* o: got eob, possibly still output waiting */
    END,     /* x: got eob and all data flushed */
    BADCODE, /* x: got error */
}

/* inflate codes private state */
#[repr(C)]
pub struct inflate_codes_state {

    /* mode */
    mode: inflate_codes_mode, /* current inflate_codes mode */

    /* mode dependent information */
    len: uInt,
    sub: inflate_codes_sub, /* submode */

    /* mode independent information */
    lbits: Byte,              /* ltree bits decoded per branch */
    dbits: Byte,              /* dtree bits decoder per branch */
    ltree: *mut inflate_huft, /* literal/length/eob tree */
    dtree: *mut inflate_huft, /* distance tree */
}

#[repr(C)]
union inflate_codes_sub {
    code: inflate_codes_code, /* if LEN or DIST, where in tree */
    lit: uInt,                /* if LIT, literal */
    copy: inflate_codes_copy, /* if EXT or COPY, where and how much */
}

#[repr(C)]
#[derive(Clone, Copy)]
struct inflate_codes_code {
    tree: *mut inflate_huft, /* pointer into tree */
    need: uInt,              /* bits needed */
}

#[repr(C)]
#[derive(Clone, Copy)]
struct inflate_codes_copy {
    get: uInt,  /* bits to get for extra */
    dist: uInt, /* distance back to copy from */
}


pub unsafe fn inflate_codes_new(
    bl: uInt,
    bd: uInt,
    tl: *mut inflate_huft,
    td: *mut inflate_huft,
    z: z_streamp,
) -> *mut inflate_codes_statef {
    let c: *mut inflate_codes_statef;

    c = ZALLOC!(z, 1, size_of::<inflate_codes_state>()) as *mut inflate_codes_statef;
    if !c.is_null() {
        (*c).mode = START;
        (*c).lbits = bl as Byte;
        (*c).dbits = bd as Byte;
        (*c).ltree = tl;
        (*c).dtree = td;
        Tracev!("inflate:       codes new\n");
    }
    c
}


pub unsafe fn inflate_codes(s: *mut inflate_blocks_statef, z: z_streamp, mut r: c_int) -> c_int {
    let mut j: uInt;              /* temporary storage */
    let mut t: *mut inflate_huft; /* temporary pointer */
    let mut e: uInt;              /* extra bits or operation */
    let mut b: uLong;             /* bit buffer */
    let mut k: uInt;              /* bits in bit buffer */
    let mut p: *mut Bytef;        /* input data pointer */
    let mut n: uInt;              /* bytes available there */
    let mut q: *mut Bytef;        /* output window write pointer */
    let mut m: uInt;              /* bytes to end of window or read pointer */
    let mut f: *mut Bytef;        /* pointer to copy strings from */
    let c: *mut inflate_codes_statef = (*s).sub.decode.codes; /* codes state */

    infutil_defines!($, s, z, r, b, k, p, n, q, m);

    /* copy input/output information to locals (UPDATE macro restores) */
    LOAD!();

    /* process input and output based on current state */
    loop {
        match (*c).mode { /* waiting for "i:"=input, "o:"=output, "x:"=nothing */
            START => { /* x: set up for LEN */
                #[cfg(not(feature = "slow"))]
                if m >= 258 && n >= 10 {
                    UPDATE!();
                    r = inflate_fast((*c).lbits as uInt, (*c).dbits as uInt, (*c).ltree, (*c).dtree, s, z);
                    LOAD!();
                    if r != Z_OK {
                        (*c).mode = if r == Z_STREAM_END { WASH } else { BADCODE };
                        continue;
                    }
                }
                (*c).sub.code.need = (*c).lbits as uInt;
                (*c).sub.code.tree = (*c).ltree;
                (*c).mode = LEN;
            }
            LEN => { /* i: get length/literal/eob next */
                j = (*c).sub.code.need;
                NEEDBITS!(j);
                t = (*c).sub.code.tree.add((b as uInt & inflate_mask[j as usize]) as usize);
                DUMPBITS!((*t).word.what.Bits as uInt);
                e = (*t).word.what.Exop as uInt;
                if e == 0 { /* literal */
                    (*c).sub.lit = (*t).base;
                    Tracecv!((*t).base >= 0x20 && (*t).base < 0x7f, "inflate:         literal '{}'\n", (*t).base as u8 as char);
                    Tracecv!((*t).base < 0x20 || (*t).base >= 0x7f, "inflate:         literal 0x{:02x}\n", (*t).base);
                    (*c).mode = LIT;
                    continue;
                }
                if e & 16 != 0 { /* length */
                    (*c).sub.copy.get = e & 15;
                    (*c).len = (*t).base;
                    (*c).mode = LENEXT;
                    continue;
                }
                if e & 64 == 0 { /* next table */
                    (*c).sub.code.need = e;
                    (*c).sub.code.tree = t.add((*t).base as usize);
                    continue;
                }
                if e & 32 != 0 { /* end of block */
                    Tracevv!("inflate:         end of block\n");
                    (*c).mode = WASH;
                    continue;
                }
                (*c).mode = BADCODE; /* invalid code */
                (*z).msg = c"invalid literal/length code".as_ptr().cast_mut();
                r = Z_DATA_ERROR;
                LEAVE!()
            }
            LENEXT => { /* i: getting length extra (have base) */
                j = (*c).sub.copy.get;
                NEEDBITS!(j);
                (*c).len += b as uInt & inflate_mask[j as usize];
                DUMPBITS!(j);
                (*c).sub.code.need = (*c).dbits as uInt;
                (*c).sub.code.tree = (*c).dtree;
                Tracevv!("inflate:         length {}\n", (*c).len);
                (*c).mode = DIST;
            }
            DIST => { /* i: get distance next */
                j = (*c).sub.code.need;
                NEEDBITS!(j);
                t = (*c).sub.code.tree.add((b as uInt & inflate_mask[j as usize]) as usize);
                DUMPBITS!((*t).word.what.Bits as uInt);
                e = (*t).word.what.Exop as uInt;
                if e & 16 != 0 { /* distance */
                    (*c).sub.copy.get = e & 15;
                    (*c).sub.copy.dist = (*t).base;
                    (*c).mode = DISTEXT;
                    continue;
                }
                if e & 64 == 0 { /* next table */
                    (*c).sub.code.need = e;
                    (*c).sub.code.tree = t.add((*t).base as usize);
                    continue;
                }
                (*c).mode = BADCODE; /* invalid code */
                (*z).msg = c"invalid distance code".as_ptr().cast_mut();
                r = Z_DATA_ERROR;
                LEAVE!()
            }
            DISTEXT => { /* i: getting distance extra */
                j = (*c).sub.copy.get;
                NEEDBITS!(j);
                (*c).sub.copy.dist += b as uInt & inflate_mask[j as usize];
                DUMPBITS!(j);
                Tracevv!("inflate:         distance {}\n", (*c).sub.copy.dist);
                (*c).mode = COPY;
            }
            COPY => { /* o: copying bytes in window, waiting for space */
                f = if (q.offset_from((*s).window) as usize) < (*c).sub.copy.dist as usize {
                    (*s).end.offset(-((*c).sub.copy.dist as isize - q.offset_from((*s).window)))
                } else {
                    q.sub((*c).sub.copy.dist as usize)
                };
                while (*c).len != 0 {
                    NEEDOUT!();
                    OUTBYTE!(*f);
                    f = f.add(1);
                    if f == (*s).end {
                        f = (*s).window;
                    }
                    (*c).len -= 1;
                }
                (*c).mode = START;
            }
            LIT => { /* o: got literal, waiting for output space */
                NEEDOUT!();
                OUTBYTE!((*c).sub.lit);
                (*c).mode = START;
            }
            WASH => { /* o: got eob, possibly more output */
                if k > 7 { /* return unused byte, if any */
                    Assert!(k < 16, c"inflate_codes grabbed too many bytes");
                    k -= 8;
                    n += 1;
                    p = p.sub(1); /* can always return one */
                }
                FLUSH!();
                if (*s).read != (*s).write {
                    LEAVE!()
                }
                (*c).mode = END;
            }
            END => {
                r = Z_STREAM_END;
                LEAVE!()
            }
            BADCODE => { /* x: got error */
                r = Z_DATA_ERROR;
                LEAVE!()
            }
        }
    }
}


pub unsafe fn inflate_codes_free(c: *mut inflate_codes_statef, z: z_streamp) {
    ZFREE!(z, c);
    Tracev!("inflate:       codes free\n");
}
