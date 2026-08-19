/* deflate_medium.rs -- The deflate_medium deflate strategy
 * Copyright (C) Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::block_state::*;
use crate::deflate::*;
use crate::deflate_medium_tpl::*;
use crate::deflate_p::*;
use crate::functable::*;
use crate::insert_string_p::insert_knuth;
use crate::trees::*;
use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint};
use core::slice::from_raw_parts;

#[derive(Clone, Copy, Default)]
struct r#match {
    match_start: u16,
    match_length: u16,
    strstart: u16,
    orgstart: u16,
}

// deflate_medium without fizzle, for levels 3-4
deflate_medium_tpl!(deflate_medium, insert_match, find_best_match, false);

// deflate_medium with fizzle, for levels 5-6
deflate_medium_tpl!(deflate_medium_fizzle, insert_match_fizzle, find_best_match_fizzle, true);
