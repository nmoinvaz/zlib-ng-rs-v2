/* trees.rs -- output deflated data using Huffman coding
 * Copyright (C) 1995-2024 Jean-loup Gailly
 * detect_data_type() function provided freely by Cosmin Truta, 2006
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/*
 *  ALGORITHM
 *
 *      The "deflation" process uses several Huffman trees. The more
 *      common source values are represented by shorter bit sequences.
 *
 *      Each code tree is stored in a compressed form which is itself
 * a Huffman encoding of the lengths of all the code strings (in
 * ascending order by source values).  The actual code strings are
 * reconstructed from the lengths in the inflate process, as described
 * in the deflate specification.
 *
 *  REFERENCES
 *
 *      Deutsch, L.P.,"'Deflate' Compressed Data Format Specification".
 *      Available in ftp.uu.net:/pub/archiving/zip/doc/deflate-1.1.doc
 *
 *      Storer, James A.
 *          Data Compression:  Methods and Theory, pp. 49-50.
 *          Computer Science Press, 1988.  ISBN 0-7167-8156-5.
 *
 *      Sedgewick, R.
 *          Algorithms, p290.
 *          Addison-Wesley, 1983. ISBN 0-201-06672-6.
 */

use crate::deflate::*;
use crate::deflate_p::*;
use crate::trees_emit::*;
use crate::trees_tbl::*;
#[cfg(not(feature = "lit_mem"))]
use crate::zmemory::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint, c_ulong};

/* Constants */

pub const DIST_CODE_LEN: usize = 512;
/* see definition of array dist_code in trees.rs */

pub const MAX_BL_BITS: usize = 7;
/* Bit length codes must not exceed MAX_BL_BITS bits */

pub const REP_3_6: usize = 16;
/* repeat previous bit length 3-6 times (2 bits of repeat count) */

pub const REPZ_3_10: usize = 17;
/* repeat a zero length 3-10 times  (3 bits of repeat count) */

pub const REPZ_11_138: usize = 18;
/* repeat a zero length 11-138 times  (7 bits of repeat count) */

pub static extra_lbits: [c_int; LENGTH_CODES] /* extra bits for each length code */
    = [0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,5,5,5,5,0];

pub static extra_dbits: [c_int; D_CODES] /* extra bits for each distance code */
    = [0,0,0,0,1,1,2,2,3,3,4,4,5,5,6,6,7,7,8,8,9,9,10,10,11,11,12,12,13,13];

pub static extra_blbits: [c_int; BL_CODES] /* extra bits for each bit length code */
    = [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,2,3,7];

pub static bl_order: [c_uchar; BL_CODES]
    = [16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15];
 /* The lengths of the bit length codes are sent in order of decreasing
  * probability, to avoid transmitting the lengths for unused bit length codes.
  */

/* The lengths of the bit length codes are sent in order of decreasing
 * probability, to avoid transmitting the lengths for unused bit length codes.
 */

/* ===========================================================================
 * Local data. These are initialized only once.
 */

pub const fn ct(code: u16, len: u16) -> ct_data {
    ct_data { fc: ct_data_fc { code }, dl: ct_data_dl { len } }
}

#[repr(C)]
pub struct static_tree_desc {
    static_tree: *const ct_data, /* static tree or NULL */
    extra_bits: *const c_int,   /* extra bits for each code or NULL */
    extra_base: c_int,         /* base index for extra_bits */
    elems: c_int,              /* max number of elements in the tree */
    max_length: c_uint,        /* max bit length for the codes */
}

/* It only points to static tables. */
unsafe impl Sync for static_tree_desc {}

static static_l_desc: static_tree_desc = static_tree_desc {
    static_tree: &raw const static_ltree as *const ct_data,
    extra_bits: extra_lbits.as_ptr(),
    extra_base: LITERALS as c_int + 1,
    elems: L_CODES as c_int,
    max_length: MAX_BITS as c_uint,
};

static static_d_desc: static_tree_desc = static_tree_desc {
    static_tree: &raw const static_dtree as *const ct_data,
    extra_bits: extra_dbits.as_ptr(),
    extra_base: 0,
    elems: D_CODES as c_int,
    max_length: MAX_BITS as c_uint,
};

static static_bl_desc: static_tree_desc = static_tree_desc {
    static_tree: core::ptr::null(),
    extra_bits: extra_blbits.as_ptr(),
    extra_base: 0,
    elems: BL_CODES as c_int,
    max_length: MAX_BL_BITS as c_uint,
};

/* ===========================================================================
 * Local (static) routines in this file.
 */

macro_rules! MAX {
    ($a:expr, $b:expr) => {
        if $a >= $b { $a } else { $b }
    };
}

/* ===========================================================================
 * Initialize the tree data structures for a new zlib stream.
 */
pub unsafe fn zng_tr_init(s: *mut deflate_state) {
    (*s).l_desc.dyn_tree = &raw mut (*s).dyn_ltree as *mut ct_data;
    (*s).l_desc.stat_desc = &raw const static_l_desc;

    (*s).d_desc.dyn_tree = &raw mut (*s).dyn_dtree as *mut ct_data;
    (*s).d_desc.stat_desc = &raw const static_d_desc;

    (*s).bl_desc.dyn_tree = &raw mut (*s).bl_tree as *mut ct_data;
    (*s).bl_desc.stat_desc = &raw const static_bl_desc;

    (*s).bi_buf = 0;
    (*s).bi_valid = 0;
    (*s).bi_used = 0;
    #[cfg(feature = "zlib_debug")]
    {
        (*s).compressed_len = 0;
        (*s).bits_sent = 0;
    }

    /* Initialize the first block of the first file: */
    init_block(s);
}

