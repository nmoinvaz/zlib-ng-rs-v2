/* insert_string_p.rs -- insert_string function generator
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 */

pub use normal::*;
pub use roll::*;

// Normal insert_string, levels 1-8
mod normal {
    use crate::deflate::*;
    use crate::insert_string_tpl::{HASH_CALC_READ, insert_string_tpl};
    use crate::zutil::*;
    use core::ffi::{c_uchar, c_uint};

    const HASH_SLIDE: u32 = 16;

    macro_rules! HASH_CALC {
        ($h:expr, $val:expr) => {
            $h = $val.wrapping_mul(2654435761) >> HASH_SLIDE
        };
    }
    macro_rules! HASH_CALC_VAR {
        ($s:expr, $h:ident) => {
            $h
        };
    }
    macro_rules! HASH_CALC_VAR_INIT {
        ($h:ident) => {
            let mut $h: u32;
        };
    }

    const HASH_CALC_MASK: u32 = HASH_MASK;
    const HASH_CALC_OFFSET: usize = 0;

    insert_string_tpl!(update_hash, insert_string_static, quick_insert_string, quick_insert_value);
}

// Rolling insert_string, level 9
mod roll {
    use crate::deflate::*;
    use crate::insert_string_tpl::insert_string_tpl;
    use crate::zutil::*;
    use core::ffi::{c_uchar, c_uint};

    const HASH_SLIDE: u32 = 5;

    macro_rules! HASH_CALC {
        ($h:expr, $val:expr) => {
            $h = ($h << HASH_SLIDE) ^ $val as u8 as u32
        };
    }
    macro_rules! HASH_CALC_VAR {
        ($s:expr, $h:ident) => {
            (*$s).ins_h
        };
    }
    macro_rules! HASH_CALC_VAR_INIT {
        ($h:ident) => {};
    }
    macro_rules! HASH_CALC_READ {
        ($val:ident, $strstart:expr) => {
            $val = *$strstart as u32
        };
    }
    const HASH_CALC_MASK: u32 = 32768 - 1;
    const HASH_CALC_OFFSET: usize = STD_MIN_MATCH as usize - 1;

    insert_string_tpl!(update_hash_roll, insert_string_roll_static, quick_insert_string_roll, quick_insert_value_roll);
}
