/* inftrees.rs -- header to use inftrees.rs
 * Copyright (C) 1995-2026 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

use crate::fallback_builtins::zng_bitreverse16;
use crate::inflate_p::{COMBINE_BITS, COMBINE_OP};
use crate::zmemory::*;
use crate::zutil::{LIKELY, MAX_BITS, MAX_LEN_ROOT_BITS, UNLIKELY};
#[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
use core::arch::aarch64::*;
#[cfg(all(target_arch = "x86", target_feature = "sse2"))]
use core::arch::x86::*;
#[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
use core::arch::x86_64::*;
#[cfg(target_arch = "powerpc64")]
use core::arch::asm;
use core::ffi::{c_int, c_uchar, c_uint};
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
    pub bits: c_uchar, /* bits in this part of the code */
    pub op: c_uchar,   /* operation, extra bits, table bits */
    pub val: u16, /* offset in table or code value */
}

pub const fn code(bits: c_uchar, op: c_uchar, val: u16) -> code {
    code { bits, op, val }
}

/* op values as set by inflate_table():
    00000000 - literal
    0000tttt - table link, tttt != 0 is the number of table index bits
    0001eeee - length or distance, eeee is the number of non-extra bits
    01100000 - end of block
    01000000 - invalid code
 */

/* Maximum size of the dynamic table.  The maximum number of code structures is
   2932, which is the sum of 2340 for literal/length codes and 592 for distance
   codes.  These values were found by exhaustive searches using the program
   examples/enough.c found in the zlib distributions.  The arguments to that
   program are the number of symbols, the initial root table size, and the
   maximum bit length of a code.  "enough 286 11 15" for literal/length codes
   returns 2340, and "enough 30 9 15" for distance codes returns 592.
   The initial root table size (11 or 9) is MAX_LEN_ROOT_BITS in zutil.rs and the
   distbits assignment in inflate.rs and infback.rs.  If the root table size is
   changed, then these maximum sizes would be need to be recalculated and
   updated. */
#[cfg(not(feature = "pkzip_bug_workaround"))]
pub const ENOUGH_LENS: usize = 2340;
#[cfg(not(feature = "pkzip_bug_workaround"))]
pub const ENOUGH_DISTS: usize = 592;
/* That workaround permits 288 literal/length codes and 32 distance codes.
   "enough 288 11 15" returns 2342, and "enough 32 9 15" returns 594. */
#[cfg(feature = "pkzip_bug_workaround")]
pub const ENOUGH_LENS: usize = 2342;
#[cfg(feature = "pkzip_bug_workaround")]
pub const ENOUGH_DISTS: usize = 594;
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
 * Copyright (C) 1995-2026 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[used]
pub static inflate_copyright: [u8; 47] = *b" inflate 1.3.2 Copyright 1995-2026 Mark Adler \0";
/*
  If you use the zlib library in a product, an acknowledgment is welcome
  in the documentation of your product. If for some reason you cannot
  include such an acknowledgment, I would appreciate that you keep this
  copyright string in the executable of your product.
 */

#[repr(C, align(16))]
struct aligned16<T>(T);

/* Share of the 2^MAX_BITS code space that must sit above MAX_LEN_ROOT_BITS-1 bits before the
   larger literal/length root table is worth building. */
const ROOT_GROW_MIN_SPACE: c_uint = (1 << MAX_BITS) / 256;