/* ===========================================================================
 * Initialize a new block.
 */
unsafe fn init_block(s: *mut deflate_state) {
    /* Initialize the trees. */
    for n in 0..L_CODES {
        (*s).dyn_ltree[n].fc.freq = 0;
    }
    for n in 0..D_CODES {
        (*s).dyn_dtree[n].fc.freq = 0;
    }
    for n in 0..BL_CODES {
        (*s).bl_tree[n].fc.freq = 0;
    }

    (*s).dyn_ltree[END_BLOCK].fc.freq = 1;
    (*s).static_len = 0;
    (*s).opt_len = 0;
    (*s).sym_next = 0;
}

const SMALLEST: usize = 1;
/* Index within the heap array of least frequent node in the Huffman tree */


/* ===========================================================================
 * Compares to subtrees, using the tree depth as tie breaker when
 * the subtrees have equal frequency. This minimizes the worst case length.
 */
unsafe fn smaller(tree: *mut ct_data, n: c_int, m: c_int, depth: *const c_uchar) -> bool {
    let (n, m) = (n as usize, m as usize);
    (*tree.add(n)).fc.freq < (*tree.add(m)).fc.freq ||
        ((*tree.add(n)).fc.freq == (*tree.add(m)).fc.freq && *depth.add(n) <= *depth.add(m))
}

/* ===========================================================================
 * Remove the smallest element from the heap and recreate the heap with
 * one less element. Updates heap and heap_len. Used by build_tree().
 */
macro_rules! pqremove {
    ($s:expr, $depth:expr, $heap:expr, $tree:expr, $top:expr) => {
        $top = *$heap.add(SMALLEST);
        *$heap.add(SMALLEST) = *$heap.add((*$s).heap_len as usize);
        (*$s).heap_len -= 1;
        pqdownheap($depth, $heap, (*$s).heap_len, $tree, SMALLEST as c_int);
    };
}

/* ===========================================================================
 * Restore the heap property by moving down the tree starting at node k,
 * exchanging a node with the smallest of its two sons if necessary, stopping
 * when the heap property is re-established (each father smaller than its
 * two sons). Used by build_tree().
 */
#[inline]
unsafe fn pqdownheap(
    depth: *mut c_uchar,
    heap: *mut c_int,
    heap_len: c_int,
    tree: *mut ct_data, /* the tree to restore */
    mut k: c_int,       /* node to move down */
) {
    let mut j: c_int = k << 1; /* left son of k */
    let v: c_int = *heap.add(k as usize);

    while j <= heap_len {
        /* Set j to the smallest of the two sons: */
        if j < heap_len &&
            smaller(tree, *heap.add(j as usize + 1), *heap.add(j as usize), depth) {
            j += 1;
        }
        /* Exit if v is smaller than both sons */
        if smaller(tree, v, *heap.add(j as usize), depth) {
            break;
        }

        /* Exchange v with the smallest son */
        *heap.add(k as usize) = *heap.add(j as usize);
        k = j;

        /* And continue down the tree, setting j to the left son of k */
        j <<= 1;
    }
    *heap.add(k as usize) = v;
}

/* ===========================================================================
 * Construct one Huffman tree and assigns the code bit strings and lengths.
 * Update the total bit length for the current block.
 * IN assertion: the field freq is set for all tree elements.
 * OUT assertions: the fields len and code are set to the optimal bit length
 *     and corresponding code. The length opt_len is updated; static_len is
 *     also updated if stree is not null. The field max_code is set.
 */
