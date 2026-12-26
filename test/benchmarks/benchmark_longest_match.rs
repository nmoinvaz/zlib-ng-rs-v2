/* benchmark_longest_match.rs -- microbenchmark for longest_match variants
 * Copyright (C) 2026
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * Isolates the hash-chain match search from the rest of deflate:
 * the window is filled with test data, every position is inserted into the
 * hash table (recording the chain head each position would have seen), and
 * the timed phase replays longest_match() over that recorded history.
 *
 * Every compiled-in implementation of the match search is benchmarked in its
 * own family (gated at runtime on CPU support) so that any variant can be
 * exercised on any CPU, not just the fastest one - e.g. SSE2 code on AVX-512
 * hardware:
 *
 *   longest_match_<impl>/<data>/2|4|6        non-SLOW search
 *   longest_match_slow_knuth_<impl>/<data>/8 SLOW Knuth variant
 *   longest_match_slow_roll_<impl>/<data>/9  SLOW rolling-hash variant
 *
 * The parameter sets mirror entries of configuration_table in deflate.rs
 * instead of reading the live level: levels 2, 4 and 6 drive the non-SLOW
 * search, level 8 drives the SLOW Knuth variant and level 9 the SLOW
 * rolling-hash variant (MIN_ROLL_LEVEL). The mimicked level is stored in the
 * deflate state so that level-dependent template behavior matches the real
 * strategy of that level.
 *
 * Note: inserting every position yields longer chains than the sparse
 * insertion policy of the real strategies, so absolute times overstate real
 * cost; the harness is consistent across code variants, which is what matters
 * for A/B testing.
 */

#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use crate::test_data_p::*;
use crate::{Benchmark, Fixture, State};
use std::ffi::{c_int, c_void};
use std::hint::black_box;
use std::ptr::{copy_nonoverlapping, null_mut, write_bytes};
use z::arch_functions::*;
use z::deflate::*;
use z::insert_string_p::*;
use z::zutil::STD_MAX_MATCH;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

const LM_WSIZE: u32 = 32768;
const LM_WINDOW_SIZE: u32 = LM_WSIZE * 2;
/* Positions must leave STD_MAX_MATCH+ bytes of valid lookahead. */
const LM_FILL: u32 = LM_WINDOW_SIZE - MIN_LOOKAHEAD;
/* Start the timed sweep with a full window of history behind it. */
const LM_SWEEP_START: u32 = LM_WSIZE;

/* Match search parameter sets mirroring configuration_table in deflate.rs:
 * {level, good_match, nice_match, max_chain_length}. */
struct lm_params {
    level: c_int,
    good_match: u32,
    nice_match: u32,
    max_chain_length: u32,
}

static LM_PARAMS_LEVEL_2: lm_params = lm_params { level: 2, good_match: 4, nice_match: 8, max_chain_length: 4 };        /* deflate_fast */
static LM_PARAMS_LEVEL_4: lm_params = lm_params { level: 4, good_match: 4, nice_match: 32, max_chain_length: 24 };      /* deflate_medium */
static LM_PARAMS_LEVEL_6: lm_params = lm_params { level: 6, good_match: 8, nice_match: 128, max_chain_length: 128 };    /* deflate_medium_fizzle */
static LM_PARAMS_LEVEL_8: lm_params = lm_params { level: 8, good_match: 32, nice_match: 258, max_chain_length: 1024 };  /* deflate_slow, Knuth hash */
static LM_PARAMS_LEVEL_9: lm_params = lm_params { level: 9, good_match: 32, nice_match: 258, max_chain_length: 4096 };  /* deflate_slow, rolling hash */

/* Which match search function to replay. */
#[derive(Clone, Copy, PartialEq)]
enum lm_variant {
    LM_NON_SLOW,   /* levels 2, 4 and 6 */
    LM_SLOW_KNUTH, /* level 8 */
    LM_SLOW_ROLL,  /* level 9 */
}
use lm_variant::*;

