/* benchmark_insert_string.rs -- benchmark insert_string variants
 * Copyright (C) 2025 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::{Benchmark, Fixture, State};
use std::ffi::c_uint;
use std::hint::black_box;
use z::deflate::*;
use z::insert_string_p::*;
use z::zutil::{zng_alloc_aligned, zng_free_aligned};

const MAX_WSIZE: usize = 32768;
const TEST_WINDOW_SIZE: usize = MAX_WSIZE * 2;

type quick_insert_string_cb = unsafe fn(s: *mut deflate_state, window: *mut u8, str: u32) -> u32;

// Base with common setup/teardown for both insert_string benchmarks
struct insert_string_base {
    s: *mut deflate_state,
    window: *mut u8,
}

impl Fixture for insert_string_base {
    unsafe fn new(state: &State) -> Self {
        let s = zng_alloc_aligned(size_of::<deflate_state>() as c_uint, 64) as *mut deflate_state;
        s.write_bytes(0, 1);

        // Set up window parameters
        (*s).w_size = MAX_WSIZE as _;
        (*s).window_size = TEST_WINDOW_SIZE as _;

        // Allocate window
        (*s).window = zng_alloc_aligned(TEST_WINDOW_SIZE as c_uint, 64) as *mut u8;
        let window = (*s).window;

        // Allocate hash tables
        (*s).head = zng_alloc_aligned((HASH_SIZE as usize * size_of::<Pos>()) as c_uint, 64) as *mut Pos;
        (*s).prev = zng_alloc_aligned((MAX_WSIZE * size_of::<Pos>()) as c_uint, 64) as *mut Pos;

        // Initialize hash tables
        (*s).head.write_bytes(0, HASH_SIZE as usize);
        (*s).prev.write_bytes(0, MAX_WSIZE);

        // Initialize rolling hash state for rolling variant
        (*s).ins_h = 0;

        // Fill window with deterministic data patterns
        for i in 0..TEST_WINDOW_SIZE {
            // Create patterns that will exercise the hash function well
            *window.add(i) = ((i * 17 + (i >> 4) * 31 + (i >> 8) * 13) & 0xFF) as u8;
        }
        insert_string_base { s, window }
    }

    unsafe fn tear_down(&mut self, _: &State) {
        zng_free_aligned((*self.s).window as _);
        zng_free_aligned((*self.s).head as _);
        zng_free_aligned((*self.s).prev as _);
        zng_free_aligned(self.s as _);
    }
}

struct insert_string_bench(insert_string_base);

impl Fixture for insert_string_bench {
    unsafe fn new(state: &State) -> Self {
        insert_string_bench(insert_string_base::new(state))
    }

    unsafe fn tear_down(&mut self, state: &State) {
        self.0.tear_down(state);
    }
}

impl insert_string_bench {
    unsafe fn bench(&mut self, state: &mut State, insert_func: insert_string_cb) {
        let (s, window) = (self.0.s, self.0.window);
        let str_pos: u32 = state.arg(0) as u32; // Starting position
        let count: u32 = state.arg(1) as u32;   // Number of strings to insert

        // Ensure we don't go beyond window bounds
        if str_pos + count >= TEST_WINDOW_SIZE as u32 - 4 {
            state.skip_with_error("Parameters exceed window size");
            return;
        }

        state.iterate_with_setup(
            || {
                // Reset hash tables to ensure consistent starting state
                (*s).head.write_bytes(0, HASH_SIZE as usize);
                (*s).prev.write_bytes(0, MAX_WSIZE);
                (*s).ins_h = 0;
            },
            // Benchmark the insert_string function
            || insert_func(s, window, str_pos, count),
        );
    }
}

macro_rules! BENCHMARK_INSERT_STRING {
    ($list:expr, $name:ident, $fptr:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, insert_string_bench, $name, $fptr, $support_flag != 0, vec![
            vec![100, 3],   /* Most common case */
            vec![100, 4],
            vec![100, 5],
            vec![100, 7],
            vec![100, 14],  /* Mid-range cluster */
            vec![100, 32],  /* Transition point */
            vec![100, 127], /* Large cluster around powers of 2 */
            vec![100, 255], /* Near maximum observed values */
        ])
    };
}

// Additional benchmark fixture for quick_insert_string functions
struct quick_insert_string_bench(insert_string_base);

impl Fixture for quick_insert_string_bench {
    unsafe fn new(state: &State) -> Self {
        quick_insert_string_bench(insert_string_base::new(state))
    }

    unsafe fn tear_down(&mut self, state: &State) {
        self.0.tear_down(state);
    }
}

impl quick_insert_string_bench {
    unsafe fn bench(&mut self, state: &mut State, quick_insert_func: quick_insert_string_cb) {
        let (s, window) = (self.0.s, self.0.window);
        let start_pos: u32 = state.arg(0) as u32; // Starting position
        let count: u32 = state.arg(1) as u32;     // Number of insertions

        if start_pos + count >= TEST_WINDOW_SIZE as u32 - 4 {
            state.skip_with_error("Parameters exceed window size");
            return;
        }

        state.iterate_with_setup(
            || {
                // Reset hash tables
                (*s).head.write_bytes(0, HASH_SIZE as usize);
                (*s).prev.write_bytes(0, MAX_WSIZE);
                (*s).ins_h = 0;
            },
            || {
                // Benchmark quick_insert_string (single insertions)
                for i in 0..count {
                    let result: u32 = quick_insert_func(s, window, start_pos + i);
                    black_box(result);
                }
            },
        );
    }
}

macro_rules! BENCHMARK_QUICK_INSERT_STRING {
    ($list:expr, $name:ident, $fptr:expr, $support_flag:expr) => {
        BENCHMARK_F!($list, quick_insert_string_bench, $name, $fptr, $support_flag != 0, vec![
            vec![100, 1],     /* Single insertion (baseline) */
            vec![100, 100],   /* 100 insertions (measure amortized cost) */
            vec![16000, 100], /* 100 insertions at mid window (different hash distribution) */
        ])
    };
}

pub fn register(list: &mut Vec<Benchmark>) {
    // Benchmark the standard integer hash variant
    BENCHMARK_INSERT_STRING!(list, integer_hash, insert_string, 1);

    // Benchmark the rolling hash variant
    BENCHMARK_INSERT_STRING!(list, rolling_hash, insert_string_roll, 1);

    BENCHMARK_QUICK_INSERT_STRING!(list, quick_integer_hash, quick_insert_string, 1);
    BENCHMARK_QUICK_INSERT_STRING!(list, quick_rolling_hash, quick_insert_string_roll, 1);
}
