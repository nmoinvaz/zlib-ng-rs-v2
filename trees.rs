/* trees.rs -- output deflated data using Huffman coding
 * Copyright (C) 1995-2017 Jean-loup Gailly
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
use crate::trees_p::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint, c_ulong};

/* The lengths of the bit length codes are sent in order of decreasing
 * probability, to avoid transmitting the lengths for unused bit length codes.
 */

/* ===========================================================================
 * Local data. These are initialized only once.
 */

pub const fn ct(code: u16, len: u16) -> ct_data {
    ct_data { fc: ct_data_fc { code }, dl: ct_data_dl { len } }
}

/* header created automatically with maketrees.rs */

pub static static_ltree: [ct_data; L_CODES + 2] = [
ct( 12, 8), ct(140, 8), ct( 76, 8), ct(204, 8), ct( 44, 8),
ct(172, 8), ct(108, 8), ct(236, 8), ct( 28, 8), ct(156, 8),
ct( 92, 8), ct(220, 8), ct( 60, 8), ct(188, 8), ct(124, 8),
ct(252, 8), ct(  2, 8), ct(130, 8), ct( 66, 8), ct(194, 8),
ct( 34, 8), ct(162, 8), ct( 98, 8), ct(226, 8), ct( 18, 8),
ct(146, 8), ct( 82, 8), ct(210, 8), ct( 50, 8), ct(178, 8),
ct(114, 8), ct(242, 8), ct( 10, 8), ct(138, 8), ct( 74, 8),
ct(202, 8), ct( 42, 8), ct(170, 8), ct(106, 8), ct(234, 8),
ct( 26, 8), ct(154, 8), ct( 90, 8), ct(218, 8), ct( 58, 8),
ct(186, 8), ct(122, 8), ct(250, 8), ct(  6, 8), ct(134, 8),
ct( 70, 8), ct(198, 8), ct( 38, 8), ct(166, 8), ct(102, 8),
ct(230, 8), ct( 22, 8), ct(150, 8), ct( 86, 8), ct(214, 8),
ct( 54, 8), ct(182, 8), ct(118, 8), ct(246, 8), ct( 14, 8),
ct(142, 8), ct( 78, 8), ct(206, 8), ct( 46, 8), ct(174, 8),
ct(110, 8), ct(238, 8), ct( 30, 8), ct(158, 8), ct( 94, 8),
ct(222, 8), ct( 62, 8), ct(190, 8), ct(126, 8), ct(254, 8),
ct(  1, 8), ct(129, 8), ct( 65, 8), ct(193, 8), ct( 33, 8),
ct(161, 8), ct( 97, 8), ct(225, 8), ct( 17, 8), ct(145, 8),
ct( 81, 8), ct(209, 8), ct( 49, 8), ct(177, 8), ct(113, 8),
ct(241, 8), ct(  9, 8), ct(137, 8), ct( 73, 8), ct(201, 8),
ct( 41, 8), ct(169, 8), ct(105, 8), ct(233, 8), ct( 25, 8),
ct(153, 8), ct( 89, 8), ct(217, 8), ct( 57, 8), ct(185, 8),
ct(121, 8), ct(249, 8), ct(  5, 8), ct(133, 8), ct( 69, 8),
ct(197, 8), ct( 37, 8), ct(165, 8), ct(101, 8), ct(229, 8),
ct( 21, 8), ct(149, 8), ct( 85, 8), ct(213, 8), ct( 53, 8),
ct(181, 8), ct(117, 8), ct(245, 8), ct( 13, 8), ct(141, 8),
ct( 77, 8), ct(205, 8), ct( 45, 8), ct(173, 8), ct(109, 8),
ct(237, 8), ct( 29, 8), ct(157, 8), ct( 93, 8), ct(221, 8),
ct( 61, 8), ct(189, 8), ct(125, 8), ct(253, 8), ct( 19, 9),
ct(275, 9), ct(147, 9), ct(403, 9), ct( 83, 9), ct(339, 9),
ct(211, 9), ct(467, 9), ct( 51, 9), ct(307, 9), ct(179, 9),
ct(435, 9), ct(115, 9), ct(371, 9), ct(243, 9), ct(499, 9),
ct( 11, 9), ct(267, 9), ct(139, 9), ct(395, 9), ct( 75, 9),
ct(331, 9), ct(203, 9), ct(459, 9), ct( 43, 9), ct(299, 9),
ct(171, 9), ct(427, 9), ct(107, 9), ct(363, 9), ct(235, 9),
ct(491, 9), ct( 27, 9), ct(283, 9), ct(155, 9), ct(411, 9),
ct( 91, 9), ct(347, 9), ct(219, 9), ct(475, 9), ct( 59, 9),
ct(315, 9), ct(187, 9), ct(443, 9), ct(123, 9), ct(379, 9),
ct(251, 9), ct(507, 9), ct(  7, 9), ct(263, 9), ct(135, 9),
ct(391, 9), ct( 71, 9), ct(327, 9), ct(199, 9), ct(455, 9),
ct( 39, 9), ct(295, 9), ct(167, 9), ct(423, 9), ct(103, 9),
ct(359, 9), ct(231, 9), ct(487, 9), ct( 23, 9), ct(279, 9),
ct(151, 9), ct(407, 9), ct( 87, 9), ct(343, 9), ct(215, 9),
ct(471, 9), ct( 55, 9), ct(311, 9), ct(183, 9), ct(439, 9),
ct(119, 9), ct(375, 9), ct(247, 9), ct(503, 9), ct( 15, 9),
ct(271, 9), ct(143, 9), ct(399, 9), ct( 79, 9), ct(335, 9),
ct(207, 9), ct(463, 9), ct( 47, 9), ct(303, 9), ct(175, 9),
ct(431, 9), ct(111, 9), ct(367, 9), ct(239, 9), ct(495, 9),
ct( 31, 9), ct(287, 9), ct(159, 9), ct(415, 9), ct( 95, 9),
ct(351, 9), ct(223, 9), ct(479, 9), ct( 63, 9), ct(319, 9),
ct(191, 9), ct(447, 9), ct(127, 9), ct(383, 9), ct(255, 9),
ct(511, 9), ct(  0, 7), ct( 64, 7), ct( 32, 7), ct( 96, 7),
ct( 16, 7), ct( 80, 7), ct( 48, 7), ct(112, 7), ct(  8, 7),
ct( 72, 7), ct( 40, 7), ct(104, 7), ct( 24, 7), ct( 88, 7),
ct( 56, 7), ct(120, 7), ct(  4, 7), ct( 68, 7), ct( 36, 7),
ct(100, 7), ct( 20, 7), ct( 84, 7), ct( 52, 7), ct(116, 7),
ct(  3, 8), ct(131, 8), ct( 67, 8), ct(195, 8), ct( 35, 8),
ct(163, 8), ct( 99, 8), ct(227, 8)
];

