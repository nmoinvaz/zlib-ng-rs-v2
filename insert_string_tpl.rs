/* insert_string.rs -- Private insert_string functions shared with more than
 *                    one insert string implementation
 *
 * Copyright (C) 1995-2013 Jean-loup Gailly and Mark Adler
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

/* The file that calls this macro defines UPDATE_HASH before the call. */
macro_rules! insert_string_tpl {
    ($(#[$attr:meta])* $INSERT_STRING:ident, $QUICK_INSERT_STRING:ident) => {
        /* ===========================================================================
         * Quick insert string str in the dictionary and set match_head to the previous head
         * of the hash chain (the most recent string with same hash key). Return
         * the previous length of the hash chain.
         */

        $(#[$attr])*
        pub unsafe fn $QUICK_INSERT_STRING(s: *mut deflate_state, str: Pos) -> Pos {
            let head: Pos;
            let mut val: u32;
            let hm: u32;
            let mut h: u32 = 0;

            #[cfg(feature = "unaligned_ok")]
            {
                val = ((*s).window.add(str as usize) as *const u32).read_unaligned();
            }
            #[cfg(not(feature = "unaligned_ok"))]
            {
                val = *(*s).window.add(str as usize) as u32;
                val |= (*(*s).window.add(str as usize + 1) as u32) << 8;
                val |= (*(*s).window.add(str as usize + 2) as u32) << 16;
                val |= (*(*s).window.add(str as usize + 3) as u32) << 24;
            }

            if (*s).level >= TRIGGER_LEVEL {
                val &= 0xFFFFFF;
            }

            UPDATE_HASH!(s, h, val);
            hm = h & (*s).hash_mask;

            head = *(*s).head.add(hm as usize);
            if head != str {
                *(*s).prev.add((str as c_uint & (*s).w_mask) as usize) = head;
                *(*s).head.add(hm as usize) = str;
            }
            head
        }

        /* ===========================================================================
         * Insert string str in the dictionary and set match_head to the previous head
         * of the hash chain (the most recent string with same hash key). Return
         * the previous length of the hash chain.
         * IN  assertion: all calls to to INSERT_STRING are made with consecutive
         *    input characters and the first MIN_MATCH bytes of str are valid
         *    (except for the last MIN_MATCH-1 bytes of the input file).
         */

        $(#[$attr])*
        pub unsafe fn $INSERT_STRING(s: *mut deflate_state, str: Pos, count: c_uint) -> Pos {
            let mut idx: Pos;
            let mut ret: Pos;
            let mut strstart: *mut u8;
            let strend: *mut u8;

            if UNLIKELY(count == 0) {
                return *(*s).prev.add((str as c_uint & (*s).w_mask) as usize);
            }

            strstart = (*s).window.add(str as usize);
            strend = strstart.add(count as usize - 1); /* last position */

            ret = 0;
            idx = str;
            while strstart <= strend {
                let mut val: u32;
                let hm: u32;
                let mut h: u32 = 0;

                #[cfg(feature = "unaligned_ok")]
                {
                    val = (strstart as *const u32).read_unaligned();
                }
                #[cfg(not(feature = "unaligned_ok"))]
                {
                    val = *strstart as u32;
                    val |= (*strstart.add(1) as u32) << 8;
                    val |= (*strstart.add(2) as u32) << 16;
                    val |= (*strstart.add(3) as u32) << 24;
                }

                if (*s).level >= TRIGGER_LEVEL {
                    val &= 0xFFFFFF;
                }

                UPDATE_HASH!(s, h, val);
                hm = h & (*s).hash_mask;

                let head: Pos = *(*s).head.add(hm as usize);
                if head != idx {
                    *(*s).prev.add((idx as c_uint & (*s).w_mask) as usize) = head;
                    *(*s).head.add(hm as usize) = idx;
                    if strstart == strend {
                        ret = head;
                    }
                } else if strstart == strend {
                    ret = idx;
                }
                idx += 1;
                strstart = strstart.add(1);
            }
            ret
        }
    };
}
pub(crate) use insert_string_tpl;
