/* enough.rs -- determine the maximum size of inflate's Huffman code tables over
 * all possible valid and complete Huffman codes, subject to a length limit.
 * Copyright (C) 2007, 2008, 2012 Mark Adler
 * Version 1.4  18 August 2012  Mark Adler
 */

/* Version history:
   1.0   3 Jan 2007  First version (derived from codecount.rs version 1.4)
   1.1   4 Jan 2007  Use faster incremental table usage computation
                     Prune examine() search on previously visited states
   1.2   5 Jan 2007  Comments clean up
                     As inflate does, decrease root for short codes
                     Refuse cases where inflate would increase root
   1.3  17 Feb 2008  Add argument for initial root table size
                     Fix bug for initial root table size == max - 1
                     Use a macro to compute the history index
   1.4  18 Aug 2012  Avoid shifts more than bits in type (caused endless loop!)
                     Clean up comparisons of different types
                     Clean up code indentation
 */

/*
   Examine all possible Huffman codes for a given number of symbols and a
   maximum code length in bits to determine the maximum table size for zilb's
   inflate.  Only complete Huffman codes are counted.

   Two codes are considered distinct if the vectors of the number of codes per
   length are not identical.  So permutations of the symbol assignments result
   in the same code for the counting, as do permutations of the assignments of
   the bit values to the codes (i.e. only canonical codes are counted).

   We build a code from shorter to longer lengths, determining how many symbols
   are coded at each length.  At each step, we have how many symbols remain to
   be coded, what the last code length used was, and how many bit patterns of
   that length remain unused. Then we add one to the code length and double the
   number of unused patterns to graduate to the next code length.  We then
   assign all portions of the remaining symbols to that code length that
   preserve the properties of a correct and eventually complete code.  Those
   properties are: we cannot use more bit patterns than are available; and when
   all the symbols are used, there are exactly zero possible bit patterns
   remaining.

   The inflate Huffman decoding algorithm uses two-level lookup tables for
   speed.  There is a single first-level table to decode codes up to root bits
   in length (root == 9 in the current inflate implementation).  The table
   has 1 << root entries and is indexed by the next root bits of input.  Codes
   shorter than root bits have replicated table entries, so that the correct
   entry is pointed to regardless of the bits that follow the short code.  If
   the code is longer than root bits, then the table entry points to a second-
   level table.  The size of that table is determined by the longest code with
   that root-bit prefix.  If that longest code has length len, then the table
   has size 1 << (len - root), to index the remaining bits in that set of
   codes.  Each subsequent root-bit prefix then has its own sub-table.  The
   total number of table entries required by the code is calculated
   incrementally as the number of codes at each bit length is populated.  When
   all of the codes are shorter than root bits, then root is reduced to the
   longest code length, resulting in a single, smaller, one-level table.

   The inflate algorithm also provides for small values of root (relative to
   the log2 of the number of symbols), where the shortest code has more bits
   than root.  In that case, root is increased to the length of the shortest
   code.  This program, by design, does not handle that case, so it is verified
   that the number of symbols is less than 2^(root + 1).

   In order to speed up the examination (by about ten orders of magnitude for
   the default arguments), the intermediate states in the build-up of a code
   are remembered and previously visited branches are pruned.  The memory
   required for this will increase rapidly with the total number of symbols and
   the maximum code length in bits.  However this is a very small price to pay
   for the vast speedup.

   First, all of the possible Huffman codes are counted, and reachable
   intermediate states are noted by a non-zero count in a saved-results array.
   Second, the intermediate states that lead to (root + 1) bit or longer codes
   are used to look at all sub-codes from those junctures for their inflate
   memory usage.  (The amount of memory used is not affected by the number of
   codes of root bits or less in length.)  Third, the visited states in the
   construction of those sub-codes and the associated calculation of the table
   size is recalled in order to avoid recalculating from the same juncture.
   Beginning the code examination at (root + 1) bit codes, which is enabled by
   identifying the reachable nodes, accounts for about six of the orders of
   magnitude of improvement for the default arguments.  About another four
   orders of magnitude come from not revisiting previous states.  Out of
   approximately 2x10^16 possible Huffman codes, only about 2x10^6 sub-codes
   need to be examined to cover all of the possible table memory usage cases
   for the default arguments of 286 symbols limited to 15-bit codes.

   Note that an unsigned long long type is used for counting.  It is quite easy
   to exceed the capacity of an eight-byte integer with a large number of
   symbols and a large maximum code length, so multiple-precision arithmetic
   would need to replace the unsigned long long arithmetic in that case.  This
   program will abort if an overflow occurs.  The big_t type identifies where
   the counting takes place.

   An unsigned long long type is also used for calculating the number of
   possible codes remaining at the maximum length.  This limits the maximum
   code length to the number of bits in a long long minus the number of bits
   needed to represent the symbols in a flat code.  The code_t type identifies
   where the bit pattern counting takes place.
 */