pub static static_dtree: [ct_data; D_CODES] = [
ct( 0, 5), ct(16, 5), ct( 8, 5), ct(24, 5), ct( 4, 5),
ct(20, 5), ct(12, 5), ct(28, 5), ct( 2, 5), ct(18, 5),
ct(10, 5), ct(26, 5), ct( 6, 5), ct(22, 5), ct(14, 5),
ct(30, 5), ct( 1, 5), ct(17, 5), ct( 9, 5), ct(25, 5),
ct( 5, 5), ct(21, 5), ct(13, 5), ct(29, 5), ct( 3, 5),
ct(19, 5), ct(11, 5), ct(27, 5), ct( 7, 5), ct(23, 5)
];

pub static zng_dist_code: [c_uchar; DIST_CODE_LEN] = [
 0,  1,  2,  3,  4,  4,  5,  5,  6,  6,  6,  6,  7,  7,  7,  7,  8,  8,  8,  8,
 8,  8,  8,  8,  9,  9,  9,  9,  9,  9,  9,  9, 10, 10, 10, 10, 10, 10, 10, 10,
10, 10, 10, 10, 10, 10, 10, 10, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11,
11, 11, 11, 11, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12,
12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 13, 13, 13, 13,
13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13,
13, 13, 13, 13, 13, 13, 13, 13, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 15, 15, 15, 15, 15, 15, 15, 15,
15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15,
15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15,
15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15,  0,  0, 16, 17,
18, 18, 19, 19, 20, 20, 20, 20, 21, 21, 21, 21, 22, 22, 22, 22, 22, 22, 22, 22,
23, 23, 23, 23, 23, 23, 23, 23, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24,
24, 24, 24, 24, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25,
26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26,
26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 27, 27, 27, 27, 27, 27, 27, 27,
27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27,
27, 27, 27, 27, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
28, 28, 28, 28, 28, 28, 28, 28, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29,
29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29,
29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29,
29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29
];