unsafe fn build_tree(
    s: *mut deflate_state,
    desc: *mut tree_desc, /* the tree descriptor */
) {
    let depth: *mut c_uchar = &raw mut (*s).depth as *mut c_uchar;
    let heap: *mut c_int = &raw mut (*s).heap as *mut c_int;
    let tree: *mut ct_data = (*desc).dyn_tree;
    let stree: *const ct_data = (*(*desc).stat_desc).static_tree;
    let elems: c_int = (*(*desc).stat_desc).elems;
    let (mut n, mut m): (c_int, c_int); /* iterate over heap elements */
    let mut max_code: c_int = -1; /* largest code with non zero frequency */
    let mut node: c_int;          /* new node being created */

    /* Construct the initial heap, with least frequent element in
     * heap[SMALLEST]. The sons of heap[n] are heap[2*n] and heap[2*n+1].
     * heap[0] is not used.
     */
    (*s).heap_len = 0;
    (*s).heap_max = HEAP_SIZE as c_int;

    for n in 0..elems {
        if (*tree.add(n as usize)).fc.freq != 0 {
            max_code = n;
            (*s).heap_len += 1;
            *heap.add((*s).heap_len as usize) = n;
            *depth.add(n as usize) = 0;
        } else {
            (*tree.add(n as usize)).dl.len = 0;
        }
    }

    /* The pkzip format requires that at least one distance code exists,
     * and that at least one bit should be sent even if there is only one
     * possible code. So to avoid special checks later on we force at least
     * two codes of non zero frequency.
     */
    while (*s).heap_len < 2 {
        node = if max_code < 2 {
            max_code += 1;
            max_code
        } else {
            0
        };
        (*s).heap_len += 1;
        *heap.add((*s).heap_len as usize) = node;
        (*tree.add(node as usize)).fc.freq = 1;
        *depth.add(node as usize) = 0;
        (*s).opt_len = (*s).opt_len.wrapping_sub(1);
        if !stree.is_null() {
            (*s).static_len = (*s).static_len.wrapping_sub((*stree.add(node as usize)).dl.len as c_uint);
        }
        /* node is 0 or 1 so it does not have extra bits */
    }
    (*desc).max_code = max_code;

    /* The elements heap[heap_len/2+1 .. heap_len] are leaves of the tree,
     * establish sub-heaps of increasing lengths:
     */
    n = (*s).heap_len / 2;
    while n >= 1 {
        pqdownheap(depth, heap, (*s).heap_len, tree, n);
        n -= 1;
    }

    /* Construct the Huffman tree by repeatedly combining the least two
     * frequent nodes.
     */
    node = elems; /* next internal node of the tree */
    loop {
        pqremove!(s, depth, heap, tree, n); /* n = node of least frequency */
        m = *heap.add(SMALLEST);            /* m = node of next least frequency */

        (*s).heap_max -= 1;
        *heap.add((*s).heap_max as usize) = n; /* keep the nodes sorted by frequency */
        (*s).heap_max -= 1;
        *heap.add((*s).heap_max as usize) = m;

        /* Create a new node father of n and m */
        (*tree.add(node as usize)).fc.freq =
            (*tree.add(n as usize)).fc.freq.wrapping_add((*tree.add(m as usize)).fc.freq);
        *depth.add(node as usize) = MAX!(*depth.add(n as usize), *depth.add(m as usize)) + 1;
        (*tree.add(m as usize)).dl.dad = node as u16;
        (*tree.add(n as usize)).dl.dad = node as u16;
        #[cfg(feature = "dump_bl_tree")]
        if tree == &raw mut (*s).bl_tree as *mut ct_data {
            eprint!(
                "\nnode {}({}), sons {}({}) {}({})",
                node, (*tree.add(node as usize)).fc.freq,
                n, (*tree.add(n as usize)).fc.freq,
                m, (*tree.add(m as usize)).fc.freq
            );
        }
        /* and insert the new node in the heap */
        *heap.add(SMALLEST) = node;
        node += 1;
        pqdownheap(depth, heap, (*s).heap_len, tree, SMALLEST as c_int);

        if !((*s).heap_len >= 2) {
            break;
        }
    }

    (*s).heap_max -= 1;
    *heap.add((*s).heap_max as usize) = *heap.add(SMALLEST);

    /* At this point, the fields freq and dad are set. We can now
     * generate the bit lengths.
     */
    gen_bitlen(s, desc);

    /* The field len is now set, we can generate the bit codes */
    gen_codes(tree, max_code, &raw mut (*s).bl_count as *mut u16);
}

/* ===========================================================================
 * Compute the optimal bit lengths for a tree and update the total bit length
 * for the current block.
 * IN assertion: the fields freq and dad are set, heap[heap_max] and
 *    above are the tree nodes sorted by increasing frequency.
 * OUT assertions: the field len is set to the optimal bit length, the
 *     array bl_count contains the frequencies for each bit length.
 *     The length opt_len is updated; static_len is also updated if stree is
 *     not null. Used by build_tree().
 */
