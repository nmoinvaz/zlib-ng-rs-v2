/* infblock.rs -- header to use infblock.rs
 * Copyright (C) 1995-1998 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

/* infblock.rs -- interpret and process block types to last block
 * Copyright (C) 1995-1998 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::infcodes::*;
use crate::inftrees::*;
use crate::infutil::*;
use crate::zutil::*;
use core::ffi::c_int;
use inflate_block_mode::*;

pub type inflate_blocks_statef = inflate_blocks_state;

/* Table for deflate from PKZIP's appnote.txt. */
static border: [usize; 19] = [ /* Order of the bit length code lengths */
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

/*
   Notes beyond the 1.93a appnote.txt:

   1. Distance pointers never point before the beginning of the output
      stream.
   2. Distance pointers can point back across blocks, up to 32k away.
   3. There is an implied maximum of 7 bits for the bit length table and
      15 bits for the actual data.
   4. If only one code exists, then it is encoded using one bit.  (Zero
      would be more efficient, but perhaps a little confusing.)  If two
      codes exist, they are coded using one bit each (0 and 1).
   5. There is no way of sending zero distance codes--a dummy must be
      sent if there are none.  (History: a pre 2.0 version of PKZIP would
      store blocks with no distance codes, but this was discovered to be
      too harsh a criterion.)  Valid only for 1.93a.  2.04c does allow
      zero distance codes, which is sent as one code of zero bits in
      length.
   6. There are up to 286 literal/length codes.  Code 256 represents the
      end-of-block.  Note however that the static length tree defines
      288 codes just to fill out the Huffman codes.  Codes 286 and 287
      cannot be used though, since there is no length base or extra bits
      defined for them.  Similarily, there are up to 30 distance codes.
      However, static trees define 32 codes (all 5 bits) to fill out the
      Huffman codes, but the last two had better not show up in the data.
   7. Unzip can check dynamic Huffman blocks for complete code sets.
      The exception is that a single code would not be complete (see #4).
   8. The five bits following the block type is really the number of
      literal codes sent minus 257.
   9. Length codes 8,16,16 are interpreted as 13 length codes of 8 bits
      (1+6+6).  Therefore, to output three times the length, you output
      three codes (1+1+1), whereas to output four times the same length,
      you only need two codes (1+3).  Hmm.
  10. In the tree reconstruction algorithm, Code = Code + Increment
      only if BitLength(i) is not zero.  (Pretty obvious.)
  11. Correction: 4 Bits: # of Bit Length codes - 4     (4 - 19)
  12. Note: length code 284 can represent 227-258, but length code 285
      really is 258.  The last length deserves its own, short code
      since it gets used a lot in very redundant files.  The length
      258 is special since 258 - 3 (the min match length) is 255.
  13. The literal/length and distance code bit lengths are read as a
      single stream of lengths.  It is possible (and advantageous) for
      a repeat code (16, 17, or 18) to go across the boundary between
      the two sets of lengths.
 */


pub unsafe fn inflate_blocks_reset(
    s: *mut inflate_blocks_statef,
    z: z_streamp,
    c: *mut uLongf, /* check value on output */
) {
    if !c.is_null() {
        *c = (*s).check;
    }
    if (*s).mode == BTREE || (*s).mode == DTREE {
        ZFREE!(z, (*s).sub.trees.blens);
    }
    if (*s).mode == CODES {
        inflate_codes_free((*s).sub.decode.codes, z);
        inflate_trees_free((*s).sub.decode.td, z);
        inflate_trees_free((*s).sub.decode.tl, z);
    }
    (*s).mode = TYPE;
    (*s).bitk = 0;
    (*s).bitb = 0;
    (*s).write = (*s).window;
    (*s).read = (*s).window;
    if let Some(checkfn) = (*s).checkfn {
        (*s).check = checkfn(0, core::ptr::null(), 0);
        (*z).adler = (*s).check;
    }
    Tracev!("inflate:   blocks reset\n");
}


pub unsafe fn inflate_blocks_new(
    z: z_streamp,
    c: check_func, /* check function */
    w: uInt,       /* window size */
) -> *mut inflate_blocks_statef {
    let s: *mut inflate_blocks_statef;

    s = ZALLOC!(z, 1, size_of::<inflate_blocks_state>()) as *mut inflate_blocks_statef;
    if s.is_null() {
        return s;
    }
    (*s).window = ZALLOC!(z, 1, w) as *mut Bytef;
    if (*s).window.is_null() {
        ZFREE!(z, s);
        return core::ptr::null_mut();
    }
    (*s).end = (*s).window.add(w as usize);
    (*s).checkfn = c;
    (*s).mode = TYPE;
    Tracev!("inflate:   blocks allocated\n");
    inflate_blocks_reset(s, z, core::ptr::null_mut());
    s
}


pub unsafe fn inflate_blocks(
    s: *mut inflate_blocks_statef,
    z: z_streamp,
    mut r: c_int, /* initial return code */
) -> c_int {
    let mut t: uInt;      /* temporary storage */
    let mut b: uLong;     /* bit buffer */
    let mut k: uInt;      /* bits in bit buffer */
    let mut p: *mut Bytef; /* input data pointer */
    let mut n: uInt;      /* bytes available there */
    let mut q: *mut Bytef; /* output window write pointer */
    let mut m: uInt;      /* bytes to end of window or read pointer */

    infutil_defines!($, s, z, r, b, k, p, n, q, m);

    /* copy input/output information to locals (UPDATE macro restores) */
    LOAD!();

    /* process input based on current state */
    loop {
        match (*s).mode {
            TYPE => {
                NEEDBITS!(3);
                t = b as uInt & 7;
                (*s).last = t & 1;
                match t >> 1 {
                    0 => { /* stored */
                        Tracev!("inflate:     stored block{}\n", if (*s).last != 0 { " (last)" } else { "" });
                        DUMPBITS!(3);
                        t = k & 7; /* go to byte boundary */
                        DUMPBITS!(t);
                        (*s).mode = LENS; /* get length of stored block */
                    }
                    1 => { /* fixed */
                        Tracev!("inflate:     fixed codes block{}\n", if (*s).last != 0 { " (last)" } else { "" });
                        {
                            let (mut bl, mut bd): (uInt, uInt) = (0, 0);
                            let mut tl: *mut inflate_huft = core::ptr::null_mut();
                            let mut td: *mut inflate_huft = core::ptr::null_mut();

                            inflate_trees_fixed(&mut bl, &mut bd, &mut tl, &mut td);
                            (*s).sub.decode.codes = inflate_codes_new(bl, bd, tl, td, z);
                            if (*s).sub.decode.codes.is_null() {
                                r = Z_MEM_ERROR;
                                LEAVE!()
                            }
                            (*s).sub.decode.tl = core::ptr::null_mut(); /* don't try to free these */
                            (*s).sub.decode.td = core::ptr::null_mut();
                        }
                        DUMPBITS!(3);
                        (*s).mode = CODES;
                    }
                    2 => { /* dynamic */
                        Tracev!("inflate:     dynamic codes block{}\n", if (*s).last != 0 { " (last)" } else { "" });
                        DUMPBITS!(3);
                        (*s).mode = TABLE;
                    }
                    _ => { /* illegal */
                        DUMPBITS!(3);
                        (*s).mode = BAD;
                        (*z).msg = c"invalid block type".as_ptr().cast_mut();
                        r = Z_DATA_ERROR;
                        LEAVE!()
                    }
                }
            }
            LENS => {
                NEEDBITS!(32);
                if ((!b >> 16) & 0xffff) != (b & 0xffff) {
                    (*s).mode = BAD;
                    (*z).msg = c"invalid stored block lengths".as_ptr().cast_mut();
                    r = Z_DATA_ERROR;
                    LEAVE!()
                }
                (*s).sub.left = b as uInt & 0xffff;
                k = 0; /* dump bits */
                b = 0;
                Tracev!("inflate:       stored length {}\n", (*s).sub.left);
                (*s).mode = if (*s).sub.left != 0 { STORED } else if (*s).last != 0 { DRY } else { TYPE };
            }
            STORED => {
                if n == 0 {
                    LEAVE!()
                }
                NEEDOUT!();
                t = (*s).sub.left;
                if t > n {
                    t = n;
                }
                if t > m {
                    t = m;
                }
                zmemcpy(q, p, t);
                p = p.add(t as usize);
                n -= t;
                q = q.add(t as usize);
                m -= t;
                (*s).sub.left -= t;
                if (*s).sub.left != 0 {
                    continue;
                }
                Tracev!(
                    "inflate:       stored end, {} total out\n",
                    (*z).total_out + (if q >= (*s).read {
                        q.offset_from((*s).read)
                    } else {
                        (*s).end.offset_from((*s).read) + q.offset_from((*s).window)
                    }) as uLong
                );
                (*s).mode = if (*s).last != 0 { DRY } else { TYPE };
            }
            TABLE => {
                NEEDBITS!(14);
                t = b as uInt & 0x3fff;
                (*s).sub.trees.table = t;
                #[cfg(not(feature = "pkzip_bug_workaround"))]
                if (t & 0x1f) > 29 || ((t >> 5) & 0x1f) > 29 {
                    (*s).mode = BAD;
                    (*z).msg = c"too many length or distance symbols".as_ptr().cast_mut();
                    r = Z_DATA_ERROR;
                    LEAVE!()
                }
                t = 258 + (t & 0x1f) + ((t >> 5) & 0x1f);
                (*s).sub.trees.blens = ZALLOC!(z, t, size_of::<uInt>()) as *mut uIntf;
                if (*s).sub.trees.blens.is_null() {
                    r = Z_MEM_ERROR;
                    LEAVE!()
                }
                DUMPBITS!(14);
                (*s).sub.trees.index = 0;
                Tracev!("inflate:       table sizes ok\n");
                (*s).mode = BTREE;
            }
            BTREE => {
                while (*s).sub.trees.index < 4 + ((*s).sub.trees.table >> 10) {
                    NEEDBITS!(3);
                    *(*s).sub.trees.blens.add(border[(*s).sub.trees.index as usize]) = b as uInt & 7;
                    (*s).sub.trees.index += 1;
                    DUMPBITS!(3);
                }
                while (*s).sub.trees.index < 19 {
                    *(*s).sub.trees.blens.add(border[(*s).sub.trees.index as usize]) = 0;
                    (*s).sub.trees.index += 1;
                }
                (*s).sub.trees.bb = 7;
                r = inflate_trees_bits(
                    (*s).sub.trees.blens,
                    &raw mut (*s).sub.trees.bb,
                    &raw mut (*s).sub.trees.tb,
                    z,
                );
                if r != Z_OK {
                    ZFREE!(z, (*s).sub.trees.blens);
                    if r == Z_DATA_ERROR {
                        (*s).mode = BAD;
                    }
                    LEAVE!()
                }
                (*s).sub.trees.index = 0;
                Tracev!("inflate:       bits tree ok\n");
                (*s).mode = DTREE;
            }
            DTREE => {
                while {
                    t = (*s).sub.trees.table;
                    (*s).sub.trees.index < 258 + (t & 0x1f) + ((t >> 5) & 0x1f)
                } {
                    let h: *mut inflate_huft;
                    let (mut i, mut j, mut c): (uInt, uInt, uInt);

                    t = (*s).sub.trees.bb;
                    NEEDBITS!(t);
                    h = (*s).sub.trees.tb.add((b as uInt & inflate_mask[t as usize]) as usize);
                    t = (*h).word.what.Bits as uInt;
                    c = (*h).more.Base;
                    if c < 16 {
                        DUMPBITS!(t);
                        *(*s).sub.trees.blens.add((*s).sub.trees.index as usize) = c;
                        (*s).sub.trees.index += 1;
                    } else { /* c == 16..18 */
                        i = if c == 18 { 7 } else { c - 14 };
                        j = if c == 18 { 11 } else { 3 };
                        NEEDBITS!(t + i);
                        DUMPBITS!(t);
                        j += b as uInt & inflate_mask[i as usize];
                        DUMPBITS!(i);
                        i = (*s).sub.trees.index;
                        t = (*s).sub.trees.table;
                        if i + j > 258 + (t & 0x1f) + ((t >> 5) & 0x1f) || (c == 16 && i < 1) {
                            inflate_trees_free((*s).sub.trees.tb, z);
                            ZFREE!(z, (*s).sub.trees.blens);
                            (*s).mode = BAD;
                            (*z).msg = c"invalid bit length repeat".as_ptr().cast_mut();
                            r = Z_DATA_ERROR;
                            LEAVE!()
                        }
                        c = if c == 16 { *(*s).sub.trees.blens.add(i as usize - 1) } else { 0 };
                        loop {
                            *(*s).sub.trees.blens.add(i as usize) = c;
                            i += 1;
                            j -= 1;
                            if j == 0 {
                                break;
                            }
                        }
                        (*s).sub.trees.index = i;
                    }
                }
                inflate_trees_free((*s).sub.trees.tb, z);
                (*s).sub.trees.tb = core::ptr::null_mut();
                {
                    let (mut bl, mut bd): (uInt, uInt);
                    let mut tl: *mut inflate_huft = core::ptr::null_mut();
                    let mut td: *mut inflate_huft = core::ptr::null_mut();
                    let c: *mut inflate_codes_statef;

                    bl = 9; /* must be <= 9 for lookahead assumptions */
                    bd = 6; /* must be <= 9 for lookahead assumptions */
                    t = (*s).sub.trees.table;
                    #[cfg(feature = "debug")]
                    {
                        inflate_hufts = 0;
                    }
                    let e: c_int = inflate_trees_dynamic(
                        257 + (t & 0x1f),
                        1 + ((t >> 5) & 0x1f),
                        (*s).sub.trees.blens,
                        &mut bl,
                        &mut bd,
                        &mut tl,
                        &mut td,
                        z,
                    );
                    ZFREE!(z, (*s).sub.trees.blens);
                    if e != Z_OK {
                        if e == Z_DATA_ERROR {
                            (*s).mode = BAD;
                        }
                        r = e;
                        LEAVE!()
                    }
                    Tracev!(
                        "inflate:       trees ok, {} * {} bytes used\n",
                        { inflate_hufts }, size_of::<inflate_huft>()
                    );
                    c = inflate_codes_new(bl, bd, tl, td, z);
                    if c.is_null() {
                        inflate_trees_free(td, z);
                        inflate_trees_free(tl, z);
                        r = Z_MEM_ERROR;
                        LEAVE!()
                    }
                    (*s).sub.decode.codes = c;
                    (*s).sub.decode.tl = tl;
                    (*s).sub.decode.td = td;
                }
                (*s).mode = CODES;
            }
            CODES => {
                UPDATE!();
                r = inflate_codes(s, z, r);
                if r != Z_STREAM_END {
                    return inflate_flush(s, z, r);
                }
                r = Z_OK;
                inflate_codes_free((*s).sub.decode.codes, z);
                inflate_trees_free((*s).sub.decode.td, z);
                inflate_trees_free((*s).sub.decode.tl, z);
                LOAD!();
                Tracev!(
                    "inflate:       codes end, {} total out\n",
                    (*z).total_out + (if q >= (*s).read {
                        q.offset_from((*s).read)
                    } else {
                        (*s).end.offset_from((*s).read) + q.offset_from((*s).window)
                    }) as uLong
                );
                if (*s).last == 0 {
                    (*s).mode = TYPE;
                    continue;
                }
                if k > 7 { /* return unused byte, if any */
                    Assert!(k < 16, c"inflate_codes grabbed too many bytes");
                    k -= 8;
                    n += 1;
                    p = p.sub(1); /* can always return one */
                }
                (*s).mode = DRY;
            }
            DRY => {
                FLUSH!();
                if (*s).read != (*s).write {
                    LEAVE!()
                }
                (*s).mode = DONE;
            }
            DONE => {
                r = Z_STREAM_END;
                LEAVE!()
            }
            BAD => {
                r = Z_DATA_ERROR;
                LEAVE!()
            }
        }
    }
}


pub unsafe fn inflate_blocks_free(
    s: *mut inflate_blocks_statef,
    z: z_streamp,
) -> c_int {
    inflate_blocks_reset(s, z, core::ptr::null_mut());
    ZFREE!(z, (*s).window);
    ZFREE!(z, s);
    Tracev!("inflate:   blocks freed\n");
    Z_OK
}


pub unsafe fn inflate_set_dictionary(
    s: *mut inflate_blocks_statef,
    d: *const Bytef, /* dictionary */
    n: uInt,         /* dictionary length */
) {
    zmemcpy((*s).window, d, n);
    (*s).write = (*s).window.add(n as usize);
    (*s).read = (*s).write;
}


/* Returns true if inflate is currently at the end of a block generated
 * by Z_SYNC_FLUSH or Z_FULL_FLUSH.
 * IN assertion: s != Z_NULL
 */
pub unsafe fn inflate_blocks_sync_point(s: *mut inflate_blocks_statef) -> c_int {
    ((*s).mode == LENS) as c_int
}
