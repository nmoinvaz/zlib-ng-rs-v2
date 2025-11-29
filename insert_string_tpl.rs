/* insert_string_tpl.rs -- Private insert_string functions shared with more than
 *                        one insert string implementation
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 *
 * Copyright (C) 2013 Intel Corporation. All rights reserved.
 * Authors:
 *  Wajdi Feghali   <wajdi.k.feghali@intel.com>
 *  Jim Guilford    <james.guilford@intel.com>
 *  Vinodh Gopal    <vinodh.gopal@intel.com>
 *  Erdinc Ozturk   <erdinc.ozturk@intel.com>
 *  Jim Kukunas     <james.t.kukunas@linux.intel.com>
 *
 * Portions are Copyright (C) 2016 12Sided Technology, LLC.
 * Author:
 *  Phil Vachon     <pvachon@12sidedtech.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

use crate::deflate::HASH_MASK;

pub const HASH_CALC_OFFSET: usize = 0;
pub const HASH_CALC_MASK: u32 = HASH_MASK;
macro_rules! HASH_CALC_READ {
    ($val:ident, $strstart:expr) => {
        $val = $crate::zmemory::zng_memread_4($strstart);
        if cfg!(not(target_endian = "little")) {
            $val = ZSWAP32!($val);
        }
    };
}
pub(crate) use HASH_CALC_READ;

/* The file that calls this macro defines HASH_CALC, HASH_CALC_VAR and HASH_CALC_VAR_INIT before the call.
 * It takes the other HASH_CALC names from this file or defines them, too.
 */
macro_rules! insert_string_tpl {
    ($(#[$attr:meta])* $UPDATE_HASH:ident, $INSERT_STRING:ident, $QUICK_INSERT_STRING:ident, $QUICK_INSERT_VALUE:ident) => {
        /* ===========================================================================
         * Update a hash value with the given input byte
         * IN  assertion: all calls to UPDATE_HASH are made with consecutive
         *    input characters, so that a running hash key can be computed from the
         *    previous key instead of complete recalculation each time.
         */
        $(#[$attr])*
        pub unsafe fn $UPDATE_HASH(mut h: u32, val: u32) -> u32 {
            HASH_CALC!(h, val);
            h & HASH_CALC_MASK
        }

        /* ===========================================================================
         * Quick insert string str in the dictionary using a pre-read value and set match_head
         * to the previous head of the hash chain (the most recent string with same hash key).
         * Return the previous length of the hash chain.
         */
        $(#[$attr])*
        pub unsafe fn $QUICK_INSERT_VALUE(s: *mut deflate_state, str: u32, val: u32) -> Pos {
            let hm: u32;
            let head: Pos;

            HASH_CALC_VAR_INIT!(h);
            HASH_CALC!(HASH_CALC_VAR!(s, h), val);
            HASH_CALC_VAR!(s, h) &= HASH_CALC_MASK;
            hm = HASH_CALC_VAR!(s, h);

            head = *(*s).head.add(hm as usize);
            if LIKELY(head as u32 != str) {
                *(*s).prev.add((str & (*s).w_mask) as usize) = head;
                *(*s).head.add(hm as usize) = str as Pos;
            }
            head
        }

        /* ===========================================================================
         * Quick insert string str in the dictionary and set match_head to the previous head
         * of the hash chain (the most recent string with same hash key). Return
         * the previous length of the hash chain.
         */
        $(#[$attr])*
        pub unsafe fn $QUICK_INSERT_STRING(s: *mut deflate_state, str: u32) -> Pos {
            let strstart: *mut u8 = (*s).window.add(str as usize + HASH_CALC_OFFSET);
            let mut val: u32 = 0;
            let hm: u32;
            let head: Pos;

            HASH_CALC_VAR_INIT!(h);
            HASH_CALC_READ!(val, strstart);
            HASH_CALC!(HASH_CALC_VAR!(s, h), val);
            HASH_CALC_VAR!(s, h) &= HASH_CALC_MASK;
            hm = HASH_CALC_VAR!(s, h);

            head = *(*s).head.add(hm as usize);
            if LIKELY(head as u32 != str) {
                *(*s).prev.add((str & (*s).w_mask) as usize) = head;
                *(*s).head.add(hm as usize) = str as Pos;
            }
            head
        }

        /* ===========================================================================
         * Insert string str in the dictionary and set match_head to the previous head
         * of the hash chain (the most recent string with same hash key). Return
         * the previous length of the hash chain.
         * IN  assertion: all calls to INSERT_STRING are made with consecutive
         *    input characters and the first STD_MIN_MATCH bytes of str are valid
         *    (except for the last STD_MIN_MATCH-1 bytes of the input file).
         */
        $(#[$attr])*
        pub unsafe fn $INSERT_STRING(s: *mut deflate_state, str: u32, count: u32) {
            let mut strstart: *mut u8 = (*s).window.add(str as usize + HASH_CALC_OFFSET);
            let strend: *mut u8 = strstart.add(count as usize);

            /* Local pointers to avoid indirection */
            let headp: *mut Pos = (*s).head;
            let prevp: *mut Pos = (*s).prev;
            let w_mask: c_uint = (*s).w_mask;

            let mut idx: Pos = str as Pos;
            while strstart < strend {
                let mut val: u32 = 0;
                let hm: u32;

                HASH_CALC_VAR_INIT!(h);
                HASH_CALC_READ!(val, strstart);
                HASH_CALC!(HASH_CALC_VAR!(s, h), val);
                HASH_CALC_VAR!(s, h) &= HASH_CALC_MASK;
                hm = HASH_CALC_VAR!(s, h);

                let head: Pos = *headp.add(hm as usize);
                if LIKELY(head != idx) {
                    *prevp.add((idx as c_uint & w_mask) as usize) = head;
                    *headp.add(hm as usize) = idx;
                }
                idx += 1;
                strstart = strstart.add(1);
            }
        }
    };
}
pub(crate) use insert_string_tpl;
