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
mod benchmark_data_types;
mod benchmark_deflate;
mod benchmark_inflate;
mod benchmark_inflate_chunked;
mod benchmark_insert_string;
mod benchmark_longest_match;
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
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[path = "../test_cpu_features.rs"]
mod test_cpu_features;
#[path = "../test_data_p.rs"]
mod test_data_p;

use std::cell::Cell;
use std::collections::BTreeMap;
#[cfg(windows)]
use std::ffi::{CString, c_char, c_int, c_long, c_void};
#[cfg(target_vendor = "apple")]
use std::ffi::{CString, c_char, c_int, c_short, c_void};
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

    pub fn skipped(&self) -> bool {
        self.error.get().is_some()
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

#[cfg(target_vendor = "apple")]
const POSIX_SPAWN_SETEXEC: c_short = 0x0040;
#[cfg(target_vendor = "apple")]
const _POSIX_SPAWN_DISABLE_ASLR: c_short = 0x0100;

#[cfg(target_vendor = "apple")]
type posix_spawnattr_t = *mut c_void;

#[cfg(target_vendor = "apple")]
unsafe extern "C" {
    fn _dyld_get_image_vmaddr_slide(image_index: u32) -> isize;
    fn _NSGetExecutablePath(buf: *mut c_char, bufsize: *mut u32) -> c_int;
    fn _NSGetEnviron() -> *mut *mut *mut c_char;
    fn posix_spawnattr_init(attr: *mut posix_spawnattr_t) -> c_int;
    fn posix_spawnattr_setflags(attr: *mut posix_spawnattr_t, flags: c_short) -> c_int;
    fn posix_spawnattr_destroy(attr: *mut posix_spawnattr_t) -> c_int;
    fn posix_spawn(pid: *mut c_int, path: *const c_char, file_actions: *const c_void, attrp: *const posix_spawnattr_t,
                   argv: *const *mut c_char, envp: *const *mut c_char) -> c_int;
}

/* Re-execs the process image in place (same pid, execve semantics) with ASLR disabled so code
   and stack get identical addresses every launch. A zero main-image slide means ASLR is already
   off, which also terminates the re-exec after one round. Returns false when ASLR could not be
   disabled. */
#[cfg(target_vendor = "apple")]
unsafe fn reenter_without_aslr() -> bool {
    /* A zero main-image slide means ASLR is already off, nothing to do. */
    if _dyld_get_image_vmaddr_slide(0) == 0 {
        return true;
    }

    /* A nonzero slide after the re-exec means the kernel ignored the spawn flag. */
    if std::env::var_os("BENCHMARK_REENTERED_NO_ASLR").is_some() {
        return false;
    }
    std::env::set_var("BENCHMARK_REENTERED_NO_ASLR", "1");

    let mut size: u32 = 0;
    _NSGetExecutablePath(std::ptr::null_mut(), &mut size);
    let mut exe_path: Vec<c_char> = vec![0; size as usize];
    if _NSGetExecutablePath(exe_path.as_mut_ptr(), &mut size) != 0 {
        return false;
    }

    let args: Vec<CString> = std::env::args().map(|arg| CString::new(arg).unwrap()).collect();
    let mut argv: Vec<*mut c_char> = args.iter().map(|arg| arg.as_ptr() as *mut c_char).collect();
    argv.push(std::ptr::null_mut());

    let mut attr: posix_spawnattr_t = std::ptr::null_mut();
    if posix_spawnattr_init(&mut attr) != 0 {
        return false;
    }
    if posix_spawnattr_setflags(&mut attr, POSIX_SPAWN_SETEXEC | _POSIX_SPAWN_DISABLE_ASLR) == 0 {
        posix_spawn(std::ptr::null_mut(), exe_path.as_ptr(), std::ptr::null(), &attr, argv.as_ptr(), *_NSGetEnviron());
    }

    /* Only reached when the exec failed */
    posix_spawnattr_destroy(&mut attr);
    false
}

/* Like MaybeReenterWithoutASLR() of Google Benchmark. */
#[cfg(target_os = "linux")]
unsafe fn MaybeReenterWithoutASLR() {
    use std::ffi::{c_int, c_ulong};
    use std::os::unix::process::CommandExt;
    unsafe extern "C" {
        fn personality(persona: c_ulong) -> c_int;
    }
    const ADDR_NO_RANDOMIZE: c_int = 0x0040000;

    let curr_personality: c_int = personality(0xffffffff);
    if curr_personality == -1 || curr_personality & ADDR_NO_RANDOMIZE != 0 {
        return;
    }
    if personality((curr_personality | ADDR_NO_RANDOMIZE) as c_ulong) == -1 {
        return;
    }
    let new_personality: c_int = personality(0xffffffff);
    if new_personality == -1 || new_personality & ADDR_NO_RANDOMIZE == 0 {
        return;
    }
    let mut args = std::env::args_os();
    if let Some(program) = args.next() {
        let _ = std::process::Command::new(program).args(args).exec();
    }
}

#[cfg(windows)]
unsafe extern "C" {
    fn strtol(str: *const c_char, endptr: *mut *mut c_char, base: c_int) -> c_long;
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn GetLastError() -> u32;
    fn SetPriorityClass(process: *mut c_void, priority_class: u32) -> c_int;
    fn SetProcessAffinityMask(process: *mut c_void, mask: usize) -> c_int;
    fn SetProcessInformation(process: *mut c_void, class: c_int, information: *mut c_void, size: u32) -> c_int;
}

#[cfg(windows)]
#[repr(C)]
struct PROCESS_POWER_THROTTLING_STATE {
    Version: u32,
    ControlMask: u32,
    StateMask: u32,
}

#[cfg(windows)]
const PROCESS_POWER_THROTTLING_CURRENT_VERSION: u32 = 1;
#[cfg(windows)]
const PROCESS_POWER_THROTTLING_EXECUTION_SPEED: u32 = 1;
#[cfg(windows)]
const ProcessPowerThrottling: c_int = 4;
#[cfg(windows)]
const NORMAL_PRIORITY_CLASS: u32 = 0x20;
#[cfg(windows)]
const HIGH_PRIORITY_CLASS: u32 = 0x80;
#[cfg(windows)]
const REALTIME_PRIORITY_CLASS: u32 = 0x100;

/* Parses a taskset-style CPU list ("3", "0,2,4", "0-3") into an affinity mask. Returns false on
   malformed input. CPUs beyond the mask width are ignored since a mask covers one processor group. */
#[cfg(windows)]
unsafe fn parse_cpu_mask(mut list: *const c_char, mask_out: &mut usize) -> bool {
    let mut mask: usize = 0;
    while *list != 0 {
        let mut end: *mut c_char = std::ptr::null_mut();
        let lo: c_long = strtol(list, &mut end, 10);
        if end as *const c_char == list {
            return false;
        }
        let mut hi: c_long = lo;
        if *end == b'-' as c_char {
            let mut range_end: *mut c_char = std::ptr::null_mut();
            hi = strtol(end.add(1), &mut range_end, 10);
            if range_end == end.add(1) || hi < lo {
                return false;
            }
            end = range_end;
        }
        if *end != 0 && *end != b',' as c_char {
            return false;
        }
        let mut cpu: c_long = lo;
        while cpu <= hi && cpu < usize::BITS as c_long {
            if cpu >= 0 {
                mask |= 1 << cpu;
            }
            cpu += 1;
        }
        while *end == b',' as c_char {
            end = end.add(1);
        }
        list = end;
    }
    *mask_out = mask;
    true
}

fn main() {
    let mut cooldown_secs: u32 = 0;
    #[cfg(windows)]
    let mut cpu_affinity: Option<String> = None;
    #[cfg(windows)]
    let mut priority: Option<String> = None;
    #[cfg(windows)]
    let mut no_power_throttling: bool = false;

    #[cfg(not(any(feature = "build_alt", feature = "disable_runtime_cpu_detection")))]
    std::sync::LazyLock::force(&test_cpu_features::test_cpu_features);

    /* --benchmark_filter=<text> runs only the benchmarks that have the text in their name,
     * --benchmark_repetitions=<n> runs each benchmark n times */
    let mut filter = String::new();
    let mut repetitions = 1;
    let mut help = false;
    let mut data_types: Option<String> = None;
    let mut no_aslr: bool = false;
    for arg in std::env::args() {
        if let Some(text) = arg.strip_prefix("--benchmark_filter=") {
            filter = text.trim_end_matches('*').to_string();
        } else if let Some(n) = arg.strip_prefix("--benchmark_repetitions=") {
            repetitions = n.parse().unwrap_or(1);
        } else if let Some(secs) = arg.strip_prefix("--benchmark_cooldown=") {
            cooldown_secs = secs.parse().unwrap_or(0);
        } else if let Some(types) = arg.strip_prefix("--benchmark_data_types=") {
            data_types = Some(types.to_string());
        } else if arg == "--benchmark_no_aslr" {
            no_aslr = true;
        } else if arg == "--help" {
            help = true;
        }
        #[cfg(windows)]
        if let Some(list) = arg.strip_prefix("--benchmark_cpu_affinity=") {
            cpu_affinity = Some(list.to_string());
        } else if let Some(name) = arg.strip_prefix("--benchmark_priority=") {
            priority = Some(name.to_string());
        } else if arg == "--benchmark_no_power_throttling" {
            no_power_throttling = true;
        }
    }

    /* Disabling ASLR fixes code and stack addresses across launches, removing the
       run-to-run layout luck that shifts branch-predictor and cache behavior. It
       re-execs in place, preserving the pid so a parent waiting on the process is
       unaffected. */
    if no_aslr {
        #[cfg(target_vendor = "apple")]
        if unsafe { !reenter_without_aslr() } {
            eprintln!("warning: --benchmark_no_aslr could not disable ASLR, continuing with it enabled");
        }
        #[cfg(target_os = "linux")]
        unsafe {
            MaybeReenterWithoutASLR();
        }
        #[cfg(not(any(target_vendor = "apple", target_os = "linux")))]
        eprintln!("warning: --benchmark_no_aslr is not supported on this platform");
    }

    let data_type_mask: u32 = benchmark_data_types::benchmark_data_types_parse(data_types.as_deref());
    if data_type_mask == 0 {
        std::process::exit(1);
    }

    if help {
        println!("benchmark [--benchmark_filter=<text>]");
        println!("          [--benchmark_min_time=<seconds>]");
        println!("          [--benchmark_repetitions=<n>]");
        println!("          [--benchmark_cooldown=<seconds>]");
        println!("          [--benchmark_data_types=<type,...|all>]");
        println!("          [--benchmark_no_aslr]");
        #[cfg(windows)]
        {
            println!("          [--benchmark_cpu_affinity=<cpulist>]");
            println!("          [--benchmark_no_power_throttling]");
            println!("          [--benchmark_priority=<normal|high|realtime>]");
        }
        return;
    }

    #[cfg(windows)]
    unsafe {
        if let Some(cpu_affinity) = cpu_affinity {
            let mut mask: usize = 0;
            let list = CString::new(cpu_affinity.as_str()).unwrap();
            if !parse_cpu_mask(list.as_ptr(), &mut mask) {
                eprintln!("warning: invalid --benchmark_cpu_affinity='{}'", cpu_affinity);
            } else if mask == 0 {
                eprintln!("warning: --benchmark_cpu_affinity='{}' parsed to an empty mask", cpu_affinity);
            } else if SetProcessAffinityMask(GetCurrentProcess(), mask) == 0 {
                eprintln!("warning: SetProcessAffinityMask failed (error {})", GetLastError());
            }
        }

        if no_power_throttling {
            /* Clear the execution-speed bit to opt out of EcoQoS so the process runs at full
               clock on performance cores. */
            let mut state = PROCESS_POWER_THROTTLING_STATE {
                Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                StateMask: 0,
            };
            if SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, &raw mut state as *mut c_void, size_of_val(&state) as u32) == 0 {
                eprintln!("warning: failed to disable power throttling (error {})", GetLastError());
            }
        }

        if let Some(priority) = priority {
            let mut priority_class: u32 = NORMAL_PRIORITY_CLASS;
            if priority == "high" {
                priority_class = HIGH_PRIORITY_CLASS;
            } else if priority == "realtime" {
                priority_class = REALTIME_PRIORITY_CLASS;
            } else if priority != "normal" {
                eprintln!("warning: unknown --benchmark_priority '{}', using normal", priority);
            }
            if SetPriorityClass(GetCurrentProcess(), priority_class) == 0 {
                eprintln!("warning: SetPriorityClass failed (error {})", GetLastError());
            }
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
    benchmark_data_types::benchmark_data_types_register(&mut list, data_type_mask);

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