unsafe fn gen_bitlen(
    s: *mut deflate_state,
    desc: *mut tree_desc, /* the tree descriptor */
) {
    let tree: *mut ct_data = (*desc).dyn_tree;
    let max_code: c_int = (*desc).max_code;
    let stree: *const ct_data = (*(*desc).stat_desc).static_tree;
    let extra: *const c_int = (*(*desc).stat_desc).extra_bits;
    let base: c_int = (*(*desc).stat_desc).extra_base;
    let max_length: c_uint = (*(*desc).stat_desc).max_length;
    let mut h: c_int;            /* heap index */
    let (mut n, mut m): (c_int, c_int); /* iterate over the tree elements */
    let mut bits: c_uint;        /* bit length */
    let mut xbits: c_int;        /* extra bits */
    let mut f: u16;              /* frequency */
    let mut overflow: c_int = 0; /* number of elements with bit length too large */

    for bits in 0..=MAX_BITS {
        (*s).bl_count[bits] = 0;
    }

    /* In a first pass, compute the optimal bit lengths (which may
     * overflow in the case of the bit length tree).
     */
    (*tree.add((*s).heap[(*s).heap_max as usize] as usize)).dl.len = 0; /* root of the heap */

    h = (*s).heap_max + 1;
    while h < HEAP_SIZE as c_int {
        n = (*s).heap[h as usize];
        h += 1;
        bits = (*tree.add((*tree.add(n as usize)).dl.dad as usize)).dl.len as c_uint + 1;
        if bits > max_length {
            bits = max_length;
            overflow += 1;
        }
        (*tree.add(n as usize)).dl.len = bits as u16;
        /* We overwrite tree[n].Dad which is no longer needed */

        if n > max_code {
            continue; /* not a leaf node */
        }

        (*s).bl_count[bits as usize] += 1;
        xbits = 0;
        if n >= base {
            xbits = *extra.add((n - base) as usize);
        }
        f = (*tree.add(n as usize)).fc.freq;
        (*s).opt_len = (*s).opt_len.wrapping_add(f as c_uint * (bits + xbits as c_uint) as c_uint);
        if !stree.is_null() {
            (*s).static_len = (*s).static_len
                .wrapping_add(f as c_uint * ((*stree.add(n as usize)).dl.len as c_int + xbits) as c_uint);
        }
    }
    if overflow == 0 {
        return;
    }

    Tracev!("\nbit length overflow\n");
    /* This happens for example on obj2 and pic of the Calgary corpus */

    /* Find the first bit length which could increase: */
    loop {
        bits = max_length - 1;
        while (*s).bl_count[bits as usize] == 0 {
            bits -= 1;
        }
        (*s).bl_count[bits as usize] -= 1;     /* move one leaf down the tree */
        (*s).bl_count[bits as usize + 1] += 2; /* move one overflow item as its brother */
        (*s).bl_count[max_length as usize] -= 1;
        /* The brother of the overflow item also moves one step up,
         * but this does not affect bl_count[max_length]
         */
        overflow -= 2;
        if !(overflow > 0) {
            break;
        }
    }

    /* Now recompute all bit lengths, scanning in increasing frequency.
     * h is still equal to HEAP_SIZE. (It is simpler to reconstruct all
     * lengths instead of fixing only the wrong ones. This idea is taken
     * from 'ar' written by Haruhiko Okumura.)
     */
    bits = max_length;
    while bits != 0 {
        n = (*s).bl_count[bits as usize] as c_int;
        while n != 0 {
            h -= 1;
            m = (*s).heap[h as usize];
            if m > max_code {
                continue;
            }
            if (*tree.add(m as usize)).dl.len as c_uint != bits {
                Tracev!("code {} bits {}->{}\n", m, (*tree.add(m as usize)).dl.len, bits);
                (*s).opt_len = (*s).opt_len.wrapping_add((bits * (*tree.add(m as usize)).fc.freq as c_uint) as c_uint);
                (*s).opt_len = (*s).opt_len
                    .wrapping_sub(((*tree.add(m as usize)).dl.len as c_uint * (*tree.add(m as usize)).fc.freq as c_uint) as c_uint);
                (*tree.add(m as usize)).dl.len = bits as u16;
            }
            n -= 1;
        }
        bits -= 1;
    }
}

/* ===========================================================================
 * Generate the codes for a given tree and bit counts (which need not be
 * optimal).
 * IN assertion: the array bl_count contains the bit length statistics for
 * the given tree and the field len is set for all tree elements.
 * OUT assertion: the field code is set for all tree elements of non
 *     zero code length. Used by build_tree().
 */
pub unsafe fn gen_codes(
    tree: *mut ct_data, /* the tree to decorate */
    max_code: c_int,    /* largest code with non zero frequency */
    bl_count: *mut u16, /* number of codes at each bit length */
) {
    let mut next_code: [u16; MAX_BITS + 1] = [0; MAX_BITS + 1]; /* next code value for each bit length */
    let mut code: u16 = 0; /* running code value */

    /* The distribution counts are first used to generate the code values
     * without bit reversal.
     */
    for bits in 1..=MAX_BITS {
        code = ((code as c_uint + *bl_count.add(bits - 1) as c_uint) << 1) as u16;
        next_code[bits] = code;
    }
    /* Check that the bit counts in bl_count are consistent. The last code
     * must be all ones.
     */
    Assert!(
        code as c_uint + *bl_count.add(MAX_BITS) as c_uint - 1 == (1 << MAX_BITS) - 1,
        c"inconsistent bit counts"
    );
    Tracev!("\ngen_codes: max_code {} ", max_code);

    for n in 0..=max_code {
        let len: c_int = (*tree.add(n as usize)).dl.len as c_int;
        if len == 0 {
            continue;
        }
        /* Now reverse the bits */
        (*tree.add(n as usize)).fc.code = bi_reverse(next_code[len as usize], len);
        next_code[len as usize] = next_code[len as usize].wrapping_add(1);

        Tracecv!(
            tree.cast_const() != &raw const static_ltree as *const ct_data,
            "\nn {:3} {} l {:2} c {:4x} ({:x}) ",
            n,
            if ((n & 0xff) as u8).is_ascii_graphic() { n as u8 as char } else { ' ' },
            len,
            (*tree.add(n as usize)).fc.code,
            next_code[len as usize] - 1
        );
    }
}

/* ===========================================================================
 * Scan a literal or distance tree to determine the frequencies of the codes
 * in the bit length tree.
 */
unsafe fn scan_tree(
    s: *mut deflate_state,
    tree: *mut ct_data, /* the tree to be scanned */
    max_code: c_int,    /* and its largest code of non zero frequency */
) {
    let mut prevlen: c_int = -1; /* last emitted length */
    let mut curlen: c_int;       /* length of current code */
    let mut nextlen: c_int = (*tree).dl.len as c_int; /* length of next code */
    let mut count: u16 = 0;      /* repeat count of the current code */
    let mut max_count: u16 = 7;  /* max repeat count */
    let mut min_count: u16 = 4;  /* min repeat count */

    if nextlen == 0 {
        max_count = 138;
        min_count = 3;
    }
    (*tree.add(max_code as usize + 1)).dl.len = 0xffff; /* guard */

    for n in 0..=max_code {
        curlen = nextlen;
        nextlen = (*tree.add(n as usize + 1)).dl.len as c_int;
        count += 1;
        if count < max_count && curlen == nextlen {
            continue;
        } else if count < min_count {
            (*s).bl_tree[curlen as usize].fc.freq += count;
        } else if curlen != 0 {
            if curlen != prevlen {
                (*s).bl_tree[curlen as usize].fc.freq += 1;
            }
            (*s).bl_tree[REP_3_6].fc.freq += 1;
        } else if count <= 10 {
            (*s).bl_tree[REPZ_3_10].fc.freq += 1;
        } else {
            (*s).bl_tree[REPZ_11_138].fc.freq += 1;
        }
        count = 0;
        prevlen = curlen;
        if nextlen == 0 {
            max_count = 138;
            min_count = 3;
        } else if curlen == nextlen {
            max_count = 6;
            min_count = 3;
        } else {
            max_count = 7;
            min_count = 4;
        }
    }
}