/* Count number of codes for each code length. */
#[inline]
unsafe fn count_lengths(lens: *mut u16, codes: c_int, count: *mut u16) {
    /* IBM...made some weird choices for VSX/VMX. Basically vec_ld has an inherent
     * endianness but we don't want to force VSX to be needed */
    #[allow(dead_code)]
    static one: aligned16<[u8; 256]> = aligned16([
        1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1,
    ]);

    #[cfg(target_arch = "powerpc64")]
    {
        /* The low halves of the registers hold the first eight lengths on little-endian processors. */
        let (sum_lo, sum_hi): (*mut u16, *mut u16) =
            if cfg!(target_endian = "big") { (count, count.add(8)) } else { (count.add(8), count) };

        asm!(
            /* s1, s2 and zero */
            "vspltisb 0, 0",
            "vspltisb 1, 0",
            "vspltisb 3, 0",
            "andi. {sym}, {codes}, 1",
            "beq 2f",
            "lhz {sym}, 0({lens})",
            "sldi {sym}, {sym}, 4",
            "lvx 0, {sym}, {one}",
            "addi {lens}, {lens}, 2",
            "2:",
            "srdi. {codes}, {codes}, 1",
            "beq 4f",
            "mtctr {codes}",
            "3:",
            "lhz {sym}, 0({lens})",
            "lhz {sym2}, 2({lens})",
            "sldi {sym}, {sym}, 4",
            "sldi {sym2}, {sym2}, 4",
            "lvx 2, {sym}, {one}",
            "lvx 4, {sym2}, {one}",
            "vaddubm 0, 0, 2",
            "vaddubm 1, 1, 4",
            "addi {lens}, {lens}, 4",
            "bdnz 3b",
            "4:",
            "vmrghb 2, 3, 0",
            "vmrghb 4, 3, 1",
            "vmrglb 0, 3, 0",
            "vmrglb 1, 3, 1",
            "vadduhm 2, 2, 4",
            "vadduhm 0, 0, 1",
            "stvx 2, 0, {sum_lo}",
            "stvx 0, 0, {sum_hi}",
            one = in(reg) &raw const one.0,
            sum_lo = in(reg) sum_lo,
            sum_hi = in(reg) sum_hi,
            codes = inout(reg) codes as usize => _,
            lens = inout(reg_nonzero) lens => _,
            sym = out(reg_nonzero) _,
            sym2 = out(reg_nonzero) _,
            out("v0") _,
            out("v1") _,
            out("v2") _,
            out("v3") _,
            out("v4") _,
            out("cr0") _,
            out("ctr") _,
            options(nostack),
        );
    }
    #[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
    {
        let mut s1: uint8x16_t = vdupq_n_u8(0);
        let mut s2: uint8x16_t = vdupq_n_u8(0);

        let p: *const u8 = &raw const one.0 as *const u8;
        if codes & 1 != 0 {
            s1 = vld1q_u8(p.add(16 * *lens as usize));
        }
        let mut sym: c_int = codes & 1;
        while sym < codes {
            s1 = vaddq_u8(s1, vld1q_u8(p.add(16 * *lens.add(sym as usize) as usize)));
            s2 = vaddq_u8(s2, vld1q_u8(p.add(16 * *lens.add(sym as usize + 1) as usize)));
            sym += 2;
        }

        vst1q_u16(count, vaddl_u8(vget_low_u8(s1), vget_low_u8(s2)));
        vst1q_u16(count.add(8), vaddl_u8(vget_high_u8(s1), vget_high_u8(s2)));
    }
    #[cfg(target_feature = "sse2")]
    {
        let mut s1: __m128i = _mm_setzero_si128();
        let mut s2: __m128i = _mm_setzero_si128();

        let p: *const u8 = &raw const one.0 as *const u8;
        if codes & 1 != 0 {
            s1 = _mm_load_si128(p.add(16 * *lens as usize) as *const __m128i);
        }
        let mut sym: c_int = codes & 1;
        while sym < codes {
            s1 = _mm_add_epi8(s1, _mm_load_si128(p.add(16 * *lens.add(sym as usize) as usize) as *const __m128i)); // vaddq_u8
            s2 = _mm_add_epi8(s2, _mm_load_si128(p.add(16 * *lens.add(sym as usize + 1) as usize) as *const __m128i));
            sym += 2;
        }

        #[cfg(target_feature = "avx2")]
        {
            let w1: __m256i = _mm256_cvtepu8_epi16(s1);
            let w2: __m256i = _mm256_cvtepu8_epi16(s2);
            let sum: __m256i = _mm256_add_epi16(w1, w2);

            _mm256_storeu_si256(count as *mut __m256i, sum);
        }
        #[cfg(not(target_feature = "avx2"))]
        {
            let zero: __m128i = _mm_setzero_si128();

            let s1_lo: __m128i = _mm_unpacklo_epi8(s1, zero);
            let s2_lo: __m128i = _mm_unpacklo_epi8(s2, zero);
            let sum_lo: __m128i = _mm_add_epi16(s1_lo, s2_lo);
            _mm_storeu_si128(count as *mut __m128i, sum_lo);

            let s1_hi: __m128i = _mm_unpackhi_epi8(s1, zero);
            let s2_hi: __m128i = _mm_unpackhi_epi8(s2, zero);
            let sum_hi: __m128i = _mm_add_epi16(s1_hi, s2_hi);
            _mm_storeu_si128(count.add(8) as *mut __m128i, sum_hi);
        }
    }
    #[cfg(not(any(target_arch = "powerpc64", all(target_arch = "aarch64", target_feature = "neon"), target_feature = "sse2")))]
    {
        for len in 0..=MAX_BITS {
            *count.add(len) = 0;
        }
        for sym in 0..codes {
            *count.add(*lens.add(sym as usize) as usize) += 1;
        }
    }
}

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
pub unsafe fn zng_inflate_table(
    r#type: codetype,
    lens: *mut u16,
    codes: c_uint,
    table: *mut *mut code,
    bits: *mut c_uint,
    work: *mut u16,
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
    let mut rhuff: u16;           /* Reversed huffman code */
    let mut huff: c_uint;         /* Huffman code */
    let mut incr: c_uint;         /* for incrementing code, index */
    let mut fill: c_uint;         /* index for replicating entries */
    let mut low: c_uint;          /* low bits for current root entry */
    let mask: c_uint;             /* mask for low root bits */
    let mut here: code = code(0, 0, 0); /* table entry for duplication */
    let mut next: *mut code;      /* next available space in table */
    let base: *const u16;  /* base value table to use */
    let extra: *const u16; /* extra bits table to use */
    let mut r#match: c_uint = 0; /* use base and extra for symbol >= match */
    let count: &mut [u16; MAX_BITS + 1] = &mut aligned16([0; MAX_BITS + 1]).0; /* number of codes of each length */
    let mut offs: [u16; MAX_BITS + 1] = [0; MAX_BITS + 1];  /* offsets in table for each length */
    static lbase: [u16; 31] = [ /* Length codes 257..285 base */
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31,
        35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258, 0, 0];
    static lext: [u16; 31] = [ /* Length codes 257..285 extra */
        16, 16, 16, 16, 16, 16, 16, 16, 17, 17, 17, 17, 18, 18, 18, 18,
        19, 19, 19, 19, 20, 20, 20, 20, 21, 21, 21, 21, 16, 199, 75];
    static dbase: [u16; 32] = [ /* Distance codes 0..29 base */
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193,
        257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145,
        8193, 12289, 16385, 24577, 0, 0];
    static dext: [u16; 32] = [ /* Distance codes 0..29 extra */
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
    count_lengths(lens, codes as c_int, count.as_mut_ptr());

    /* bound code lengths, force root to be within code lengths */
    root = *bits;
    max = MAX_BITS as c_uint;
    while max >= 1 {
        if count[max as usize] != 0 {
            break;
        }
        max -= 1;
    }
    root = MIN!(root, max);
    if UNLIKELY(max == 0) { /* no symbols to code at all */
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
    root = MAX!(root, min);

    /* Growing root doubles the table build and its footprint, a cost paid once per block, but it
       only pays off on the symbols that exceed the smaller root. Weighting count[] by the code
       space each length occupies estimates how often that happens, without decoding the block. */
    if r#type == LENS && root == MAX_LEN_ROOT_BITS {
        let mut space: c_uint = 0;
        for len in root as usize..=MAX_BITS {
            space += (count[len] as c_uint) << (MAX_BITS - len);
        }
        if space < ROOT_GROW_MIN_SPACE {
            root -= 1;
        }
    }

    /* check for an over-subscribed or incomplete set of lengths */
    left = 1;
    for len in 1..=MAX_BITS {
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
    for len in 1..MAX_BITS {
        offs[len + 1] = offs[len] + count[len];
    }

    /* sort symbols by length, by symbol order within each length */
    for sym in 0..codes {
        let l = *lens.add(sym as usize) as usize;
        if l != 0 {
            *work.add(offs[l] as usize) = sym as u16;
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

    /* The packed table fill below reads and writes each entry as a single uint32_t. */
    Assert!(size_of::<code>() == 4, c"code entry must be exactly 4 bytes");

    /* set up for code type */
    match r#type {
        CODES => {
            extra = work; /* dummy value--not used */
            base = extra;
            r#match = 20;
        }
        LENS => {
            base = lbase.as_ptr();
            extra = lext.as_ptr();
            r#match = 257;
        }
        DISTS => {
            base = dbase.as_ptr();
            extra = dext.as_ptr();
        }
    }

    /* initialize state for loop */
    rhuff = 0;            /* starting code, reversed */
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
    if (r#type == LENS && used as usize > ENOUGH_LENS) ||
        (r#type == DISTS && used as usize > ENOUGH_DISTS) {
        return 1;
    }

    /* process all codes and make table entries */
    loop {
        /* create table entry */
        here.bits = (len - drop) as c_uchar;
        let symbol = *work.add(sym as usize);
        if LIKELY(symbol as c_uint >= r#match) {
            let op: c_uint = *extra.add((symbol as c_uint - r#match) as usize) as c_uint;
            here.op = COMBINE_OP!(op, here.bits);
            here.bits = COMBINE_BITS!(here.bits, op);
            here.val = *base.add((symbol as c_uint - r#match) as usize);
        } else if symbol as c_uint + 1 < r#match {
            here.op = 0;
            here.val = symbol;
        } else {
            here.op = 32 + 64; /* end of block */
            here.val = 0;
        }

        /* replicate for those indices with low len bits equal to huff */
        incr = 1 << (len - drop);
        fill = 1 << curr;
        min = fill; /* save offset to next table */
        {
            /* `here` is a 4-byte struct that the compiler writes one field at a time.
               Read it as a packed uint32_t so each slot is filled by a single store. */
            let here_u32: u32 = zng_memread_4(&raw const here as *const u8);
            let base_ptr: *mut code = next.add((huff >> drop) as usize);
            let step4: c_uint = incr << 2;
            /* Unroll by four so the slot addresses are independent. */
            while fill >= step4 {
                zng_memwrite_4(base_ptr.add((fill - 1 * incr) as usize) as *mut u8, here_u32);
                zng_memwrite_4(base_ptr.add((fill - 2 * incr) as usize) as *mut u8, here_u32);
                zng_memwrite_4(base_ptr.add((fill - 3 * incr) as usize) as *mut u8, here_u32);
                zng_memwrite_4(base_ptr.add((fill - 4 * incr) as usize) as *mut u8, here_u32);
                fill -= step4;
            }
            while fill != 0 {
                fill -= incr;
                zng_memwrite_4(base_ptr.add(fill as usize) as *mut u8, here_u32);
            }
        }

        /* backwards increment the len-bit code huff */
        rhuff = rhuff.wrapping_add((0x8000_u32 >> (len - 1)) as u16);
        huff = zng_bitreverse16(rhuff) as c_uint;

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
            if (r#type == LENS && used as usize > ENOUGH_LENS) ||
                (r#type == DISTS && used as usize > ENOUGH_DISTS) {
                return 1;
            }

            /* point entry in root table to sub-table */
            low = huff & mask;
            (*(*table).add(low as usize)).op = curr as c_uchar;
            (*(*table).add(low as usize)).bits = root as c_uchar;
            (*(*table).add(low as usize)).val = next.offset_from(*table) as u16;
        }
    }

    /* fill in remaining table entry if code is incomplete (guaranteed to have
       at most one remaining entry, since if the code is incomplete, the
       maximum code length that was allowed to get this far is one bit) */
    if UNLIKELY(huff != 0) {
        here.op = 64; /* invalid code marker */
        here.bits = (len - drop) as c_uchar;
        here.val = 0;
        *next.add(huff as usize) = here;
    }

    /* set return parameters */
    *table = (*table).add(used as usize);
    *bits = root;
    0
}