fn lm_params_for_level(level: c_int) -> Option<&'static lm_params> {
    match level {
        2 => Some(&LM_PARAMS_LEVEL_2),
        4 => Some(&LM_PARAMS_LEVEL_4),
        6 => Some(&LM_PARAMS_LEVEL_6),
        8 => Some(&LM_PARAMS_LEVEL_8),
        9 => Some(&LM_PARAMS_LEVEL_9),
        _ => None,
    }
}

struct longest_match_bench {
    s: *mut deflate_state,
    heads: *mut Pos, /* chain head visible at each position during setup */
    data: *mut u8,
}

impl Fixture for longest_match_bench {
    unsafe fn new(_: &State) -> Self {
        longest_match_bench { s: null_mut(), heads: null_mut(), data: null_mut() }
    }

    unsafe fn tear_down(&mut self, _: &State) {
        if !self.s.is_null() {
            free((*self.s).window as *mut c_void);
            free((*self.s).head as *mut c_void);
            free((*self.s).prev as *mut c_void);
            free(self.s as *mut c_void);
        }
        free(self.heads as *mut c_void);
        free(self.data as *mut c_void);
        self.s = null_mut();
        self.heads = null_mut();
        self.data = null_mut();
    }
}

impl longest_match_bench {
    /* Allocate the deflate state and window, fill the window with generated
     * data, and record the chain head each position sees during insertion. */
    unsafe fn do_set_up(&mut self, state: &State, data_type: test_data_type, variant: lm_variant) {
        self.s = malloc(size_of::<deflate_state>()) as *mut deflate_state;
        self.heads = malloc(LM_FILL as usize * size_of::<Pos>()) as *mut Pos;
        if self.s.is_null() || self.heads.is_null() {
            state.skip_with_error("malloc failed");
            return;
        }
        let s: *mut deflate_state = self.s;
        write_bytes(s, 0, 1);
        (*s).w_size = LM_WSIZE;
        (*s).window_size = LM_WINDOW_SIZE;
        (*s).window = malloc(LM_WINDOW_SIZE as usize) as *mut u8;
        (*s).head = malloc(HASH_SIZE as usize * size_of::<Pos>()) as *mut Pos;
        (*s).prev = malloc(LM_WSIZE as usize * size_of::<Pos>()) as *mut Pos;
        if (*s).window.is_null() || (*s).head.is_null() || (*s).prev.is_null() {
            state.skip_with_error("malloc failed");
            return;
        }
        write_bytes((*s).head, 0, HASH_SIZE as usize);

        self.data = gen_test_data(data_type, (LM_FILL + STD_MAX_MATCH) as usize);
        if self.data.is_null() {
            state.skip_with_error("gen_test_data failed");
            return;
        }
        /* Copy the generated lookahead tail as well so that hash insertion
         * and match comparisons near LM_FILL never read uninitialized bytes. */
        copy_nonoverlapping(self.data, (*s).window, (LM_FILL + STD_MAX_MATCH) as usize);
        write_bytes((*s).window.add((LM_FILL + STD_MAX_MATCH) as usize), 0,
                    (LM_WINDOW_SIZE - (LM_FILL + STD_MAX_MATCH)) as usize);

        /* Prime the rolling hash from the first two bytes, as deflate_slow
         * does when it first sees input. */
        if variant == LM_SLOW_ROLL {
            (*s).ins_h = update_hash_roll(*(*s).window as u32, *(*s).window.add(1) as u32);
        }

        /* Fill the hash table with the batch inserters, which perform the
         * same per-position updates as a sequential pass. After the full
         * insertion, prev[p & W_MASK] still holds the chain head that
         * position p saw when it was inserted: a slot is only clobbered by
         * position p + WSIZE, and every sweep position has
         * p + WSIZE > LM_FILL. */
        if variant == LM_SLOW_ROLL {
            insert_roll_batch_static(s, (*s).window, 0, LM_FILL);
        } else {
            insert_knuth_batch_static(s, (*s).window, 0, LM_FILL);
        }

        for p in LM_SWEEP_START..LM_FILL {
            *self.heads.add(p as usize) = *(*s).prev.add((p & ((*s).w_size - 1)) as usize);
        }
    }