/* ===========================================================================
 * Send a literal or distance tree in compressed form, using the codes in
 * bl_tree.
 */
unsafe fn send_tree(
    s: *mut deflate_state,
    tree: *mut ct_data, /* the tree to be scanned */
    max_code: c_int,    /* and its largest code of non zero frequency */
) {
    let bl_tree = &raw mut (*s).bl_tree as *mut ct_data;
    let mut prevlen: c_int = -1; /* last emitted length */
    let mut curlen: c_int;       /* length of current code */
    let mut nextlen: c_int = (*tree).dl.len as c_int; /* length of next code */
    let mut count: c_int = 0;     /* repeat count of the current code */
    let mut max_count: c_int = 7; /* max repeat count */
    let mut min_count: c_int = 4; /* min repeat count */

    /* tree[max_code+1].Len = -1; */  /* guard already set */
    if nextlen == 0 {
        max_count = 138;
        min_count = 3;
    }

    // Temp local variables
    let mut bi_valid: u32 = (*s).bi_valid as u32;
    let mut bi_buf: u64 = (*s).bi_buf;

    for n in 0..=max_code {
        curlen = nextlen;
        nextlen = (*tree.add(n as usize + 1)).dl.len as c_int;
        count += 1;
        if count < max_count && curlen == nextlen {
            continue;
        } else if count < min_count {
            while count != 0 {
                send_code!(s, curlen, bl_tree, bi_buf, bi_valid);
                count -= 1;
            }

        } else if curlen != 0 {
            if curlen != prevlen {
                send_code!(s, curlen, bl_tree, bi_buf, bi_valid);
                count -= 1;
            }
            Assert!(count >= 3 && count <= 6, c" 3_6?");
            send_code!(s, REP_3_6, bl_tree, bi_buf, bi_valid);
            send_bits!(s, count - 3, 2, bi_buf, bi_valid);

        } else if count <= 10 {
            send_code!(s, REPZ_3_10, bl_tree, bi_buf, bi_valid);
            send_bits!(s, count - 3, 3, bi_buf, bi_valid);

        } else {
            send_code!(s, REPZ_11_138, bl_tree, bi_buf, bi_valid);
            send_bits!(s, count - 11, 7, bi_buf, bi_valid);
        }
        count = 0;
        prevlen = curlen;
        if nextlen == 0 {
            max_count = 138;
            min_count = 3;
        } else if curlen == nextlen {
            max_count = 6;
            min_count = 3;
        } else {
            max_count = 7;
            min_count = 4;
        }
    }

    // Store back temp variables
    (*s).bi_buf = bi_buf;
    (*s).bi_valid = bi_valid as c_int;
}

/* ===========================================================================
 * Construct the Huffman tree for the bit lengths and return the index in
 * bl_order of the last bit length code to send.
 */
unsafe fn build_bl_tree(s: *mut deflate_state) -> c_int {
    let mut max_blindex: c_int; /* index of last bit length code of non zero freq */

    /* Determine the bit length frequencies for literal and distance trees */
    scan_tree(s, &raw mut (*s).dyn_ltree as *mut ct_data, (*s).l_desc.max_code);
    scan_tree(s, &raw mut (*s).dyn_dtree as *mut ct_data, (*s).d_desc.max_code);

    /* Build the bit length tree: */
    build_tree(s, &raw mut (*s).bl_desc);
    /* opt_len now includes the length of the tree representations, except
     * the lengths of the bit lengths codes and the 5+5+4 bits for the counts.
     */

    /* Determine the number of bit length codes to send. The pkzip format
     * requires that at least 4 bit length codes be sent. (appnote.txt says
     * 3 but the actual value used is 4.)
     */
    max_blindex = BL_CODES as c_int - 1;
    while max_blindex >= 3 {
        if (*s).bl_tree[bl_order[max_blindex as usize] as usize].dl.len != 0 {
            break;
        }
        max_blindex -= 1;
    }
    /* Update opt_len to include the bit length tree and counts */
    (*s).opt_len = (*s).opt_len.wrapping_add(3 * (max_blindex as c_uint + 1) + 5 + 5 + 4);
    Tracev!("\ndyn trees: dyn {}, stat {}", (*s).opt_len, (*s).static_len);

    max_blindex
}

/* ===========================================================================
 * Send the header for a block using dynamic Huffman trees: the counts, the
 * lengths of the bit length codes, the literal tree and the distance tree.
 * IN assertion: lcodes >= 257, dcodes >= 1, blcodes >= 4.
 */
