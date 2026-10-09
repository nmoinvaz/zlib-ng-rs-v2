/* benchmark_data_types.rs -- runtime registration of data-type benchmark variants
 * Copyright (C) 2026 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * Hooks are invoked from main() with a bitmask of the data types selected
 * by --benchmark_data_types.
 */

use crate::test_data_p::*;
use crate::{Benchmark, benchmark_deflate, benchmark_inflate, benchmark_longest_match};
use std::ffi::c_int;

static hooks: [fn(list: &mut Vec<Benchmark>, mask: u32); 3] = [
    benchmark_deflate::deflate_register_data_types,
    benchmark_inflate::inflate_register_data_types,
    benchmark_longest_match::longest_match_register_data_types,
];

/* Parse a comma-separated list of data type names, or "all".
   None or empty selects the default (text). Returns 0 on unknown name. */
pub fn benchmark_data_types_parse(list: Option<&str>) -> u32 {
    let mut p: &str = list.unwrap_or("");
    if p.is_empty() {
        return 1 << TEST_DATA_TEXT as u32;
    }
    if p == "all" {
        return (1 << TEST_DATA_COUNT as u32) - 1;
    }

    let mut mask: u32 = 0;
    while !p.is_empty() {
        let end = p.find(',');
        let name = &p[..end.unwrap_or(p.len())];
        let Some(found) = (0..TEST_DATA_COUNT as c_int).find(|&t| test_data_type_name(t) == Some(name)) else {
            eprint!("unknown data type '{}', available:", name);
            for t in 0..TEST_DATA_COUNT as c_int {
                eprint!(" {}", test_data_type_name(t).unwrap());
            }
            eprintln!(", all");
            return 0;
        };
        mask |= 1 << found;
        p = match end {
            Some(end) => &p[end + 1..],
            None => "",
        };
    }
    mask
}

/* Invoke all registered hooks with the given data type mask */
pub fn benchmark_data_types_register(list: &mut Vec<Benchmark>, mask: u32) {
    for hook in hooks {
        hook(list, mask);
    }
}
