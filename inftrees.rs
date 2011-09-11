/* inftrees.rs -- header to use inftrees.rs
 * Copyright (C) 1995-2005, 2010 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

use core::ffi::{c_int, c_uchar, c_uint, c_ushort};
use codetype::*;

/* Structure for decoding tables.  Each entry provides either the
   information needed to do the operation requested by the code that
   indexed that table entry, or it provides a pointer to another
   table that indexes more bits of the code.  op indicates whether
   the entry is a pointer to another table, a literal, a length or
   distance, an end-of-block, or an invalid code.  For a table
   pointer, the low four bits of op is the number of index bits of
   that table.  For a length or distance, the low four bits of op
   is the number of extra bits to get after the code.  bits is
   the number of bits in this code or part of the code to drop off
   of the bit buffer.  val is the actual byte to output in the case
   of a literal, the base length or distance, or the offset from
   the current table to the next table.  Each entry is four bytes. */
#[repr(C)]
#[derive(Clone, Copy)]
pub struct code {
    pub op: c_uchar,   /* operation, extra bits, table bits */
    pub bits: c_uchar, /* bits in this part of the code */
    pub val: c_ushort, /* offset in table or code value */
}

pub const fn code(op: c_uchar, bits: c_uchar, val: c_ushort) -> code {
    code { op, bits, val }
}

/* op values as set by inflate_table():
    00000000 - literal
    0000tttt - table link, tttt != 0 is the number of table index bits
    0001eeee - length or distance, eeee is the number of extra bits
    01100000 - end of block
    01000000 - invalid code
 */

/* Maximum size of the dynamic table.  The maximum number of code structures is
   1444, which is the sum of 852 for literal/length codes and 592 for distance
   codes.  These values were found by exhaustive searches using the program
   examples/enough.rs found in the zlib distribtution.  The arguments to that
   program are the number of symbols, the initial root table size, and the
   maximum bit length of a code.  "enough 286 9 15" for literal/length codes
   returns returns 852, and "enough 30 6 15" for distance codes returns 592.
   The initial root table size (9 or 6) is found in the fifth argument of the
   inflate_table() calls in inflate.rs and infback.rs.  If the root table size is
   changed, then these maximum sizes would be need to be recalculated and
   updated. */
pub const ENOUGH_LENS: usize = 852;
pub const ENOUGH_DISTS: usize = 592;
pub const ENOUGH: usize = ENOUGH_LENS + ENOUGH_DISTS;

/* Type of code to build for inflate_table() */
#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
pub enum codetype {
    CODES,
    LENS,
    DISTS,
}

/* inftrees.rs -- generate Huffman trees for efficient decoding
 * Copyright (C) 1995-2010 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

const MAXBITS: usize = 15;

#[unsafe(no_mangle)]
pub static inflate_copyright: [u8; 49] = *b" inflate 1.2.5.1 Copyright 1995-2010 Mark Adler \0";
/*
  If you use the zlib library in a product, an acknowledgment is welcome
  in the documentation of your product. If for some reason you cannot
  include such an acknowledgment, I would appreciate that you keep this
  copyright string in the executable of your product.
 */

/*
   Build a set of tables to decode the provided canonical Huffman code.
   The code lengths are lens[0..codes-1].  The result starts at *table,
   whose indices are 0..2^bits-1.  work is a writable array of at least
   lens shorts, which is used as a work area.  type is the type of code
   to be generated, CODES, LENS, or DISTS.  On return, zero is success,
   -1 is an invalid code, and +1 means that ENOUGH isn't enough.  table
   on return points to the next available entry's address.  bits is the
   requested root table index bits, and on return it is the actual root
   table index bits.  It will differ if the request is greater than the
   longest code or if it is less than the shortest code.
 */