use std::ffi::{c_int, c_void};
use std::io::{Write, stdout};
use std::process::exit;
use std::ptr::null_mut;

unsafe extern "C" {
    fn calloc(count: usize, size: usize) -> *mut c_void;
    fn realloc(ptr: *mut c_void, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

/* special data types */
type big_t = u64;  /* type for code counting */
type code_t = u64; /* type for bit pattern counting */
struct tab {       /* type for been here check */
    len: usize,    /* length of bit vector in bytes */
    vec: *mut u8,  /* allocated bit vector */
}

/* The array for saving results, num[], is indexed with this triplet:

      syms: number of symbols remaining to code
      left: number of available bit patterns at length len
      len: number of bits in the codes currently being assigned

   Those indices are constrained thusly when saving results:

      syms: 3..totsym (totsym == total symbols to code)
      left: 2..syms - 1, but only the evens (so syms == 8 -> 2, 4, 6)
      len: 1..max - 1 (max == maximum code length in bits)

   syms == 2 is not saved since that immediately leads to a single code.  left
   must be even, since it represents the number of available bit patterns at
   the current length, which is double the number at the previous length.
   left ends at syms-1 since left == syms immediately results in a single code.
   (left > sym is not allowed since that would result in an incomplete code.)
   len is less than max, since the code completes immediately when len == max.

   The offset into the array is calculated for the three indices with the
   first one (syms) being outermost, and the last one (len) being innermost.
   We build the array with length max-1 lists for the len index, with syms-3
   of those for each symbol.  There are totsym-2 of those, with each one
   varying in length as a function of sym.  See the calculation of index in
   count() for the index, and the calculation of size in main() for the size
   of the array.

   For the deflate example of 286 symbols limited to 15-bit codes, the array
   has 284,284 entries, taking up 2.17 MB for an 8-byte big_t.  More than
   half of the space allocated for saved results is actually used -- not all
   possible triplets are reached in the generation of valid Huffman codes.
 */

/* The array for tracking visited states, done[], is itself indexed identically
   to the num[] array as described above for the (syms, left, len) triplet.
   Each element in the array is further indexed by the (mem, rem) doublet,
   where mem is the amount of inflate table space used so far, and rem is the
   remaining unused entries in the current inflate sub-table.  Each indexed
   element is simply one bit indicating whether the state has been visited or
   not.  Since the ranges for mem and rem are not known a priori, each bit
   vector is of a variable size, and grows as needed to accommodate the visited
   states.  mem and rem are used to calculate a single index in a triangular
   array.  Since the range of mem is expected in the default case to be about
   ten times larger than the range of rem, the array is skewed to reduce the
   memory usage, with eight times the range for mem than for rem.  See the
   calculations for offset and bit in beenhere() for the details.

   For the deflate example of 286 symbols limited to 15-bit codes, the bit
   vectors grow to total approximately 21 MB, in addition to the 4.3 MB done[]
   array itself.
 */

/* Globals to avoid propagating constants or constant pointers recursively */
static mut max: c_int = 0;              /* maximum allowed bit length for the codes */
static mut root: c_int = 0;             /* size of base code table in bits */
static mut large: c_int = 0;            /* largest code table so far */
static mut size: usize = 0;             /* number of elements in num and done */
static mut code: *mut c_int = null_mut(); /* number of symbols assigned to each bit length */
static mut num: *mut big_t = null_mut(); /* saved results array for code counting */
static mut done: *mut tab = null_mut(); /* states already evaluated array */

/* Index function for num[] and done[] */
unsafe fn INDEX(i: c_int, j: c_int, k: c_int) -> usize {
    (((i - 1) >> 1) as usize * ((i - 2) >> 1) as usize + (j >> 1) as usize - 1) * (max - 1) as usize + k as usize - 1
}

/* Free allocated space.  Uses globals code, num, and done. */
unsafe fn cleanup() {
    if !done.is_null() {
        for n in 0..size {
            if (*done.add(n)).len != 0 {
                free((*done.add(n)).vec as *mut c_void);
            }
        }
        free(done as *mut c_void);
    }
    if !num.is_null() {
        free(num as *mut c_void);
    }
    if !code.is_null() {
        free(code as *mut c_void);
    }
}

/* Return the number of possible Huffman codes using bit patterns of lengths
   len through max inclusive, coding syms symbols, with left bit patterns of
   length len unused -- return -1 if there is an overflow in the counting.
   Keep a record of previous results in num to prevent repeating the same
   calculation.  Uses the globals max and num. */
unsafe fn count(syms: c_int, len: c_int, left: c_int) -> big_t {
    let mut sum: big_t;   /* number of possible codes from this juncture */
    let mut got: big_t;   /* value returned from count() */
    let mut least: c_int; /* least number of syms to use at this juncture */
    let most: c_int;      /* most number of syms to use at this juncture */
    let index: usize;     /* index of this case in *num */

    /* see if only one possible code */
    if syms == left {
        return 1;
    }

    /* note and verify the expected state */
    assert!(syms > left && left > 0 && len < max);

    /* see if we've done this one already */
    index = INDEX(syms, left, len);
    got = *num.add(index);
    if got != 0 {
        return got; /* we have -- return the saved result */
    }

    /* we need to use at least this many bit patterns so that the code won't be
           incomplete at the next length (more bit patterns than symbols) */
    least = (left << 1) - syms;
    if least < 0 {
        least = 0;
    }

    /* we can use at most this many bit patterns, lest there not be enough
           available for the remaining symbols at the maximum length (if there were
           no limit to the code length, this would become: most = left - 1) */
    most = ((((left as code_t) << (max - len)) - syms as code_t) /
            ((1 << (max - len)) - 1)) as c_int;

    /* count all possible codes from this juncture and add them up */
    sum = 0;
    for r#use in least..=most { /* number of bit patterns to use in next call */
        got = count(syms - r#use, len + 1, (left - r#use) << 1);
        sum = sum.wrapping_add(got);
        if got == big_t::MAX || sum < got { /* overflow */
            return big_t::MAX;
        }
    }

    /* verify that all recursive calls are productive */
    assert!(sum != 0);

    /* save the result and return it */
    *num.add(index) = sum;
    sum
}

/* Return true if we've been here before, set to true if not.  Set a bit in a
   bit vector to indicate visiting this state.  Each (syms,len,left) state
   has a variable size bit vector indexed by (mem,rem).  The bit vector is
   lengthened if needed to allow setting the (mem,rem) bit. */
unsafe fn beenhere(syms: c_int, len: c_int, left: c_int, mut mem: c_int, rem: c_int) -> bool {
    let index: usize;       /* index for this state's bit vector */
    let mut offset: usize;  /* offset in this state's bit vector */
    let bit: u8;            /* mask for this state's bit */
    let mut length: usize;  /* length of the bit vector in bytes */
    let vector: *mut u8;    /* new or enlarged bit vector */

    /* point to vector for (syms,left,len), bit in vector for (mem,rem) */
    index = INDEX(syms, left, len);
    mem -= 1 << root;
    offset = ((mem >> 3) + rem) as usize;
    offset = ((offset * (offset + 1)) >> 1) + rem as usize;
    bit = 1 << (mem & 7);

    /* see if we've been here */
    let done_ = done.add(index);
    length = (*done_).len;
    if offset < length && (*(*done_).vec.add(offset) & bit) != 0 {
        return true; /* done this! */
    }

    /* we haven't been here before -- set the bit to show we have now */

    /* see if we need to lengthen the vector in order to set the bit */
    if length <= offset {
        if length != 0 {
            /* if we have one already, enlarge it, zero out the appended space */
            loop {
                length <<= 1;
                if length > offset {
                    break;
                }
            }
            vector = realloc((*done_).vec as *mut c_void, length) as *mut u8;
            if !vector.is_null() {
                vector.add((*done_).len).write_bytes(0, length - (*done_).len);
            }
        } else {
            /* otherwise we need to make a new vector and zero it out */
            length = 1 << (len - root);
            while length <= offset {
                length <<= 1;
            }
            vector = calloc(length, 1) as *mut u8;
        }

        /* in either case, bail if we can't get the memory */
        if vector.is_null() {
            eprint!("abort: unable to allocate enough memory\n");
            cleanup();
            exit(1);
        }

        /* install the new vector */
        (*done_).len = length;
        (*done_).vec = vector;
    }

    /* set the bit */
    *(*done_).vec.add(offset) |= bit;
    false
}

/* Examine all possible codes from the given node (syms, len, left).  Compute
   the amount of memory required to build inflate's decoding tables, where the
   number of code structures used so far is mem, and the number remaining in
   the current sub-table is rem.  Uses the globals max, code, root, large, and
   done. */
unsafe fn examine(syms: c_int, len: c_int, mut left: c_int, mut mem: c_int, mut rem: c_int) {
    let mut least: c_int; /* least number of syms to use at this juncture */
    let most: c_int;      /* most number of syms to use at this juncture */
    let mut r#use: c_int; /* number of bit patterns to use in next call */

    /* see if we have a complete code */
    if syms == left {
        /* set the last code entry */
        *code.add(len as usize) = left;

        /* complete computation of memory used by this code */
        while rem < left {
            left -= rem;
            rem = 1 << (len - root);
            mem += rem;
        }
        assert!(rem == left);

        /* if this is a new maximum, show the entries used and the sub-code */
        if mem > large {
            large = mem;
            print!("max {mem}: ");
            for r#use in root + 1..=max {
                if *code.add(r#use as usize) != 0 {
                    print!("{}[{}] ", *code.add(r#use as usize), r#use);
                }
            }
            print!("\n");
            let _ = stdout().flush();
        }

        /* remove entries as we drop back down in the recursion */
        *code.add(len as usize) = 0;
        return;
    }

    /* prune the tree if we can */
    if beenhere(syms, len, left, mem, rem) {
        return;
    }

    /* we need to use at least this many bit patterns so that the code won't be
           incomplete at the next length (more bit patterns than symbols) */
    least = (left << 1) - syms;
    if least < 0 {
        least = 0;
    }

    /* we can use at most this many bit patterns, lest there not be enough
           available for the remaining symbols at the maximum length (if there were
           no limit to the code length, this would become: most = left - 1) */
    most = ((((left as code_t) << (max - len)) - syms as code_t) /
            ((1 << (max - len)) - 1)) as c_int;

    /* occupy least table spaces, creating new sub-tables as needed */
    r#use = least;
    while rem < r#use {
        r#use -= rem;
        rem = 1 << (len - root);
        mem += rem;
    }
    rem -= r#use;

    /* examine codes from here, updating table space as we go */
    for r#use in least..=most {
        *code.add(len as usize) = r#use;
        examine(syms - r#use, len + 1, (left - r#use) << 1,
                mem + (if rem != 0 { 1 << (len - root) } else { 0 }), rem << 1);
        if rem == 0 {
            rem = 1 << (len - root);
            mem += rem;
        }
        rem -= 1;
    }

    /* remove entries as we drop back down in the recursion */
    *code.add(len as usize) = 0;
}

/* Look at all sub-codes starting with root + 1 bits.  Look at only the valid
   intermediate code states (syms, left, len).  For each completed code,
   calculate the amount of memory required by inflate to build the decoding
   tables. Find the maximum amount of memory required and show the code that
   requires that maximum.  Uses the globals max, root, and num. */
unsafe fn enough(syms: c_int) {
    let mut index: usize; /* index of this case in *num */

    /* clear code */
    for n in 0..=max {
        *code.add(n as usize) = 0;
    }

    /* look at all (root + 1) bit and longer codes */
    large = 1 << root; /* base table */
    if root < max { /* otherwise, there's only a base table */
        for n in 3..=syms { /* number of remaining symbols for this node */
            for left in (2..n).step_by(2) { /* number of unused bit patterns at this length */
                /* look at all reachable (root + 1) bit nodes, and the
                   resulting codes (complete at root + 2 or more) */
                index = INDEX(n, left, root + 1);
                if root + 1 < max && *num.add(index) != 0 { /* reachable node */
                    examine(n, root + 1, left, 1 << root, 0);
                }

                /* also look at root bit codes with completions at root + 1
                   bits (not saved in num, since complete), just in case */
                if *num.add(index - 1) != 0 && n <= left << 1 {
                    examine((n - left) << 1, root + 1, (n - left) << 1,
                            1 << root, 0);
                }
            }
        }
    }

    /* done */
    println!("done: maximum of {} table entries", { large });
}

/* the number at the start of an argument, like atoi() */
fn atoi(arg: &str) -> c_int {
    let arg = arg.trim_ascii_start();
    let digits = arg.strip_prefix(['+', '-']).unwrap_or(arg);
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    let value = digits[..end].parse::<i64>().unwrap_or(0);
    (if arg.starts_with('-') { -value } else { value }) as c_int
}

/*
   Examine and show the total number of possible Huffman codes for a given
   maximum number of symbols, initial root table size, and maximum code length
   in bits -- those are the command arguments in that order.  The default
   values are 286, 9, and 15 respectively, for the deflate literal/length code.
   The possible codes are counted for each number of coded symbols from two to
   the maximum.  The counts for each of those and the total number of codes are
   shown.  The maximum number of inflate table entires is then calculated
   across all possible codes.  Each new maximum number of table entries and the
   associated sub-code (starting at root + 1 == 10 bits) is shown.

   To count and examine Huffman codes that are not length-limited, provide a
   maximum length equal to the number of symbols minus one.

   For the deflate literal/length code, use "enough".  For the deflate distance
   code, use "enough 30 6".

   This uses the %llu printf format to print big_t numbers, which assumes that
   big_t is an unsigned long long.  If the big_t type is changed (for example
   to a multiple precision type), the method of printing will also need to be
   updated.
 */
fn main() {
    unsafe {
        let mut syms: c_int;    /* total number of symbols to code */
        let mut n: c_int;       /* number of symbols to code for this run */
        let mut got: big_t;     /* return value of count() */
        let mut sum: big_t;     /* accumulated number of codes over n */
        let argv: Vec<String> = std::env::args().collect();

        /* get arguments -- default to the deflate literal/length code */
        syms = 286;
        root = 9;
        max = 15;
        if argv.len() > 1 {
            syms = atoi(&argv[1]);
            if argv.len() > 2 {
                root = atoi(&argv[2]);
                if argv.len() > 3 {
                    max = atoi(&argv[3]);
                }
            }
        }
        if argv.len() > 4 || syms < 2 || root < 1 || max < 1 {
            eprint!("invalid arguments, need: [sym >= 2 [root >= 1 [max >= 1]]]\n");
            exit(1);
        }

        /* if not restricting the code length, the longest is syms - 1 */
        if max > syms - 1 {
            max = syms - 1;
        }

        /* determine the number of bits in a code_t */
        n = code_t::BITS as c_int;

        /* make sure that the calculation of most will not overflow */
        if max > n || syms as code_t - 2 >= code_t::MAX >> (max - 1) {
            eprint!("abort: code length too long for internal types\n");
            exit(1);
        }

        /* reject impossible code requests */
        if syms as code_t - 1 > (1 << max) - 1 {
            eprint!("{syms} symbols cannot be coded in {} bits\n", { max });
            exit(1);
        }

        /* allocate code vector */
        code = calloc(max as usize + 1, size_of::<c_int>()) as *mut c_int;
        if code.is_null() {
            eprint!("abort: unable to allocate enough memory\n");
            exit(1);
        }

        /* determine size of saved results array, checking for overflows,
           allocate and clear the array (set all to zero with calloc()) */
        if syms == 2 { /* iff max == 1 */
            num = null_mut(); /* won't be saving any results */
        } else {
            let elements = (syms as usize >> 1).checked_mul((syms as usize - 1) >> 1)
                .and_then(|n| n.checked_mul(max as usize - 1))
                .filter(|n| *n <= usize::MAX / size_of::<big_t>());
            if let Some(n) = elements {
                size = n;
                num = calloc(size, size_of::<big_t>()) as *mut big_t;
            }
            if num.is_null() {
                eprint!("abort: unable to allocate enough memory\n");
                cleanup();
                exit(1);
            }
        }

        /* count possible codes for all numbers of symbols, add up counts */
        sum = 0;
        for n in 2..=syms {
            got = count(n, 1, 2);
            sum = sum.wrapping_add(got);
            if got == big_t::MAX || sum < got { /* overflow */
                eprint!("abort: can't count that high!\n");
                cleanup();
                exit(1);
            }
            println!("{got} {n}-codes");
        }
        print!("{sum} total codes for 2 to {syms} symbols");
        if max < syms - 1 {
            println!(" ({}-bit length limit)", { max });
        } else {
            println!(" (no length limit)");
        }

        /* allocate and clear done array for beenhere() */
        if syms == 2 {
            done = null_mut();
        } else {
            if size <= usize::MAX / size_of::<tab>() {
                done = calloc(size, size_of::<tab>()) as *mut tab;
            }
            if done.is_null() {
                eprint!("abort: unable to allocate enough memory\n");
                cleanup();
                exit(1);
            }
        }

        /* find and show maximum inflate table usage */
        if root > max { /* reduce root to max length */
            root = max;
        }
        if (syms as code_t) < 1 << (root + 1) {
            enough(syms);
        } else {
            println!("cannot handle minimum code lengths > root");
        }

        /* done */
        cleanup();
    }
}
