/* benchmark_main.rs -- benchmark suite main entry point
 * Copyright (C) 2026 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* Defines a benchmark that is skipped when the CPU does not support it. */
#[macro_export]
macro_rules! BENCHMARK_F {
    ($list:expr, $fixture:ident, $name:ident, $fptr:expr, $support_flag:expr, $range:expr) => {
        BENCHMARK_F!($list, $fixture, $name, "", ($fptr), $support_flag, $range)
    };
    ($list:expr, $fixture:ident, $name:ident, $suffix:literal, ($($arg:expr),*), $support_flag:expr, $range:expr) => {{
        unsafe fn $name(state: &mut $crate::State) {
            let mut fixture = <$fixture as $crate::Fixture>::new(state);
            #[allow(unused_unsafe)]
            if !unsafe { $support_flag } {
                state.skip_with_error(concat!("CPU does not support ", stringify!($name)));
                $crate::Fixture::tear_down(&mut fixture, state);
                return;
            }
            fixture.bench(state, $($arg),*);
            $crate::Fixture::tear_down(&mut fixture, state);
        }
        $list.push($crate::Benchmark {
            name: concat!(stringify!($fixture), "/", stringify!($name), $suffix).to_string(),
            args: $range.into(),
            func: Box::new(|state| unsafe { $name(state) }),
        });
    }};
}

mod benchmark_adler32;
mod benchmark_adler32_copy;
mod benchmark_chunkmemset;
mod benchmark_compare256;
mod benchmark_compare256_rle;
mod benchmark_compress;
mod benchmark_corpora;
mod benchmark_crc32;
mod benchmark_crc32_copy;
mod benchmark_deflate;
mod benchmark_inflate;
mod benchmark_inflate_chunked;
mod benchmark_insert_string;
#[cfg(feature = "with_benchmark_apps")]
mod benchmark_png_decode;
#[cfg(feature = "with_benchmark_apps")]
mod benchmark_png_decode_small;
#[cfg(feature = "with_benchmark_apps")]
mod benchmark_png_encode;
#[cfg(feature = "with_benchmark_apps")]
mod benchmark_png_shared;
mod benchmark_slidehash;
mod benchmark_uncompress;
#[path = "../compressible_data_p.rs"]
mod compressible_data_p;
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[path = "../test_cpu_features.rs"]
mod test_cpu_features;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::thread::sleep;
use std::time::{Duration, Instant};

/* --benchmark_min_time=<seconds> sets how long each benchmark runs */
static MIN_TIME: std::sync::LazyLock<Duration> = std::sync::LazyLock::new(|| {
    std::env::args()
        .find_map(|arg| arg.strip_prefix("--benchmark_min_time=")?.trim_end_matches('s').parse().ok())
        .and_then(|secs| Duration::try_from_secs_f64(secs).ok())
        .unwrap_or(Duration::from_millis(500))
});

/* One benchmark with its arguments, like the State of Google Benchmark. */
pub struct State {
    args: Vec<i64>,
    iterations: u64,
    elapsed: Duration,
    error: Cell<Option<&'static str>>,
    pub counters: BTreeMap<&'static str, f64>,
}

impl State {
    pub fn range(&self) -> i64 {
        self.args[0]
    }

    pub fn arg(&self, index: usize) -> i64 {
        self.args[index]
    }

    pub fn skip_with_error(&self, msg: &'static str) {
        self.error.set(Some(msg));
    }

    /* Runs the body until it took long enough to be timed. */
    pub fn iterate(&mut self, mut body: impl FnMut()) {
        let mut n: u64 = 1;
        while self.error.get().is_none() {
            let start = Instant::now();
            for _ in 0..n {
                body();
            }
            self.elapsed = start.elapsed();
            self.iterations = n;
            if self.elapsed >= *MIN_TIME || n >= 1000000000 {
                break;
            }
            n *= 10;
        }
    }

    /* Runs the setup before each run of the body and times only the body. */
    pub fn iterate_with_setup(&mut self, mut setup: impl FnMut(), mut body: impl FnMut()) {
        let begin = Instant::now();
        while self.error.get().is_none() {
            setup();
            let start = Instant::now();
            body();
            self.elapsed += start.elapsed();
            self.iterations += 1;
            if self.elapsed >= *MIN_TIME || begin.elapsed() >= 2 * *MIN_TIME {
                break;
            }
        }
    }
}

pub trait Fixture {
    unsafe fn new(state: &State) -> Self;
    unsafe fn tear_down(&mut self, state: &State);
}

/* The arguments of each run. A plain list has one argument for each run. */
pub struct Args(Vec<Vec<i64>>);

impl From<Vec<i64>> for Args {
    fn from(args: Vec<i64>) -> Self {
        Args(args.into_iter().map(|arg| vec![arg]).collect())
    }
}