pub unsafe fn inflate_table(
    r#type: codetype,
    lens: *mut c_ushort,
    codes: c_uint,
    table: *mut *mut code,
    bits: *mut c_uint,
    work: *mut c_ushort,
) -> c_int {
    let mut len: c_uint;          /* a code's length in bits */
    let mut sym: c_uint;          /* index of code symbols */
    let mut min: c_uint;          /* minimum code length */
    let mut max: c_uint;          /* maximum code length */
    let mut root: c_uint;         /* number of index bits for root table */
    let mut curr: c_uint;         /* number of index bits for current table */
    let mut drop: c_uint;         /* code bits to drop for sub-table */
    let mut left: c_int;          /* number of prefix codes available */
    let mut used: c_uint;         /* code entries in table used */
    let mut huff: c_uint;         /* Huffman code */
    let mut incr: c_uint;         /* for incrementing code, index */
    let mut fill: c_uint;         /* index for replicating entries */
    let mut low: c_uint;          /* low bits for current root entry */
    let mask: c_uint;             /* mask for low root bits */
    let mut here: code = code(0, 0, 0); /* table entry for duplication */
    let mut next: *mut code;      /* next available space in table */
    let mut base: *const c_ushort;  /* base value table to use */
    let mut extra: *const c_ushort; /* extra bits table to use */
    let end: c_int;               /* use base and extra for symbol > end */
    let mut count: [c_ushort; MAXBITS + 1] = [0; MAXBITS + 1]; /* number of codes of each length */
    let mut offs: [c_ushort; MAXBITS + 1] = [0; MAXBITS + 1];  /* offsets in table for each length */
    static lbase: [c_ushort; 31] = [ /* Length codes 257..285 base */
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31,
        35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258, 0, 0];
    static lext: [c_ushort; 31] = [ /* Length codes 257..285 extra */
        16, 16, 16, 16, 16, 16, 16, 16, 17, 17, 17, 17, 18, 18, 18, 18,
        19, 19, 19, 19, 20, 20, 20, 20, 21, 21, 21, 21, 16, 205, 203];
    static dbase: [c_ushort; 32] = [ /* Distance codes 0..29 base */
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193,
        257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145,
        8193, 12289, 16385, 24577, 0, 0];
    static dext: [c_ushort; 32] = [ /* Distance codes 0..29 extra */
        16, 16, 16, 16, 17, 17, 18, 18, 19, 19, 20, 20, 21, 21, 22, 22,
        23, 23, 24, 24, 25, 25, 26, 26, 27, 27,
        28, 28, 29, 29, 64, 64];

    /*
       Process a set of code lengths to create a canonical Huffman code.  The
       code lengths are lens[0..codes-1].  Each length corresponds to the
       symbols 0..codes-1.  The Huffman code is generated by first sorting the
       symbols by length from short to long, and retaining the symbol order
       for codes with equal lengths.  Then the code starts with all zero bits
       for the first code of the shortest length, and the codes are integer
       increments for the same length, and zeros are appended as the length
       increases.  For the deflate format, these bits are stored backwards
       from their more natural integer increment ordering, and so when the
       decoding tables are built in the large loop below, the integer codes
       are incremented backwards.

       This routine assumes, but does not check, that all of the entries in
       lens[] are in the range 0..MAXBITS.  The caller must assure this.
       1..MAXBITS is interpreted as that code length.  zero means that that
       symbol does not occur in this code.

       The codes are sorted by computing a count of codes for each length,
       creating from that a table of starting indices for each length in the
       sorted table, and then entering the symbols in order in the sorted
       table.  The sorted table is work[], with that space being provided by
       the caller.

       The length counts are used for other purposes as well, i.e. finding
       the minimum and maximum length codes, determining if there are any
       codes at all, checking for a valid set of lengths, and looking ahead
       at length counts to determine sub-table sizes when building the
       decoding tables.
     */

    /* accumulate lengths for codes (assumes lens[] all in 0..MAXBITS) */
    for len in 0..=MAXBITS {
        count[len] = 0;
    }
    for sym in 0..codes {
        count[*lens.add(sym as usize) as usize] += 1;
    }

    /* bound code lengths, force root to be within code lengths */
    root = *bits;
    max = MAXBITS as c_uint;
    while max >= 1 {
        if count[max as usize] != 0 {
            break;
        }
        max -= 1;
    }
    if root > max {
        root = max;
    }
    if max == 0 { /* no symbols to code at all */
        here.op = 64; /* invalid code marker */
        here.bits = 1;
        here.val = 0;
        **table = here; /* make a table to force an error */
        *table = (*table).add(1);
        **table = here;
        *table = (*table).add(1);
        *bits = 1;
        return 0; /* no symbols, but wait for decoding to report error */
    }
    min = 1;
    while min < max {
        if count[min as usize] != 0 {
            break;
        }
        min += 1;
    }
    if root < min {
        root = min;
    }

    /* check for an over-subscribed or incomplete set of lengths */
    left = 1;
    for len in 1..=MAXBITS {
        left <<= 1;
        left -= count[len] as c_int;
        if left < 0 {
            return -1; /* over-subscribed */
        }
    }
    if left > 0 && (r#type == CODES || max != 1) {
        return -1; /* incomplete set */
    }

    /* generate offsets into symbol table for each length for sorting */
    offs[1] = 0;
    for len in 1..MAXBITS {
        offs[len + 1] = offs[len] + count[len];
    }

    /* sort symbols by length, by symbol order within each length */
    for sym in 0..codes {
        let l = *lens.add(sym as usize) as usize;
        if l != 0 {
            *work.add(offs[l] as usize) = sym as c_ushort;
            offs[l] += 1;
        }
    }

    /*
       Create and fill in decoding tables.  In this loop, the table being
       filled is at next and has curr index bits.  The code being used is huff
       with length len.  That code is converted to an index by dropping drop
       bits off of the bottom.  For codes where len is less than drop + curr,
       those top drop + curr - len bits are incremented through all values to
       fill the table with replicated entries.

       root is the number of index bits for the root table.  When len exceeds
       root, sub-tables are created pointed to by the root entry with an index
       of the low root bits of huff.  This is saved in low to check for when a
       new sub-table should be started.  drop is zero when the root table is
       being filled, and drop is root when sub-tables are being filled.

       When a new sub-table is needed, it is necessary to look ahead in the
       code lengths to determine what size sub-table is needed.  The length
       counts are used for this, and so count[] is decremented as codes are
       entered in the tables.

       used keeps track of how many table entries have been allocated from the
       provided *table space.  It is checked for LENS and DIST tables against
       the constants ENOUGH_LENS and ENOUGH_DISTS to guard against changes in
       the initial root table size constants.  See the comments in inftrees.rs
       for more information.

       sym increments through all symbols, and the loop terminates when
       all codes of length max, i.e. all codes, have been processed.  This
       routine permits incomplete codes, so another loop after this one fills
       in the rest of the decoding tables with invalid code markers.
     */

    /* set up for code type */
    match r#type {
        CODES => {
            extra = work; /* dummy value--not used */
            base = extra;
            end = 19;
        }
        LENS => {
            base = lbase.as_ptr();
            base = base.wrapping_sub(257);
            extra = lext.as_ptr();
            extra = extra.wrapping_sub(257);
            end = 256;
        }
        DISTS => {
            base = dbase.as_ptr();
            extra = dext.as_ptr();
            end = -1;
        }
    }

    /* initialize state for loop */
    huff = 0;             /* starting code */
    sym = 0;              /* starting code symbol */
    len = min;            /* starting code length */
    next = *table;        /* current table to fill in */
    curr = root;          /* current table index bits */
    drop = 0;             /* current bits to drop from code for index */
    low = c_uint::MAX;    /* trigger new sub-table when len > root */
    used = 1 << root;     /* use root table entries */
    mask = used - 1;      /* mask for comparing low */

    /* check available table space */
    if (r#type == LENS && used as usize >= ENOUGH_LENS) ||
        (r#type == DISTS && used as usize >= ENOUGH_DISTS) {
        return 1;
    }

    /* process all codes and make table entries */
    loop {
        /* create table entry */
        here.bits = (len - drop) as c_uchar;
        let symbol = *work.add(sym as usize);
        if (symbol as c_int) < end {
            here.op = 0;
            here.val = symbol;
        } else if symbol as c_int > end {
            here.op = *extra.wrapping_add(symbol as usize) as c_uchar;
            here.val = *base.wrapping_add(symbol as usize);
        } else {
            here.op = 32 + 64; /* end of block */
            here.val = 0;
        }

        /* replicate for those indices with low len bits equal to huff */
        incr = 1 << (len - drop);
        fill = 1 << curr;
        min = fill; /* save offset to next table */
        loop {
            fill -= incr;
            *next.add(((huff >> drop) + fill) as usize) = here;
            if fill == 0 {
                break;
            }
        }

        /* backwards increment the len-bit code huff */
        incr = 1 << (len - 1);
        while huff & incr != 0 {
            incr >>= 1;
        }
        if incr != 0 {
            huff &= incr - 1;
            huff += incr;
        } else {
            huff = 0;
        }

        /* go to next symbol, update count, len */
        sym += 1;
        count[len as usize] -= 1;
        if count[len as usize] == 0 {
            if len == max {
                break;
            }
            len = *lens.add(*work.add(sym as usize) as usize) as c_uint;
        }

        /* create new sub-table if needed */
        if len > root && (huff & mask) != low {
            /* if first time, transition to sub-tables */
            if drop == 0 {
                drop = root;
            }

            /* increment past last table */
            next = next.add(min as usize); /* here min is 1 << curr */

            /* determine length of next table */
            curr = len - drop;
            left = 1 << curr;
            while curr + drop < max {
                left -= count[(curr + drop) as usize] as c_int;
                if left <= 0 {
                    break;
                }
                curr += 1;
                left <<= 1;
            }

            /* check for enough space */
            used += 1 << curr;
            if (r#type == LENS && used as usize >= ENOUGH_LENS) ||
                (r#type == DISTS && used as usize >= ENOUGH_DISTS) {
                return 1;
            }

            /* point entry in root table to sub-table */
            low = huff & mask;
            (*(*table).add(low as usize)).op = curr as c_uchar;
            (*(*table).add(low as usize)).bits = root as c_uchar;
            (*(*table).add(low as usize)).val = next.offset_from(*table) as c_ushort;
        }
    }

    /*
       Fill in rest of table for incomplete codes.  This loop is similar to the
       loop above in incrementing huff for table indices.  It is assumed that
       len is equal to curr + drop, so there is no loop needed to increment
       through high index bits.  When the current sub-table is filled, the loop
       drops back to the root table to fill in any remaining entries there.
     */
    here.op = 64; /* invalid code marker */
    here.bits = (len - drop) as c_uchar;
    here.val = 0;
    while huff != 0 {
        /* when done with sub-table, drop back to root table */
        if drop != 0 && (huff & mask) != low {
            drop = 0;
            len = root;
            next = *table;
            here.bits = len as c_uchar;
        }

        /* put invalid code marker in table */
        *next.add((huff >> drop) as usize) = here;

        /* backwards increment the len-bit code huff */
        incr = 1 << (len - 1);
        while huff & incr != 0 {
            incr >>= 1;
        }
        if incr != 0 {
            huff &= incr - 1;
            huff += incr;
        } else {
            huff = 0;
        }
    }

    /* set return parameters */
    *table = (*table).add(used as usize);
    *bits = root;
    0
}