unsafe fn send_all_trees(
    s: *mut deflate_state,
    lcodes: c_int,
    dcodes: c_int,
    blcodes: c_int,
) {
    Assert!(lcodes >= 257 && dcodes >= 1 && blcodes >= 4, c"not enough codes");
    Assert!(
        lcodes <= L_CODES as c_int && dcodes <= D_CODES as c_int && blcodes <= BL_CODES as c_int,
        c"too many codes"
    );

    // Temp local variables
    let mut bi_valid: u32 = (*s).bi_valid as u32;
    let mut bi_buf: u64 = (*s).bi_buf;

    Tracev!("\nbl counts: ");
    send_bits!(s, lcodes - 257, 5, bi_buf, bi_valid); /* not +255 as stated in appnote.txt */
    send_bits!(s, dcodes - 1,   5, bi_buf, bi_valid);
    send_bits!(s, blcodes - 4,  4, bi_buf, bi_valid); /* not -3 as stated in appnote.txt */
    for rank in 0..blcodes as usize { /* index in bl_order */
        Tracev!("\nbl code {:2} ", bl_order[rank]);
        send_bits!(s, (*s).bl_tree[bl_order[rank] as usize].dl.len as c_int, 3, bi_buf, bi_valid);
    }
    Tracev!("\nbl tree: sent {}", (*s).bits_sent);

    // Store back temp variables
    (*s).bi_buf = bi_buf;
    (*s).bi_valid = bi_valid as c_int;

    send_tree(s, &raw mut (*s).dyn_ltree as *mut ct_data, lcodes - 1); /* literal tree */
    Tracev!("\nlit tree: sent {}", (*s).bits_sent);

    send_tree(s, &raw mut (*s).dyn_dtree as *mut ct_data, dcodes - 1); /* distance tree */
    Tracev!("\ndist tree: sent {}", (*s).bits_sent);
}

/* ===========================================================================
 * Send a stored block
 */
pub unsafe fn zng_tr_stored_block(
    s: *mut deflate_state,
    buf: *mut c_uchar, /* input block */
    stored_len: u32, /* length of input block */
    last: c_int,     /* one if this is the last block for a file */
) {
    zng_tr_emit_tree(s, STORED_BLOCK, last); /* send block type */
    zng_tr_emit_align(s);                    /* align on byte boundary */
    cmpr_bits_align!(s);
    put_short(s, stored_len as u16);
    put_short(s, !stored_len as u16);
    cmpr_bits_add!(s, 32);
    sent_bits_add!(s, 32);
    if stored_len != 0 {
        core::ptr::copy_nonoverlapping(buf, (*s).pending_buf.add((*s).pending as usize), stored_len as usize);
        (*s).pending += stored_len;
        cmpr_bits_add!(s, stored_len << 3);
        sent_bits_add!(s, stored_len << 3);
    }
}

/* ===========================================================================
 * Send one empty static block to give enough lookahead for inflate.
 * This takes 10 bits, of which 7 may remain in the bit buffer.
 */
pub unsafe fn zng_tr_align(s: *mut deflate_state) {
    zng_tr_emit_tree(s, STATIC_TREES, 0);
    zng_tr_emit_end_block(s, &raw const static_ltree as *const ct_data, 0);
    zng_tr_flush_bits(s);
}

/* ===========================================================================
 * Determine the best encoding for the current block: dynamic trees, static
 * trees or store, and write out the encoded block.
 */
pub unsafe fn zng_tr_flush_block(
    s: *mut deflate_state,
    buf: *mut c_uchar, /* input block, or NULL if too old */
    stored_len: u32, /* length of input block */
    last: c_int,     /* one if this is the last block for a file */
) {
    let (mut opt_lenb, static_lenb): (c_uint, c_uint); /* opt_len and static_len in bytes */
    let mut max_blindex: c_int = 0; /* index of last bit length code of non zero freq */

    /* Build the Huffman trees unless a stored block is forced */
    if UNLIKELY((*s).sym_next == 0) {
        /* Emit an empty static tree block with no codes */
        static_lenb = 0;
        opt_lenb = static_lenb;
        (*s).static_len = 7;
    } else if (*s).level > 0 {
        /* Check if the file is binary or text */
        if (*(*s).strm).data_type == Z_UNKNOWN {
            (*(*s).strm).data_type = detect_data_type(s);
        }

        /* Construct the literal and distance trees */
        build_tree(s, &raw mut (*s).l_desc);
        Tracev!("\nlit data: dyn {}, stat {}", (*s).opt_len, (*s).static_len);

        build_tree(s, &raw mut (*s).d_desc);
        Tracev!("\ndist data: dyn {}, stat {}", (*s).opt_len, (*s).static_len);
        /* At this point, opt_len and static_len are the total bit lengths of
         * the compressed block data, excluding the tree representations.
         */

        /* Build the bit length tree for the above two trees, and get the index
         * in bl_order of the last bit length code to send.
         */
        max_blindex = build_bl_tree(s);

        /* Determine the best encoding. Compute the block lengths in bytes. */
        opt_lenb = ((*s).opt_len + 3 + 7) >> 3;
        static_lenb = ((*s).static_len + 3 + 7) >> 3;

        Tracev!(
            "\nopt {}({}) stat {}({}) stored {} lit {} ",
            opt_lenb, (*s).opt_len, static_lenb, (*s).static_len, stored_len,
            (*s).sym_next / 3
        );

        if static_lenb <= opt_lenb || (*s).strategy == Z_FIXED {
            opt_lenb = static_lenb;
        }

    } else {
        Assert!(!buf.is_null(), c"lost buf");
        static_lenb = stored_len + 5;
        opt_lenb = static_lenb; /* force a stored block */
    }

    if stored_len + 4 <= opt_lenb && !buf.is_null() {
        /* 4: two words for the lengths
         * The test buf != NULL is only necessary if LIT_BUFSIZE > WSIZE.
         * Otherwise we can't have processed more than WSIZE input bytes since
         * the last block flush, because compression would have been
         * successful. If LIT_BUFSIZE <= WSIZE, it is never too late to
         * transform a block into a stored block.
         */
        zng_tr_stored_block(s, buf, stored_len, last);

    } else if static_lenb == opt_lenb {
        zng_tr_emit_tree(s, STATIC_TREES, last);
        compress_block(s, &raw const static_ltree as *mut ct_data, &raw const static_dtree as *mut ct_data);
        cmpr_bits_add!(s, (*s).static_len);
    } else {
        zng_tr_emit_tree(s, DYN_TREES, last);
        send_all_trees(s, (*s).l_desc.max_code + 1, (*s).d_desc.max_code + 1, max_blindex + 1);
        compress_block(s, &raw mut (*s).dyn_ltree as *mut ct_data, &raw mut (*s).dyn_dtree as *mut ct_data);
        cmpr_bits_add!(s, (*s).opt_len);
    }
    Assert!((*s).compressed_len == (*s).bits_sent, c"bad compressed size");
    /* The above check is made mod 2^32, for files larger than 512 MB
     * and unsigned long implemented on 32 bits.
     */
    init_block(s);

    if last != 0 {
        zng_tr_emit_align(s);
    }
    Tracev!("\ncomprlen {}({}) ", (*s).compressed_len >> 3, (*s).compressed_len - 7 * last as c_ulong);
}

