/* infutil.rs -- types and macros common to blocks and codes
 * Copyright (C) 1995-1996 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

use crate::infblock::inflate_blocks_statef;
use crate::infcodes::inflate_codes_statef;
use crate::inftrees::inflate_huft;
use crate::zutil::*;
use core::ffi::c_int;

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
pub enum inflate_block_mode {
    TYPE,   /* get type bits (3, including end bit) */
    LENS,   /* get lengths for stored */
    STORED, /* processing stored block */
    TABLE,  /* get table lengths */
    BTREE,  /* get bit lengths tree for a dynamic block */
    DTREE,  /* get length, distance trees for a dynamic block */
    CODES,  /* processing fixed or dynamic block */
    DRY,    /* output remaining window bytes */
    DONE,   /* finished last block, done */
    BAD,    /* got a data error--stuck here */
}

/* inflate blocks semi-private state */
#[repr(C)]
pub struct inflate_blocks_state {

    /* mode */
    pub mode: inflate_block_mode, /* current inflate_block mode */

    /* mode dependent information */
    pub sub: inflate_blocks_sub, /* submode */
    pub last: uInt,              /* true if this block is the last block */

    /* mode independent information */
    pub bitk: uInt,        /* bits in bit buffer */
    pub bitb: uLong,       /* bit buffer */
    pub window: *mut Bytef, /* sliding window */
    pub end: *mut Bytef,   /* one byte after sliding window */
    pub read: *mut Bytef,  /* window read pointer */
    pub write: *mut Bytef, /* window write pointer */
    pub checkfn: check_func, /* check function */
    pub check: uLong,      /* check on output */
}