pub static zng_length_code: [c_uchar; (MAX_MATCH - MIN_MATCH + 1) as usize] = [
 0,  1,  2,  3,  4,  5,  6,  7,  8,  8,  9,  9, 10, 10, 11, 11, 12, 12, 12, 12,
13, 13, 13, 13, 14, 14, 14, 14, 15, 15, 15, 15, 16, 16, 16, 16, 16, 16, 16, 16,
17, 17, 17, 17, 17, 17, 17, 17, 18, 18, 18, 18, 18, 18, 18, 18, 19, 19, 19, 19,
19, 19, 19, 19, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 20,
21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 21, 22, 22, 22, 22,
22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 23, 23, 23, 23, 23, 23, 23, 23,
23, 23, 23, 23, 23, 23, 23, 23, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24,
24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24,
25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25,
25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 26, 26, 26, 26, 26, 26, 26, 26,
26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26,
26, 26, 26, 26, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27,
27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 28
];

pub static base_length: [c_int; LENGTH_CODES] = [
0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 20, 24, 28, 32, 40, 48, 56,
64, 80, 96, 112, 128, 160, 192, 224, 0
];

pub static base_dist: [c_int; D_CODES] = [
    0,     1,     2,     3,     4,     6,     8,    12,    16,    24,
   32,    48,    64,    96,   128,   192,   256,   384,   512,   768,
 1024,  1536,  2048,  3072,  4096,  6144,  8192, 12288, 16384, 24576
];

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
    (*s).matches = 0;
    (*s).sym_next = 0;
}

const SMALLEST: usize = 1;
/* Index within the heap array of least frequent node in the Huffman tree */


/* ===========================================================================
 * Remove the smallest element from the heap and recreate the heap with
 * one less element. Updates heap and heap_len.
 */
macro_rules! pqremove {
    ($s:expr, $tree:expr, $top:expr) => {
        $top = (*$s).heap[SMALLEST];
        (*$s).heap[SMALLEST] = (*$s).heap[(*$s).heap_len as usize];
        (*$s).heap_len -= 1;
        pqdownheap($s, $tree, SMALLEST as c_int);
    };
}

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
 * Restore the heap property by moving down the tree starting at node k,
 * exchanging a node with the smallest of its two sons if necessary, stopping
 * when the heap property is re-established (each father smaller than its
 * two sons).
 */
unsafe fn pqdownheap(
    s: *mut deflate_state,
    tree: *mut ct_data, /* the tree to restore */
    mut k: c_int,       /* node to move down */
) {
    let depth = &raw const (*s).depth as *const c_uchar;
    let v: c_int = (*s).heap[k as usize];
    let mut j: c_int = k << 1; /* left son of k */
    while j <= (*s).heap_len {
        /* Set j to the smallest of the two sons: */
        if j < (*s).heap_len &&
            smaller(tree, (*s).heap[j as usize + 1], (*s).heap[j as usize], depth) {
            j += 1;
        }
        /* Exit if v is smaller than both sons */
        if smaller(tree, v, (*s).heap[j as usize], depth) {
            break;
        }

        /* Exchange v with the smallest son */
        (*s).heap[k as usize] = (*s).heap[j as usize];
        k = j;

        /* And continue down the tree, setting j to the left son of k */
        j <<= 1;
    }
    (*s).heap[k as usize] = v;
}

/* ===========================================================================
 * Compute the optimal bit lengths for a tree and update the total bit length
 * for the current block.
 * IN assertion: the fields freq and dad are set, heap[heap_max] and
 *    above are the tree nodes sorted by increasing frequency.
 * OUT assertions: the field len is set to the optimal bit length, the
 *     array bl_count contains the frequencies for each bit length.
 *     The length opt_len is updated; static_len is also updated if stree is
 *     not null.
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
        (*s).opt_len = (*s).opt_len.wrapping_add(f as c_ulong * (bits + xbits as c_uint) as c_ulong);
        if !stree.is_null() {
            (*s).static_len = (*s).static_len
                .wrapping_add(f as c_ulong * ((*stree.add(n as usize)).dl.len as c_int + xbits) as c_ulong);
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
                (*s).opt_len = (*s).opt_len.wrapping_add((bits * (*tree.add(m as usize)).fc.freq as c_uint) as c_ulong);
                (*s).opt_len = (*s).opt_len
                    .wrapping_sub(((*tree.add(m as usize)).dl.len as c_uint * (*tree.add(m as usize)).fc.freq as c_uint) as c_ulong);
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
 *     zero code length.
 */
