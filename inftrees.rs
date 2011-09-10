/* inftrees.rs -- header to use inftrees.rs
 * Copyright (C) 1995-1998 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

use crate::zutil::*;
use core::ffi::{c_int, c_uint};

/* Huffman code lookup table entry--this entry is four bytes for machines
   that have 16-bit pointers (e.g. PC's in the small or medium model). */
#[repr(C)]
#[derive(Clone, Copy)]
pub struct inflate_huft {
    pub word: inflate_huft_word,
    pub more: inflate_huft_more,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union inflate_huft_word {
    pub what: inflate_huft_what,
    pub pad: *mut Bytef, /* pad structure to a power of 2 (4 bytes for
                            16-bit, 8 bytes for 32-bit machines) */
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct inflate_huft_what {
    pub Exop: Byte, /* number of extra bits or operation */
    pub Bits: Byte, /* number of bits in this code or subcode */
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union inflate_huft_more {
    pub Base: uInt,              /* literal, length base, or distance base */
    pub Next: *mut inflate_huft, /* pointer to next level of table */
}

/* inftrees.rs -- generate Huffman trees for efficient decoding
 * Copyright (C) 1995-1998 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[used]
pub static inflate_copyright: [u8; 47] = *b" inflate 1.0.7 Copyright 1995-1998 Mark Adler \0";
/*
  If you use the zlib library in a product, an acknowledgment is welcome
  in the documentation of your product. If for some reason you cannot
  include such an acknowledgment, I would appreciate that you keep this
  copyright string in the executable of your product.
 */

const inflate_huft_zero: inflate_huft = inflate_huft {
    word: inflate_huft_word { pad: core::ptr::null_mut() },
    more: inflate_huft_more { Next: core::ptr::null_mut() },
};

/* Tables for deflate from PKZIP's appnote.txt. */
static cplens: [uInt; 31] = [ /* Copy lengths for literal codes 257..285 */
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31,
        35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258, 0, 0];
        /* see note #13 above about 258 */
static cplext: [uInt; 31] = [ /* Extra bits for literal codes 257..285 */
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2,
        3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0, 112, 112]; /* 112==invalid */
static cpdist: [uInt; 30] = [ /* Copy offsets for distance codes 0..29 */
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193,
        257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145,
        8193, 12289, 16385, 24577];
static cpdext: [uInt; 30] = [ /* Extra bits for distance codes */
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6,
        7, 7, 8, 8, 9, 9, 10, 10, 11, 11,
        12, 12, 13, 13];

/*
   Huffman code decoding is performed using a multi-level table lookup.
   The fastest way to decode is to simply build a lookup table whose
   size is determined by the longest code.  However, the time it takes
   to build this table can also be a factor if the data being decoded
   is not very long.  The most common codes are necessarily the
   shortest codes, so those codes dominate the decoding time, and hence
   the speed.  The idea is you can have a shorter table that decodes the
   shorter, more probable codes, and then point to subsidiary tables for
   the longer codes.  The time it costs to decode the longer codes is
   then traded against the time it takes to make longer tables.

   This results of this trade are in the variables lbits and dbits
   below.  lbits is the number of bits the first level table for literal/
   length codes can decode in one step, and dbits is the same thing for
   the distance codes.  Subsequent tables are also less than or equal to
   those sizes.  These values may be adjusted either when all of the
   codes are shorter than that, in which case the longest code length in
   bits is used, or when the shortest code is *longer* than the requested
   table size, in which case the length of the shortest code in bits is
   used.

   There are two different values for the two tables, since they code a
   different number of possibilities each.  The literal/length table
   codes 286 possible values, or in a flat code, a little over eight
   bits.  The distance table codes 30 possible values, or a little less
   than five bits, flat.  The optimum values for speed end up being
   about one bit more than those, so lbits is 8+1 and dbits is 5+1.
   The optimum values may differ though from machine to machine, and
   possibly even between compilers.  Your mileage may vary.
 */


/* If BMAX needs to be larger than 16, then h and x[] should be uLong. */
const BMAX: usize = 15;   /* maximum bit length of any code */
const N_MAX: usize = 288; /* maximum number of codes in any set */

#[cfg(feature = "debug")]
pub static mut inflate_hufts: uInt = 0;

/* Given a list of code lengths and a maximum table size, make a set of
   tables to decode that set of codes.  Return Z_OK on success, Z_BUF_ERROR
   if the given code set is incomplete (the tables are still built in this
   case), Z_DATA_ERROR if the input is invalid (an over-subscribed set of
   lengths), or Z_MEM_ERROR if not enough memory. */
unsafe fn huft_build(
    b: *const uIntf,            /* code lengths in bits (all assumed <= BMAX) */
    mut n: uInt,                  /* number of codes (assumed <= N_MAX) */
    s: uInt,                    /* number of simple-valued codes (0..s-1) */
    d: *const uIntf,            /* list of base values for non-simple codes */
    e: *const uIntf,            /* list of extra bits for non-simple codes */
    mut t: *mut *mut inflate_huft, /* result: starting table */
    m: *mut uIntf,              /* maximum lookup bits, returns actual */
    zs: z_streamp,          /* for zalloc function */
) -> c_int {
    let mut a: uInt;                   /* counter for codes of length k */
    let mut c: [uInt; BMAX + 1] = [0; BMAX + 1]; /* bit length count table */
    let mut f: uInt;                   /* i repeats in table every f entries */
    let g: c_int;                      /* maximum code length */
    let mut h: c_int;                  /* table level */
    let mut i: uInt;                   /* counter, current code */
    let mut j: uInt;                   /* counter */
    let mut k: c_int;                  /* number of bits in current code */
    let mut l: c_int;                  /* bits per table (returned in m) */
    let mut p: *const uIntf;           /* pointer into c[], b[], or v[] */
    let mut q: *mut inflate_huft;      /* points to current table */
    let mut r: inflate_huft = inflate_huft_zero; /* table entry for structure assignment */
    let mut u: [*mut inflate_huft; BMAX] = [core::ptr::null_mut(); BMAX]; /* table stack */
    let mut v: [uInt; N_MAX] = [0; N_MAX]; /* values in order of bit length */
    let mut w: c_int;                  /* bits before this table == (l * h) */
    let mut x: [uInt; BMAX + 1] = [0; BMAX + 1]; /* bit offsets, then code stack */
    let mut xp: usize;                 /* index into x or c */
    let mut y: c_int;                  /* number of dummy codes added */
    let mut z: uInt;                   /* number of entries in current table */


    /* Generate counts for each bit length */
    p = b;
    i = n;
    loop {
        c[*p as usize] += 1; /* assume all entries <= BMAX */
        p = p.add(1);
        i -= 1;
        if i == 0 {
            break;
        }
    }
    if c[0] == n { /* null input--all zero length codes */
        *t = core::ptr::null_mut();
        *m = 0;
        return Z_OK;
    }


    /* Find minimum and maximum length, bound *m by those */
    l = *m as c_int;
    j = 1;
    while j <= BMAX as uInt {
        if c[j as usize] != 0 {
            break;
        }
        j += 1;
    }
    k = j as c_int; /* minimum code length */
    if (l as uInt) < j {
        l = j as c_int;
    }
    i = BMAX as uInt;
    while i != 0 {
        if c[i as usize] != 0 {
            break;
        }
        i -= 1;
    }
    g = i as c_int; /* maximum code length */
    if l as uInt > i {
        l = i as c_int;
    }
    *m = l as uInt;


    /* Adjust last length count to fill out codes, if needed */
    y = 1 << j;
    while j < i {
        y -= c[j as usize] as c_int;
        if y < 0 {
            return Z_DATA_ERROR;
        }
        j += 1;
        y <<= 1;
    }
    y -= c[i as usize] as c_int;
    if y < 0 {
        return Z_DATA_ERROR;
    }
    c[i as usize] += y as uInt;


    /* Generate starting offsets into the value table for each length */
    j = 0;
    x[1] = 0;
    xp = 2;
    i -= 1;
    while i != 0 { /* note that i == g from above */
        j += c[xp - 1];
        x[xp] = j;
        xp += 1;
        i -= 1;
    }


    /* Make a table of values in order of bit lengths */
    p = b;
    i = 0;
    loop {
        j = *p;
        p = p.add(1);
        if j != 0 {
            v[x[j as usize] as usize] = i;
            x[j as usize] += 1;
        }
        i += 1;
        if !(i < n) {
            break;
        }
    }
    n = x[g as usize]; /* set n to length of v */


    /* Generate the Huffman codes and for each, make the table entries */
    i = 0; /* first Huffman code is zero */
    x[0] = 0;
    p = v.as_ptr(); /* grab values in bit order */
    let v_n: *const uIntf = p.add(n as usize);
    h = -1; /* no tables yet--level -1 */
    w = -l; /* bits decoded == (l * h) */
    u[0] = core::ptr::null_mut(); /* just to keep compilers happy */
    q = core::ptr::null_mut();    /* ditto */
    z = 0;                        /* ditto */

    /* go through the bit lengths (k already is bits in shortest code) */
    while k <= g {
        a = c[k as usize];
        while a != 0 {
            a -= 1;
            /* here i is the Huffman code of length k bits for value *p */
            /* make tables up to required level */
            while k > w + l {
                h += 1;
                w += l; /* previous table always l bits */

                /* compute minimum size table less than or equal to l bits */
                z = (g - w) as uInt;
                z = if z > l as uInt { l as uInt } else { z }; /* table size upper limit */
                j = (k - w) as uInt;
                f = 1 << j;
                if f > a + 1 { /* try a k-w bit table */
                    /* too few codes for k-w bit table */
                    f -= a + 1; /* deduct codes from patterns left */
                    xp = k as usize;
                    if j < z {
                        j += 1;
                        while j < z { /* try smaller tables up to z bits */
                            f <<= 1;
                            xp += 1;
                            if f <= c[xp] {
                                break; /* enough codes to use up j bits */
                            }
                            f -= c[xp]; /* else deduct codes from patterns */
                            j += 1;
                        }
                    }
                }
                z = 1 << j; /* table entries for j-bit table */

                /* allocate and link in new table */
                q = ZALLOC!(zs, z + 1, size_of::<inflate_huft>()) as *mut inflate_huft;
                if q.is_null() {
                    if h != 0 {
                        inflate_trees_free(u[0], zs);
                    }
                    return Z_MEM_ERROR; /* not enough memory */
                }
                #[cfg(feature = "debug")]
                {
                    inflate_hufts += z + 1;
                }
                *t = q.add(1); /* link to list for huft_free() */
                t = &raw mut (*q).more.Next;
                *t = core::ptr::null_mut();
                q = q.add(1);
                u[h as usize] = q; /* table starts after link */

                /* connect to last table, if there is one */
                if h != 0 {
                    x[h as usize] = i;               /* save pattern for backing up */
                    r.word.what.Bits = l as Byte;    /* bits to dump before this table */
                    r.word.what.Exop = j as Byte;    /* bits in this table */
                    r.more.Next = q;                 /* pointer to this table */
                    j = i >> (w - l);                /* (get around Turbo C bug) */
                    *u[h as usize - 1].add(j as usize) = r; /* connect to last table */
                }
            }

            /* set up table entry in r */
            r.word.what.Bits = (k - w) as Byte;
            if p >= v_n {
                r.word.what.Exop = 128 + 64; /* out of values--invalid code */
            } else if *p < s {
                r.word.what.Exop = if *p < 256 { 0 } else { 32 + 64 }; /* 256 is end-of-block */
                r.more.Base = *p; /* simple code is just the value */
                p = p.add(1);
            } else {
                r.word.what.Exop = (*e.add((*p - s) as usize) + 16 + 64) as Byte; /* non-simple--look up in lists */
                r.more.Base = *d.add((*p - s) as usize);
                p = p.add(1);
            }

            /* fill code-like entries with r */
            f = 1 << (k - w);
            j = i >> w;
            while j < z {
                *q.add(j as usize) = r;
                j += f;
            }

            /* backwards increment the k-bit code i */
            j = 1 << (k - 1);
            while i & j != 0 {
                i ^= j;
                j >>= 1;
            }
            i ^= j;

            /* backup over finished tables */
            while (i & ((1 << w) - 1)) != x[h as usize] {
                h -= 1; /* don't need to update q */
                w -= l;
            }
        }
        k += 1;
    }


    /* Return Z_BUF_ERROR if we were given an incomplete table */
    if y != 0 && g != 1 { Z_BUF_ERROR } else { Z_OK }
}


pub unsafe fn inflate_trees_bits(
    c: *mut uIntf,               /* 19 code lengths */
    bb: *mut uIntf,              /* bits tree desired/actual depth */
    tb: *mut *mut inflate_huft,  /* bits tree result */
    z: z_streamp,            /* for zfree function */
) -> c_int {
    let mut r: c_int;

    r = huft_build(c, 19, 19, core::ptr::null(), core::ptr::null(), tb, bb, z);
    if r == Z_DATA_ERROR {
        (*z).msg = c"oversubscribed dynamic bit lengths tree".as_ptr().cast_mut();
    } else if r == Z_BUF_ERROR || *bb == 0 {
        inflate_trees_free(*tb, z);
        (*z).msg = c"incomplete dynamic bit lengths tree".as_ptr().cast_mut();
        r = Z_DATA_ERROR;
    }
    r
}


pub unsafe fn inflate_trees_dynamic(
    nl: uInt,                   /* number of literal/length codes */
    nd: uInt,                   /* number of distance codes */
    c: *mut uIntf,              /* that many (total) code lengths */
    bl: *mut uIntf,             /* literal desired/actual bit depth */
    bd: *mut uIntf,             /* distance desired/actual bit depth */
    tl: *mut *mut inflate_huft, /* literal/length tree result */
    td: *mut *mut inflate_huft, /* distance tree result */
    z: z_streamp,           /* for zfree function */
) -> c_int {
    let mut r: c_int;

    /* build literal/length tree */
    r = huft_build(c, nl, 257, cplens.as_ptr(), cplext.as_ptr(), tl, bl, z);
    if r != Z_OK || *bl == 0 {
        if r == Z_DATA_ERROR {
            (*z).msg = c"oversubscribed literal/length tree".as_ptr().cast_mut();
        } else if r != Z_MEM_ERROR {
            inflate_trees_free(*tl, z);
            (*z).msg = c"incomplete literal/length tree".as_ptr().cast_mut();
            r = Z_DATA_ERROR;
        }
        return r;
    }

    /* build distance tree */
    r = huft_build(c.add(nl as usize), nd, 0, cpdist.as_ptr(), cpdext.as_ptr(), td, bd, z);
    if r != Z_OK || (*bd == 0 && nl > 257) {
        if r == Z_DATA_ERROR {
            (*z).msg = c"oversubscribed distance tree".as_ptr().cast_mut();
        } else if r == Z_BUF_ERROR {
            #[cfg(feature = "pkzip_bug_workaround")]
            {
                r = Z_OK;
            }
            #[cfg(not(feature = "pkzip_bug_workaround"))]
            {
                inflate_trees_free(*td, z);
                (*z).msg = c"incomplete distance tree".as_ptr().cast_mut();
                r = Z_DATA_ERROR;
            }
        } else if r != Z_MEM_ERROR {
            #[cfg(not(feature = "pkzip_bug_workaround"))]
            {
                (*z).msg = c"empty distance tree with lengths".as_ptr().cast_mut();
                r = Z_DATA_ERROR;
            }
        }
        #[cfg(not(feature = "pkzip_bug_workaround"))]
        {
            inflate_trees_free(*tl, z);
            return r;
        }
    }

    /* done */
    Z_OK
}


/* build fixed tables only once--keep them here */
static mut fixed_built: c_int = 0;
const FIXEDH: usize = 530; /* number of hufts used by fixed tables */
static mut fixed_mem: [inflate_huft; FIXEDH] = [inflate_huft_zero; FIXEDH];
static mut fixed_bl: uInt = 0;
static mut fixed_bd: uInt = 0;
static mut fixed_tl: *mut inflate_huft = core::ptr::null_mut();
static mut fixed_td: *mut inflate_huft = core::ptr::null_mut();


unsafe extern "C" fn falloc(
    q: voidpf, /* opaque pointer */
    n: uInt,   /* number of items */
    s: uInt,   /* size of item */
) -> voidpf {
    let left = q as *mut intf;
    Assert!(s as usize == size_of::<inflate_huft>() && n as intf <= *left, c"inflate_trees falloc overflow");
    *left -= n as intf;
    (&raw mut fixed_mem as *mut inflate_huft).add(*left as usize) as voidpf
}


pub unsafe fn inflate_trees_fixed(
    bl: *mut uIntf,             /* literal desired/actual bit depth */
    bd: *mut uIntf,             /* distance desired/actual bit depth */
    tl: *mut *mut inflate_huft, /* literal/length tree result */
    td: *mut *mut inflate_huft, /* distance tree result */
) -> c_int {
    /* build fixed tables if not already (multiple overlapped executions ok) */
    if fixed_built == 0 {
        let mut c: [c_uint; 288] = [0; 288]; /* length list for huft_build */
        let mut z: z_stream = core::mem::zeroed(); /* for falloc function */
        let mut f: intf = FIXEDH as intf; /* number of hufts left in fixed_mem */

        /* set up fake z_stream for memory routines */
        z.zalloc = Some(falloc);
        z.zfree = None;
        z.opaque = &raw mut f as voidpf;

        /* literal table */
        for k in 0..144 {
            c[k] = 8;
        }
        for k in 144..256 {
            c[k] = 9;
        }
        for k in 256..280 {
            c[k] = 7;
        }
        for k in 280..288 {
            c[k] = 8;
        }
        fixed_bl = 7;
        huft_build(c.as_ptr(), 288, 257, cplens.as_ptr(), cplext.as_ptr(), &raw mut fixed_tl, &raw mut fixed_bl, &mut z);

        /* distance table */
        for k in 0..30 {
            c[k] = 5;
        }
        fixed_bd = 5;
        huft_build(c.as_ptr(), 30, 0, cpdist.as_ptr(), cpdext.as_ptr(), &raw mut fixed_td, &raw mut fixed_bd, &mut z);

        /* done */
        Assert!(f == 0, c"invalid build of fixed tables");
        fixed_built = 1;
    }
    *bl = fixed_bl;
    *bd = fixed_bd;
    *tl = fixed_tl;
    *td = fixed_td;
    Z_OK
}


/* Free the malloc'ed tables built by huft_build(), which makes a linked
   list of the tables it made, with the links in a dummy first entry of
   each table. */
pub unsafe fn inflate_trees_free(
    t: *mut inflate_huft, /* table to free */
    z: z_streamp,     /* for zfree function */
) -> c_int {
    let mut p: *mut inflate_huft;
    let mut q: *mut inflate_huft;
    let mut r: *mut inflate_huft;

    /* Reverse linked list */
    p = core::ptr::null_mut();
    q = t;
    while !q.is_null() {
        r = (*q.sub(1)).more.Next;
        (*q.sub(1)).more.Next = p;
        p = q;
        q = r;
    }
    /* Go through linked list, freeing from the malloced (t[-1]) address. */
    while !p.is_null() {
        p = p.sub(1);
        q = (*p).more.Next;
        ZFREE!(z, p);
        p = q;
    }
    Z_OK
}