impl FromIterator<i64> for Args {
    fn from_iter<T: IntoIterator<Item = i64>>(args: T) -> Self {
        Args(args.into_iter().map(|arg| vec![arg]).collect())
    }
}

impl From<Vec<Vec<i64>>> for Args {
    fn from(args: Vec<Vec<i64>>) -> Self {
        Args(args)
    }
}

pub struct Benchmark {
    pub name: String,
    pub args: Args,
    pub func: Box<dyn Fn(&mut State)>,
}

/* The arguments from lo to hi, with the powers of mult between them. */
pub fn range(mult: i64, lo: i64, hi: i64) -> Vec<i64> {
    let mut args = vec![lo];
    let mut i = 1;
    while i < hi {
        if i > lo {
            args.push(i);
        }
        i *= mult;
    }
    if hi != lo {
        args.push(hi);
    }
    args
}

/* Inserts a cooldown sleep between different benchmark families to mitigate
   thermal throttling, but not between repetitions of the same benchmark. */
struct CooldownReporter {
    cooldown_secs: u32,
    first_report: bool,
}

impl CooldownReporter {
    fn report_runs(&mut self, report: &[String]) {
        if !self.first_report {
            sleep(Duration::from_secs(self.cooldown_secs as u64));
        }
        self.first_report = false;
        for run in report {
            println!("{}", run);
        }
    }
}

fn main() {
    let mut cooldown_secs: u32 = 0;

    #[cfg(not(any(feature = "build_alt", feature = "disable_runtime_cpu_detection")))]
    std::sync::LazyLock::force(&test_cpu_features::test_cpu_features);

    /* --benchmark_filter=<text> runs only the benchmarks that have the text in their name,
     * --benchmark_repetitions=<n> runs each benchmark n times */
    let mut filter = String::new();
    let mut repetitions = 1;
    for arg in std::env::args() {
        if let Some(text) = arg.strip_prefix("--benchmark_filter=") {
            filter = text.trim_end_matches('*').to_string();
        } else if let Some(n) = arg.strip_prefix("--benchmark_repetitions=") {
            repetitions = n.parse().unwrap_or(1);
        } else if let Some(secs) = arg.strip_prefix("--benchmark_cooldown=") {
            cooldown_secs = secs.parse().unwrap_or(0);
        } else if arg == "--help" {
            println!("benchmark [--benchmark_filter=<text>]");
        println!("          [--benchmark_min_time=<seconds>]");
            println!("          [--benchmark_repetitions=<n>]");
            println!("          [--benchmark_cooldown=<seconds>]");
            return;
        }
    }

    let mut list: Vec<Benchmark> = Vec::new();
    benchmark_adler32::register(&mut list);
    benchmark_adler32_copy::register(&mut list);
    benchmark_chunkmemset::register(&mut list);
    benchmark_compare256::register(&mut list);
    benchmark_compare256_rle::register(&mut list);
    benchmark_compress::register(&mut list);
    benchmark_corpora::register(&mut list);
    benchmark_crc32::register(&mut list);
    benchmark_crc32_copy::register(&mut list);
    benchmark_deflate::register(&mut list);
    benchmark_inflate::register(&mut list);
    benchmark_inflate_chunked::register(&mut list);
    benchmark_insert_string::register(&mut list);
    #[cfg(feature = "with_benchmark_apps")]
    {
        benchmark_png_decode::register(&mut list);
        benchmark_png_decode_small::register(&mut list);
        benchmark_png_encode::register(&mut list);
    }
    benchmark_slidehash::register(&mut list);
    benchmark_uncompress::register(&mut list);

    let mut display = CooldownReporter { cooldown_secs, first_report: true };
    println!("{:<40} {:>15} {:>12}", "Benchmark", "Time", "Iterations");
    for b in &list {
        for args in &b.args.0 {
            let mut name = b.name.clone();
            for arg in args {
                name += &format!("/{}", arg);
            }
            if !name.contains(&filter) {
                continue;
            }
            let mut report: Vec<String> = Vec::new();
            for _ in 0..repetitions {
                let mut state = State { args: args.clone(), iterations: 0, elapsed: Duration::ZERO, error: Cell::new(None), counters: BTreeMap::new() };
                (b.func)(&mut state);
                report.push(match state.error.get() {
                    Some(msg) => format!("{:<40} ERROR OCCURRED: '{}'", name, msg),
                    None => format!("{:<40} {:>12.2} ns {:>12}{}", name, state.elapsed.as_nanos() as f64 / state.iterations as f64, state.iterations,
                                    state.counters.iter().map(|(name, value)| format!(" {}={:.3}", name, value)).collect::<String>()),
                });
            }
            display.report_runs(&report);
        }
    }
}