pub unsafe fn gen_codes(
    tree: *mut ct_data, /* the tree to decorate */
    max_code: c_int,    /* largest code with non zero frequency */
    bl_count: *mut u16, /* number of codes at each bit length */
) {
    let mut next_code: [u16; MAX_BITS + 1] = [0; MAX_BITS + 1]; /* next code value for each bit length */
    let mut code: c_uint = 0; /* running code value */

    /* The distribution counts are first used to generate the code values
     * without bit reversal.
     */
    for bits in 1..=MAX_BITS {
        code = (code + *bl_count.add(bits - 1) as c_uint) << 1;
        next_code[bits] = code as u16;
    }
    /* Check that the bit counts in bl_count are consistent. The last code
     * must be all ones.
     */
    Assert!(
        code + *bl_count.add(MAX_BITS) as c_uint - 1 == (1 << MAX_BITS) - 1,
        c"inconsistent bit counts"
    );
    Tracev!("\ngen_codes: max_code {} ", max_code);

    for n in 0..=max_code {
        let len: c_int = (*tree.add(n as usize)).dl.len as c_int;
        if len == 0 {
            continue;
        }
        /* Now reverse the bits */
        (*tree.add(n as usize)).fc.code = bi_reverse(next_code[len as usize] as c_uint, len) as u16;
        next_code[len as usize] = next_code[len as usize].wrapping_add(1);

        Tracecv!(
            tree.cast_const() != &raw const static_ltree as *const ct_data,
            "\nn {:3} {} l {:2} c {:4x} ({:x}) ",
            n,
            if n < 256 && (n as u8).is_ascii_graphic() { n as u8 as char } else { ' ' },
            len,
            (*tree.add(n as usize)).fc.code,
            next_code[len as usize] - 1
        );
    }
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
            (*s).heap[(*s).heap_len as usize] = n;
            (*s).depth[n as usize] = 0;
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
        (*s).heap[(*s).heap_len as usize] = node;
        (*tree.add(node as usize)).fc.freq = 1;
        (*s).depth[node as usize] = 0;
        (*s).opt_len = (*s).opt_len.wrapping_sub(1);
        if !stree.is_null() {
            (*s).static_len = (*s).static_len.wrapping_sub((*stree.add(node as usize)).dl.len as c_ulong);
        }
        /* node is 0 or 1 so it does not have extra bits */
    }
    (*desc).max_code = max_code;

    /* The elements heap[heap_len/2+1 .. heap_len] are leaves of the tree,
     * establish sub-heaps of increasing lengths:
     */
    n = (*s).heap_len / 2;
    while n >= 1 {
        pqdownheap(s, tree, n);
        n -= 1;
    }

    /* Construct the Huffman tree by repeatedly combining the least two
     * frequent nodes.
     */
    node = elems; /* next internal node of the tree */
    loop {
        pqremove!(s, tree, n);   /* n = node of least frequency */
        m = (*s).heap[SMALLEST]; /* m = node of next least frequency */

        (*s).heap_max -= 1;
        (*s).heap[(*s).heap_max as usize] = n; /* keep the nodes sorted by frequency */
        (*s).heap_max -= 1;
        (*s).heap[(*s).heap_max as usize] = m;

        /* Create a new node father of n and m */
        (*tree.add(node as usize)).fc.freq =
            (*tree.add(n as usize)).fc.freq.wrapping_add((*tree.add(m as usize)).fc.freq);
        (*s).depth[node as usize] = MAX!((*s).depth[n as usize], (*s).depth[m as usize]) + 1;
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
        (*s).heap[SMALLEST] = node;
        node += 1;
        pqdownheap(s, tree, SMALLEST as c_int);

        if !((*s).heap_len >= 2) {
            break;
        }
    }

    (*s).heap_max -= 1;
    (*s).heap[(*s).heap_max as usize] = (*s).heap[SMALLEST];

    /* At this point, the fields freq and dad are set. We can now
     * generate the bit lengths.
     */
    gen_bitlen(s, desc);

    /* The field len is now set, we can generate the bit codes */
    gen_codes(tree, max_code, &raw mut (*s).bl_count as *mut u16);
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
    let mut count: c_int = 0;     /* repeat count of the current code */
    let mut max_count: c_int = 7; /* max repeat count */
    let mut min_count: c_int = 4; /* min repeat count */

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
            (*s).bl_tree[curlen as usize].fc.freq += count as u16;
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
    let mut bi_buf: u32 = (*s).bi_buf;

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
    (*s).opt_len = (*s).opt_len.wrapping_add(3 * (max_blindex as c_ulong + 1) + 5 + 5 + 4);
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
    let mut bi_buf: u32 = (*s).bi_buf;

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
 * Emit literal code
 */