    /* Replay longest_match over the recorded chain heads and report the
     * average match length per position. */
    unsafe fn bench(&mut self, state: &mut State, data_type: test_data_type, variant: lm_variant, longest_match: longest_match_func) {
        let level: c_int = state.range() as c_int;
        let Some(params) = lm_params_for_level(level) else {
            state.skip_with_error("unknown benchmark level");
            return;
        };

        self.do_set_up(state, data_type, variant);
        if state.skipped() {
            return;
        }

        let (s, heads): (*mut deflate_state, *mut Pos) = (self.s, self.heads);
        (*s).level = params.level;
        (*s).good_match = params.good_match;
        (*s).nice_match = params.nice_match as _;
        (*s).max_chain_length = params.max_chain_length;
        (*s).prev_length = 0; /* no pending match from a previous position */

        let sweep_end: u32 = LM_FILL;
        let positions: u32 = sweep_end - LM_SWEEP_START;
        let mut total_len: u64 = 0;

        state.iterate(|| {
            total_len = 0;
            for p in LM_SWEEP_START..sweep_end {
                (*s).strstart = p;
                (*s).lookahead = sweep_end - p;
                total_len += longest_match(s, *heads.add(p as usize) as u32) as u64;
            }
            black_box(total_len);
        });

        /* Match-search throughput. */
        state.counters.insert("Items/sec", positions as f64 * state.iterations as f64 / state.elapsed.as_secs_f64());

        state.counters.insert("avg_len", total_len as f64 / positions as f64);
    }
}

/* One benchmark per (search variant, implementation, data type). The
 * support flag gates the benchmark at runtime on CPU features. The
 * benchmark name prefix differs per search variant (the non-SLOW family is
 * plain "longest_match_<impl>"). */
macro_rules! LM_REGISTER_BENCH {
    ($list:expr, $mask:expr, $name_prefix:expr, $impl:ident, $data:ident, $dt:expr, $variant:expr, $func:expr, $support:expr, $args:expr) => {
        if $mask & (1 << $dt as u32) != 0 {
            $list.push(Benchmark {
                name: concat!($name_prefix, stringify!($impl), "/", stringify!($data)).to_string(),
                args: $args.into(),
                func: Box::new(|state| unsafe {
                    if $support == 0 {
                        state.skip_with_error(concat!("CPU does not support ", stringify!($impl)));
                        return;
                    }
                    let mut fixture = longest_match_bench::new(state);
                    fixture.bench(state, $dt, $variant, $func);
                    fixture.tear_down(state);
                }),
            });
        }
    };
}

macro_rules! LM_REGISTER_DATA {
    ($list:expr, $mask:expr, $name_prefix:expr, $impl:ident, $variant:expr, $func:expr, $support:expr, $args:expr) => {
        LM_REGISTER_BENCH!($list, $mask, $name_prefix, $impl, text, TEST_DATA_TEXT, $variant, $func, $support, $args);
        LM_REGISTER_BENCH!($list, $mask, $name_prefix, $impl, short_match, TEST_DATA_SHORT_MATCH, $variant, $func, $support, $args);
        LM_REGISTER_BENCH!($list, $mask, $name_prefix, $impl, dna, TEST_DATA_DNA, $variant, $func, $support, $args);
        LM_REGISTER_BENCH!($list, $mask, $name_prefix, $impl, random, TEST_DATA_RANDOM, $variant, $func, $support, $args);
        LM_REGISTER_BENCH!($list, $mask, $name_prefix, $impl, literals, TEST_DATA_LITERALS, $variant, $func, $support, $args);
        LM_REGISTER_BENCH!($list, $mask, $name_prefix, $impl, mixed, TEST_DATA_MIXED, $variant, $func, $support, $args);
        LM_REGISTER_BENCH!($list, $mask, $name_prefix, $impl, realistic_rgb, TEST_DATA_REALISTIC_RGB, $variant, $func, $support, $args);
        LM_REGISTER_BENCH!($list, $mask, $name_prefix, $impl, striped_rgb, TEST_DATA_STRIPED_RGB, $variant, $func, $support, $args);
        LM_REGISTER_BENCH!($list, $mask, $name_prefix, $impl, logfile, TEST_DATA_LOGFILE, $variant, $func, $support, $args);
    };
}