/* ===========================================================================
 * Send the block data compressed using the given Huffman trees
 */
/* One 64-bit little-endian load at sx spans the next three symbols' dist fields
 * (bits 0..15, 24..39, 48..63) and two of their literals (bits 16..23, 40..47). */
#[cfg(not(feature = "lit_mem"))]
const LIT3_DIST_MASK: u64 = 0xFFFF00FFFF00FFFF;

/* The second symbol's dist field alone, which separates a one-literal run from a two-literal
 * one once the all-three case has been ruled out. */
#[cfg(not(feature = "lit_mem"))]
const LIT3_DIST1_MASK: u64 = 0x000000FFFF000000;

/* Prepend one literal below whatever tail already holds, so entering the switch at case k
 * emits exactly the first k symbols in order. */
#[cfg(not(feature = "lit_mem"))]
#[inline(always)]
unsafe fn lit_prepend(ltree: *const ct_data, lc: c_uint, tail: &mut u64, tbits: &mut u32) {
    *tail = (*ltree.add(lc as usize)).fc.code as u64 | (*tail << (*ltree.add(lc as usize)).dl.len);
    *tbits += (*ltree.add(lc as usize)).dl.len as u32;
}

unsafe fn compress_block(
    s: *mut deflate_state,
    ltree: *mut ct_data, /* literal tree */
    dtree: *mut ct_data, /* distance tree */
) {
    let mut dist: c_uint;   /* distance of matched string */
    let mut lc: c_int;      /* match length or unmatched char (if dist == 0) */
    let mut sx: c_uint = 0; /* running index in symbol buffers */

    /* Local pointers to avoid indirection */
    let sym_next: c_uint = (*s).sym_next;
    #[cfg(feature = "lit_mem")]
    let (d_buf, l_buf): (*mut u16, *mut c_uchar) = ((*s).d_buf, (*s).l_buf);
    #[cfg(not(feature = "lit_mem"))]
    let sym_buf: *mut c_uchar = (*s).sym_buf;

    /* Keep bi_buf and bi_valid in registers across the entire loop */
    let mut bi_buf: u64 = (*s).bi_buf;
    let mut bi_valid: u32 = (*s).bi_valid as u32;

    if sym_next != 0 {
        loop {
            #[cfg(feature = "lit_mem")]
            {
                dist = *d_buf.add(sx as usize) as c_uint;
                lc = *l_buf.add(sx as usize) as c_int;
                sx += 1;
            }
            #[cfg(not(feature = "lit_mem"))]
            {
                if OPTIMAL_CMP >= 32 {
                    let dist_lc: u32 = Z_U32_FROM_LE!(zng_memread_4(sym_buf.add(sx as usize)));
                    dist = dist_lc & 0xffff;
                    lc = ((dist_lc >> 16) & 0xff) as c_int;
                } else {
                    dist = *sym_buf.add(sx as usize) as c_uint + ((*sym_buf.add(sx as usize + 1) as c_uint) << 8);
                    lc = *sym_buf.add(sx as usize + 2) as c_int;
                }
                sx += 3;
            }
            if dist == 0 {
                #[cfg(not(feature = "lit_mem"))]
                if OPTIMAL_CMP >= 64 {
                    /* Pack up to 4 consecutive literals into a single send_bits. Their codes are
                     * at most 15 bits each, so 4 fit inside the 64-bit bit buffer. */
                    let mut bits: u64 = (*ltree.add(lc as usize)).fc.code as u64;
                    let mut nbits: u32 = (*ltree.add(lc as usize)).dl.len as u32;

                    if sx + 9 <= sym_next {
                        let v: u64 = Z_U64_FROM_LE!(zng_memread_8(sym_buf.add(sx as usize)));
                        let dist_bits: u64 = v & LIT3_DIST_MASK;

                        /* A dist field is zero exactly when that symbol is a literal, so the first
                         * nonzero one ends the run. There are only three fields, so three tests
                         * locate it and no bit scan is needed. */
                        if dist_bits == 0 || v as u16 == 0 {
                            let nextra: c_uint = if dist_bits == 0 { 3 } else if v & LIT3_DIST1_MASK != 0 { 1 } else { 2 };
                            let mut tail: u64 = 0;
                            let mut tbits: u32 = 0;

                            if nextra == 3 {
                                lit_prepend(ltree, *sym_buf.add(sx as usize + 8) as c_uint, &mut tail, &mut tbits);
                            }
                            if nextra >= 2 {
                                lit_prepend(ltree, (v >> 40) as c_uint & 0xff, &mut tail, &mut tbits);
                            }
                            lit_prepend(ltree, (v >> 16) as c_uint & 0xff, &mut tail, &mut tbits);
                            bits |= tail << nbits;
                            nbits += tbits;
                            sx += 3 * nextra;
                        }
                    }
                    send_bits!(s, bits, nbits, bi_buf, bi_valid);
                } else {
                    zng_emit_lit(s, ltree, lc as c_uint, &mut bi_buf, &mut bi_valid);
                }
                #[cfg(feature = "lit_mem")]
                zng_emit_lit(s, ltree, lc as c_uint, &mut bi_buf, &mut bi_valid);
            } else {
                zng_emit_dist(s, ltree, dtree, lc as u32, dist, &mut bi_buf, &mut bi_valid);
            } /* literal or match pair ? */

            /* Check for no overlay of pending_buf on needed symbols */
            #[cfg(feature = "lit_mem")]
            Assert!((*s).pending < 2 * ((*s).lit_bufsize + sx), c"pending_buf overflow");
            #[cfg(not(feature = "lit_mem"))]
            Assert!((*s).pending < (*s).lit_bufsize + sx, c"pending_buf overflow");

            if !(sx < sym_next) {
                break;
            }
        }
    }

    zng_emit_end_block(s, ltree, 0, &mut bi_buf, &mut bi_valid);

    /* Write back to state */
    (*s).bi_buf = bi_buf;
    (*s).bi_valid = bi_valid as c_int;
}