#[inline]
unsafe fn zng_emit_lit(s: *mut deflate_state, ltree: *const ct_data, c: c_uint) -> u32 {
    let mut bi_valid: u32 = (*s).bi_valid as u32;
    let mut bi_buf: u32 = (*s).bi_buf;

    send_code!(s, c, ltree, bi_buf, bi_valid);

    (*s).bi_valid = bi_valid as c_int;
    (*s).bi_buf = bi_buf;

    Tracecv!((c as u8).is_ascii_graphic(), " '{}' ", c as u8 as char);

    (*ltree.add(c as usize)).dl.len as u32
}

/* ===========================================================================
 * Emit match distance/length code
 */
#[inline]
unsafe fn zng_emit_dist(s: *mut deflate_state, ltree: *const ct_data, dtree: *const ct_data, mut lc: u32, mut dist: u32) -> u32 {
    let c: u32;
    let mut extra: u32;
    let mut code: u8;
    let (mut dist_bits, mut dist_bits_len): (u32, u32);
    let (mut lc_bits, mut lc_bits_len): (u32, u32);
    let mut bi_valid: u32 = (*s).bi_valid as u32;
    let mut bi_buf: u32 = (*s).bi_buf;

    /* Send the length code, len is the match length - MIN_MATCH */
    code = zng_length_code[lc as usize];
    c = code as u32 + LITERALS as u32 + 1;
    Assert!(c < L_CODES as u32, c"bad l_code");
    send_code_trace!(s, c);

    lc_bits = (*ltree.add(c as usize)).fc.code as u32;
    lc_bits_len = (*ltree.add(c as usize)).dl.len as u32;
    extra = extra_lbits[code as usize] as u32;
    if extra != 0 {
        lc -= base_length[code as usize] as u32;
        lc_bits |= lc << lc_bits_len;
        lc_bits_len += extra;
    }
    send_bits!(s, lc_bits, lc_bits_len, bi_buf, bi_valid);

    dist -= 1; /* dist is now the match distance - 1 */
    code = d_code!(dist);
    Assert!((code as usize) < D_CODES, c"bad d_code");
    send_code_trace!(s, code);

    /* Send the distance code */
    dist_bits = (*dtree.add(code as usize)).fc.code as u32;
    dist_bits_len = (*dtree.add(code as usize)).dl.len as u32;
    extra = extra_dbits[code as usize] as u32;
    if extra != 0 {
        dist -= base_dist[code as usize] as u32;
        dist_bits |= dist << dist_bits_len;
        dist_bits_len += extra;
    }
    send_bits!(s, dist_bits, dist_bits_len, bi_buf, bi_valid);

    (*s).bi_valid = bi_valid as c_int;
    (*s).bi_buf = bi_buf;

    lc_bits_len + dist_bits_len
}

/* ===========================================================================
 * Emit end block
 */
#[inline]
unsafe fn zng_emit_end_block(s: *mut deflate_state, ltree: *const ct_data, last: c_int) {
    let mut bi_valid: u32 = (*s).bi_valid as u32;
    let mut bi_buf: u32 = (*s).bi_buf;
    send_code!(s, END_BLOCK, ltree, bi_buf, bi_valid);
    (*s).bi_valid = bi_valid as c_int;
    (*s).bi_buf = bi_buf;
    (*s).block_open = 0;
    Tracev!("\n+++ Emit End Block: Last: {} Pending: {} Total Out: {}\n",
        last, (*s).pending, (*(*s).strm).total_out);
}

/* ===========================================================================
 * Emit literal and count bits
 */
pub unsafe fn zng_tr_emit_lit(s: *mut deflate_state, ltree: *const ct_data, c: c_uint) {
    cmpr_bits_add!(s, zng_emit_lit(s, ltree, c));
}