/* Register all three search-variant families for one implementation. */
macro_rules! LM_REGISTER_ALL {
    ($list:expr, $mask:expr, $impl:ident, $func_non_slow:expr, $func_knuth:expr, $func_roll:expr, $support:expr) => {
        LM_REGISTER_DATA!($list, $mask, "longest_match_", $impl, LM_NON_SLOW, $func_non_slow, $support, vec![2, 4, 6]);
        LM_REGISTER_DATA!($list, $mask, "longest_match_slow_knuth_", $impl, LM_SLOW_KNUTH, $func_knuth, $support, vec![8]);
        LM_REGISTER_DATA!($list, $mask, "longest_match_slow_roll_", $impl, LM_SLOW_ROLL, $func_roll, $support, vec![9]);
    };
}

pub fn longest_match_register_data_types(list: &mut Vec<Benchmark>, mask: u32) {
    if COMPARE256_FALLBACK {
        LM_REGISTER_ALL!(list, mask, c, longest_match_c, longest_match_slow_knuth_c, longest_match_slow_roll_c, 1);
    }

    /* Native build: one family for the compile-time selected implementation. */
    #[cfg(feature = "disable_runtime_cpu_detection")]
    {
        use z::arch_functions::native;
        LM_REGISTER_ALL!(list, mask, native, native.longest_match, native.longest_match_slow_knuth, native.longest_match_slow_roll, 1);
    }

    #[cfg(not(feature = "disable_runtime_cpu_detection"))]
    {
        #[cfg(feature = "arm_neon")]
        LM_REGISTER_ALL!(list, mask, neon, longest_match_neon, longest_match_slow_knuth_neon, longest_match_slow_roll_neon, test_cpu_features.arm.has_neon);

        #[cfg(feature = "loongarch_lsx")]
        LM_REGISTER_ALL!(list, mask, lsx, longest_match_lsx, longest_match_slow_knuth_lsx, longest_match_slow_roll_lsx, test_cpu_features.loongarch.has_lsx);
        #[cfg(feature = "loongarch_lasx")]
        LM_REGISTER_ALL!(list, mask, lasx, longest_match_lasx, longest_match_slow_knuth_lasx, longest_match_slow_roll_lasx, test_cpu_features.loongarch.has_lasx);

        #[cfg(feature = "x86_sse2")]
        LM_REGISTER_ALL!(list, mask, sse2, longest_match_sse2, longest_match_slow_knuth_sse2, longest_match_slow_roll_sse2, test_cpu_features.x86.has_sse2);
        #[cfg(feature = "x86_avx2")]
        LM_REGISTER_ALL!(list, mask, avx2, longest_match_avx2, longest_match_slow_knuth_avx2, longest_match_slow_roll_avx2, test_cpu_features.x86.has_avx2);
        #[cfg(feature = "x86_avx512")]
        LM_REGISTER_ALL!(list, mask, avx512, longest_match_avx512, longest_match_slow_knuth_avx512, longest_match_slow_roll_avx512, test_cpu_features.x86.has_avx512_common);

        #[cfg(feature = "power9")]
        LM_REGISTER_ALL!(list, mask, power9, longest_match_power9, longest_match_slow_knuth_power9, longest_match_slow_roll_power9, test_cpu_features.power.has_arch_3_00);

        #[cfg(feature = "riscv_rvv")]
        LM_REGISTER_ALL!(list, mask, rvv, longest_match_rvv, longest_match_slow_knuth_rvv, longest_match_slow_roll_rvv, test_cpu_features.riscv.has_rvv);
    }
}