/* ===========================================================================
 * Check if the data type is TEXT or BINARY, using the following algorithm:
 * - TEXT if the two conditions below are satisfied:
 *    a) There are no non-portable control characters belonging to the
 *       "block list" (0..6, 14..25, 28..31).
 *    b) There is at least one printable character belonging to the
 *       "allow list" (9 {TAB}, 10 {LF}, 13 {CR}, 32..255).
 * - BINARY otherwise.
 * - The following partially-portable control characters form a
 *   "gray list" that is ignored in this detection algorithm:
 *   (7 {BEL}, 8 {BS}, 11 {VT}, 12 {FF}, 26 {SUB}, 27 {ESC}).
 * IN assertion: the fields Freq of dyn_ltree are set.
 */
unsafe fn detect_data_type(s: *mut deflate_state) -> c_int {
    /* block_mask is the bit mask of block-listed bytes
     * set bits 0..6, 14..25, and 28..31
     * 0xf3ffc07f = binary 11110011111111111100000001111111
     */
    let mut block_mask: c_ulong = 0xf3ffc07f;
    let mut n: usize;

    /* Check for non-textual ("block-listed") bytes. */
    n = 0;
    while n <= 31 {
        if (block_mask & 1) != 0 && (*s).dyn_ltree[n].fc.freq != 0 {
            return Z_BINARY;
        }
        n += 1;
        block_mask >>= 1;
    }

    /* Check for textual ("allow-listed") bytes. */
    if (*s).dyn_ltree[9].fc.freq != 0 || (*s).dyn_ltree[10].fc.freq != 0 ||
        (*s).dyn_ltree[13].fc.freq != 0 {
        return Z_TEXT;
    }
    n = 32;
    while n < LITERALS {
        if (*s).dyn_ltree[n].fc.freq != 0 {
            return Z_TEXT;
        }
        n += 1;
    }

    /* There are no "block-listed" or "allow-listed" bytes:
     * this stream either is empty or has tolerated ("gray-listed") bytes only.
     */
    Z_BINARY
}

/* ===========================================================================
 * Flush the bit buffer, keeping at most 7 bits in it.
 */
pub unsafe fn zng_tr_flush_bits(s: *mut deflate_state) {
    if (*s).bi_valid >= 48 {
        put_uint32(s, (*s).bi_buf as u32);
        put_short(s, ((*s).bi_buf >> 32) as u16);
        (*s).bi_buf >>= 48;
        (*s).bi_valid -= 48;
    } else if (*s).bi_valid >= 32 {
        put_uint32(s, (*s).bi_buf as u32);
        (*s).bi_buf >>= 32;
        (*s).bi_valid -= 32;
    }
    if (*s).bi_valid >= 16 {
        put_short(s, (*s).bi_buf as u16);
        (*s).bi_buf >>= 16;
        (*s).bi_valid -= 16;
    }
    if (*s).bi_valid >= 8 {
        put_byte!(s, (*s).bi_buf);
        (*s).bi_buf >>= 8;
        (*s).bi_valid -= 8;
    }
}