/* ===========================================================================
 * Emit match and count bits
 */
pub unsafe fn zng_tr_emit_dist(s: *mut deflate_state, ltree: *const ct_data, dtree: *const ct_data, lc: u32, dist: u32) {
    cmpr_bits_add!(s, zng_emit_dist(s, ltree, dtree, lc, dist));
}

/* ===========================================================================
 * Emit start of block
 */
pub unsafe fn zng_tr_emit_tree(s: *mut deflate_state, r#type: c_int, last: c_int) {
    let mut bi_valid: u32 = (*s).bi_valid as u32;
    let mut bi_buf: u32 = (*s).bi_buf;
    send_bits!(s, (r#type << 1) + last, 3, bi_buf, bi_valid);
    cmpr_bits_add!(s, 3);
    (*s).bi_valid = bi_valid as c_int;
    (*s).bi_buf = bi_buf;
    (*s).block_open = 1;
    Tracev!("\n--- Emit Tree: Last: {}\n", last);
}

/* ===========================================================================
 * Align bit buffer on a byte boundary and count bits
 */
pub unsafe fn zng_tr_emit_align(s: *mut deflate_state) {
    bi_windup(s); /* align on byte boundary */
    sent_bits_align!(s);
}

/* ===========================================================================
 * Emit an end block and align bit buffer if last block
 */
pub unsafe fn zng_tr_emit_end_block(s: *mut deflate_state, ltree: *const ct_data, last: c_int) {
    zng_emit_end_block(s, ltree, last);
    cmpr_bits_add!(s, 7);
    if last != 0 {
        zng_tr_emit_align(s);
    }
}

/* ===========================================================================
 * Send a stored block
 */
pub unsafe fn zng_tr_stored_block(
    s: *mut deflate_state,
    buf: *mut c_uchar, /* input block */
    stored_len: c_ulong, /* length of input block */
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
    }
    (*s).pending += stored_len as c_uint;
    cmpr_bits_add!(s, stored_len << 3);
    sent_bits_add!(s, stored_len << 3);
}

/* ===========================================================================
 * Flush the bits in the bit buffer to pending output (leaves at most 7 bits)
 */
pub unsafe fn zng_tr_flush_bits(s: *mut deflate_state) {
    bi_flush(s);
}

/* ===========================================================================
 * Send one empty static block to give enough lookahead for inflate.
 * This takes 10 bits, of which 7 may remain in the bit buffer.
 */
pub unsafe fn zng_tr_align(s: *mut deflate_state) {
    zng_tr_emit_tree(s, STATIC_TREES, 0);
    zng_tr_emit_end_block(s, &raw const static_ltree as *const ct_data, 0);
    bi_flush(s);
}

/* ===========================================================================
 * Determine the best encoding for the current block: dynamic trees, static
 * trees or store, and write out the encoded block.
 */
pub unsafe fn zng_tr_flush_block(
    s: *mut deflate_state,
    buf: *mut c_uchar, /* input block, or NULL if too old */
    stored_len: c_ulong, /* length of input block */
    last: c_int,     /* one if this is the last block for a file */
) {
    let (mut opt_lenb, static_lenb): (c_ulong, c_ulong); /* opt_len and static_len in bytes */
    let mut max_blindex: c_int = 0; /* index of last bit length code of non zero freq */

    /* Build the Huffman trees unless a stored block is forced */
    if (*s).level > 0 {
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

        if static_lenb <= opt_lenb {
            opt_lenb = static_lenb;
        }

    } else {
        Assert!(!buf.is_null(), c"lost buf");
        static_lenb = stored_len + 5;
        opt_lenb = static_lenb; /* force a stored block */
    }

    if (cfg!(feature = "force_stored") || stored_len + 4 <= opt_lenb) && !buf.is_null() {
        /* 4: two words for the lengths */
        /* The test buf != NULL is only necessary if LIT_BUFSIZE > WSIZE.
         * Otherwise we can't have processed more than WSIZE input bytes since
         * the last block flush, because compression would have been
         * successful. If LIT_BUFSIZE <= WSIZE, it is never too late to
         * transform a block into a stored block.
         */
        zng_tr_stored_block(s, buf, stored_len, last);

    } else if cfg!(feature = "force_static") || (*s).strategy == Z_FIXED || static_lenb == opt_lenb {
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
unsafe fn compress_block(
    s: *mut deflate_state,
    ltree: *mut ct_data, /* literal tree */
    dtree: *mut ct_data, /* distance tree */
) {
    let mut dist: c_uint;   /* distance of matched string */
    let mut lc: c_int;      /* match length or unmatched char (if dist == 0) */
    let mut sx: c_uint = 0; /* running index in sym_buf */

    if (*s).sym_next != 0 {
        loop {
            dist = *(*s).sym_buf.add(sx as usize) as c_uint & 0xff;
            sx += 1;
            dist += (*(*s).sym_buf.add(sx as usize) as c_uint & 0xff) << 8;
            sx += 1;
            lc = *(*s).sym_buf.add(sx as usize) as c_int;
            sx += 1;
            if dist == 0 {
                zng_emit_lit(s, ltree, lc as c_uint);
            } else {
                zng_emit_dist(s, ltree, dtree, lc as u32, dist);
            } /* literal or match pair ? */

            /* Check that the overlay between pending_buf and sym_buf is ok: */
            Assert!((*s).pending < (*s).lit_bufsize + sx, c"pending_buf overflow");

            if !(sx < (*s).sym_next) {
                break;
            }
        }
    }

    zng_emit_end_block(s, ltree, 0);
}

/* ===========================================================================
 * Check if the data type is TEXT or BINARY, using the following algorithm:
 * - TEXT if the two conditions below are satisfied:
 *    a) There are no non-portable control characters belonging to the
 *       "black list" (0..6, 14..25, 28..31).
 *    b) There is at least one printable character belonging to the
 *       "white list" (9 {TAB}, 10 {LF}, 13 {CR}, 32..255).
 * - BINARY otherwise.
 * - The following partially-portable control characters form a
 *   "gray list" that is ignored in this detection algorithm:
 *   (7 {BEL}, 8 {BS}, 11 {VT}, 12 {FF}, 26 {SUB}, 27 {ESC}).
 * IN assertion: the fields Freq of dyn_ltree are set.
 */
unsafe fn detect_data_type(s: *mut deflate_state) -> c_int {
    /* black_mask is the bit mask of black-listed bytes
     * set bits 0..6, 14..25, and 28..31
     * 0xf3ffc07f = binary 11110011111111111100000001111111
     */
    let mut black_mask: c_ulong = 0xf3ffc07f;
    let mut n: usize;

    /* Check for non-textual ("black-listed") bytes. */
    n = 0;
    while n <= 31 {
        if (black_mask & 1) != 0 && (*s).dyn_ltree[n].fc.freq != 0 {
            return Z_BINARY;
        }
        n += 1;
        black_mask >>= 1;
    }

    /* Check for textual ("white-listed") bytes. */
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

    /* There are no "black-listed" or "white-listed" bytes:
     * this stream either is empty or has tolerated ("gray-listed") bytes only.
     */
    Z_BINARY
}

/* ===========================================================================
 * Reverse the first len bits of a code, using straightforward code (a faster
 * method would use a table)
 * IN assertion: 1 <= len <= 15
 */
pub unsafe fn bi_reverse(
    mut code: c_uint, /* the value to invert */
    mut len: c_int,   /* its bit length */
) -> c_uint {
    let mut res: c_uint = 0;
    loop {
        res |= code & 1;
        code >>= 1;
        res <<= 1;
        len -= 1;
        if !(len > 0) {
            break;
        }
    }
    res >> 1
}

/* ===========================================================================
 * Flush the bit buffer, keeping at most 7 bits in it.
 */
unsafe fn bi_flush(s: *mut deflate_state) {
    if (*s).bi_valid == 32 {
        put_uint32(s, (*s).bi_buf);
        (*s).bi_buf = 0;
        (*s).bi_valid = 0;
    } else {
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
}

/* ===========================================================================
 * Flush the bit buffer and align the output on a byte boundary
 */
unsafe fn bi_windup(s: *mut deflate_state) {
    if (*s).bi_valid > 24 {
        put_uint32(s, (*s).bi_buf);
    } else {
        if (*s).bi_valid > 8 {
            put_short(s, (*s).bi_buf as u16);
            (*s).bi_buf >>= 16;
            (*s).bi_valid -= 16;
        }
        if (*s).bi_valid > 0 {
            put_byte!(s, (*s).bi_buf);
        }
    }
    (*s).bi_buf = 0;
    (*s).bi_valid = 0;
}