#[repr(C)]
pub union inflate_blocks_sub {
    pub left: uInt,                      /* if STORED, bytes left to copy */
    pub trees: inflate_blocks_trees,     /* if DTREE, decoding info for trees */
    pub decode: inflate_blocks_decode,   /* if CODES, current state */
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct inflate_blocks_trees {
    pub table: uInt,           /* table lengths (14 bits) */
    pub index: uInt,           /* index into blens (or border) */
    pub blens: *mut uIntf,     /* bit lengths of codes */
    pub bb: uInt,              /* bit length tree depth */
    pub tb: *mut inflate_huft, /* bit length decoding tree */
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct inflate_blocks_decode {
    pub tl: *mut inflate_huft, /* trees to free */
    pub td: *mut inflate_huft,
    pub codes: *mut inflate_codes_statef,
}

/* Define the macros for inflate input/output over the given local variables. The first
   argument is a dollar sign. */
macro_rules! infutil_defines {
    ($d:tt, $s:ident, $z:ident, $r:ident, $b:ident, $k:ident, $p:ident, $n:ident, $q:ident, $m:ident) => {
        /*   update pointers and return */
        macro_rules! UPDBITS { () => { (*$s).bitb = $b; (*$s).bitk = $k; }; }
        macro_rules! UPDIN { () => {
            (*$z).avail_in = $n;
            (*$z).total_in = (*$z).total_in.wrapping_add($p.offset_from((*$z).next_in) as uLong);
            (*$z).next_in = $p;
        }; }
        macro_rules! UPDOUT { () => { (*$s).write = $q; }; }
        macro_rules! UPDATE { () => { UPDBITS!(); UPDIN!(); UPDOUT!(); }; }
        macro_rules! LEAVE { () => {{ UPDATE!(); return inflate_flush($s, $z, $r); }}; }
        /*   get bytes and bits */
        macro_rules! LOADIN { () => { $p = (*$z).next_in; $n = (*$z).avail_in; $b = (*$s).bitb; $k = (*$s).bitk; }; }
        macro_rules! NEEDBYTE { () => { if $n != 0 { $r = Z_OK; } else { LEAVE!() } }; }
        macro_rules! NEXTBYTE { () => {{ $n -= 1; $p = $p.add(1); *$p.sub(1) }}; }
        macro_rules! NEEDBITS { ($d j:expr) => {
            while $k < ($d j) { NEEDBYTE!(); $b |= (NEXTBYTE!() as uLong) << $k; $k += 8; }
        }; }
        macro_rules! DUMPBITS { ($d j:expr) => { $b >>= $d j; $k -= $d j; }; }
        /*   output bytes */
        macro_rules! WAVAIL { () => {
            (if $q < (*$s).read { (*$s).read.offset_from($q) - 1 } else { (*$s).end.offset_from($q) }) as uInt
        }; }
        macro_rules! LOADOUT { () => { $q = (*$s).write; $m = WAVAIL!(); }; }
        macro_rules! WRAP { () => {
            if $q == (*$s).end && (*$s).read != (*$s).window { $q = (*$s).window; $m = WAVAIL!(); }
        }; }
        macro_rules! FLUSH { () => { UPDOUT!(); $r = inflate_flush($s, $z, $r); LOADOUT!(); }; }
        macro_rules! NEEDOUT { () => {
            if $m == 0 { WRAP!(); if $m == 0 { FLUSH!(); WRAP!(); if $m == 0 { LEAVE!() } } }
            $r = Z_OK;
        }; }
        macro_rules! OUTBYTE { ($d a:expr) => { *$q = $d a as Byte; $q = $q.add(1); $m -= 1; }; }
        /*   load local pointers */
        macro_rules! LOAD { () => { LOADIN!(); LOADOUT!(); }; }
    };
}

/* inflate_util.c -- data and routines common to blocks and codes
 * Copyright (C) 1995-1996 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* And'ing with mask[n] masks the lower n bits */
pub static inflate_mask: [uInt; 17] = [
    0x0000,
    0x0001, 0x0003, 0x0007, 0x000f, 0x001f, 0x003f, 0x007f, 0x00ff,
    0x01ff, 0x03ff, 0x07ff, 0x0fff, 0x1fff, 0x3fff, 0x7fff, 0xffff,
];


/* copy as much as possible from the sliding window to the output area */
pub unsafe fn inflate_flush(s: *mut inflate_blocks_statef, z: *mut z_stream, mut r: c_int) -> c_int {
    let mut n: uInt;
    let (mut p, mut q): (*mut Bytef, *mut Bytef);

    /* local copies of source and destination pointers */
    p = (*z).next_out;
    q = (*s).read;

    /* compute number of bytes to copy as far as end of window */
    n = (if q <= (*s).write { (*s).write } else { (*s).end }).offset_from(q) as uInt;
    if n > (*z).avail_out {
        n = (*z).avail_out;
    }
    if n != 0 && r == Z_BUF_ERROR {
        r = Z_OK;
    }

    /* update counters */
    (*z).avail_out -= n;
    (*z).total_out += n as uLong;

    /* update check information */
    if let Some(checkfn) = (*s).checkfn {
        (*s).check = checkfn((*s).check, q, n);
        (*z).adler = (*s).check;
    }

    /* copy as far as end of window */
    zmemcpy(p, q, n);
    p = p.add(n as usize);
    q = q.add(n as usize);

    /* see if more to copy at beginning of window */
    if q == (*s).end {
        /* wrap pointers */
        q = (*s).window;
        if (*s).write == (*s).end {
            (*s).write = (*s).window;
        }

        /* compute bytes to copy */
        n = (*s).write.offset_from(q) as uInt;
        if n > (*z).avail_out {
            n = (*z).avail_out;
        }
        if n != 0 && r == Z_BUF_ERROR {
            r = Z_OK;
        }

        /* update counters */
        (*z).avail_out -= n;
        (*z).total_out += n as uLong;

        /* update check information */
        if let Some(checkfn) = (*s).checkfn {
            (*s).check = checkfn((*s).check, q, n);
            (*z).adler = (*s).check;
        }

        /* copy */
        zmemcpy(p, q, n);
        p = p.add(n as usize);
        q = q.add(n as usize);
    }

    /* update pointers */
    (*z).next_out = p;
    (*s).read = q;

    /* done */
    r
}
