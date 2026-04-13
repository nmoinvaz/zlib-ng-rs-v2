/* benchmark_corpora.rs -- benchmark deflate/inflate with real-world data
 * Copyright (C) 2026 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * Benchmarks against the zlib-ng/corpora repository which contains multiple
 * test corpora (silesia, calgary, canterbury, large, snappy, etc.).
 *
 * Clone the corpora repo:
 *   git clone https://github.com/zlib-ng/corpora test/data/corpora
 */

use crate::{Benchmark, State};
use std::cell::RefCell;
use std::ffi::{c_int, c_void};
use std::fs;
use std::mem::zeroed;
use std::ptr::null_mut;
use std::rc::Rc;
use z::zbuild::z_uintmax_t;
use z::zconf::{MAX_MEM_LEVEL, MAX_WBITS};
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

const CORPORA_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/test/data/corpora");

struct corpus_file {
    path: String,
    data: Option<Vec<u8>>,
    size: usize,
}

/* List regular files in a directory (non-recursive, skips dotfiles and empty files) */
fn list_files(dir: &str) -> Vec<corpus_file> {
    let mut files: Vec<corpus_file> = Vec::new();

    let Ok(d) = fs::read_dir(dir) else {
        return files;
    };
    for ent in d.flatten() {
        let name = ent.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let fullpath = format!("{}/{}", dir, name);
        if let Ok(st) = fs::metadata(&fullpath) {
            if st.is_file() && st.len() > 0 {
                files.push(corpus_file { path: fullpath, data: None, size: st.len() as usize });
            }
        }
    }

    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}

/* List subdirectories in a directory (skips dotfiles) */
fn list_subdirs(dir: &str) -> Vec<String> {
    let mut subdirs: Vec<String> = Vec::new();

    let Ok(d) = fs::read_dir(dir) else {
        return subdirs;
    };
    for ent in d.flatten() {
        let name = ent.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let fullpath = format!("{}/{}", dir, name);
        if let Ok(st) = fs::metadata(&fullpath) {
            if st.is_dir() {
                subdirs.push(fullpath);
            }
        }
    }

    subdirs.sort();
    subdirs
}

/* Load a single corpus file's data on demand */
fn load_corpus_file(cf: &mut corpus_file) -> bool {
    if cf.data.is_some() {
        return true;
    }

    let Ok(buf) = fs::read(&cf.path) else {
        return false;
    };
    if buf.len() != cf.size {
        return false;
    }

    cf.data = Some(buf);
    true
}

/* Discover corpus files without loading their contents */
fn discover_corpora() -> Vec<corpus_file> {
    let mut corpora_files: Vec<corpus_file> = Vec::new();
    for subdir in list_subdirs(CORPORA_DIR) {
        corpora_files.extend(list_files(&subdir));
    }
    corpora_files
}

struct deflate_corpora<'a> {
    cf: &'a mut corpus_file,
    level: c_int,
    outbuff: *mut u8,
    outbuff_size: z_uintmax_t,
    strm: z_stream,
}

impl<'a> deflate_corpora<'a> {
    unsafe fn new(cf: &'a mut corpus_file, level: c_int) -> Self {
        deflate_corpora { cf, level, outbuff: null_mut(), outbuff_size: 0, strm: zeroed() }
    }

    unsafe fn set_up(&mut self) {
        if !load_corpus_file(self.cf) {
            return;
        }

        self.outbuff_size = deflateBound(null_mut(), self.cf.size as _) as z_uintmax_t;
        self.outbuff = malloc(self.outbuff_size as usize) as *mut u8;
        if self.outbuff.is_null() {
            return;
        }

        deflateInit2(&mut self.strm, self.level, Z_DEFLATED, MAX_WBITS, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY);
    }

    unsafe fn bench(&mut self, state: &mut State) {
        let Some(data) = self.cf.data.as_ref().filter(|_| !self.outbuff.is_null()) else {
            state.skip_with_error("setup failed");
            return;
        };

        let mut error: Option<&'static str> = None;
        state.iterate(|| {
            if error.is_some() {
                return;
            }

            let mut err: c_int = deflateReset(&mut self.strm);
            if err != Z_OK {
                error = Some("deflateReset did not return Z_OK");
                return;
            }

            self.strm.avail_in = self.cf.size as u32;
            self.strm.next_in = data.as_ptr();
            self.strm.next_out = self.outbuff;
            self.strm.avail_out = self.outbuff_size as u32;

            err = deflate(&mut self.strm, Z_FINISH);
            if err != Z_STREAM_END {
                error = Some("deflate did not return Z_STREAM_END");
            }
        });
        if let Some(msg) = error {
            state.skip_with_error(msg);
        }

        state.counters.insert("compressed", self.strm.total_out as f64);
        state.counters.insert("ratio", self.cf.size as f64 / self.strm.total_out as f64);
    }

    unsafe fn tear_down(&mut self) {
        if !self.outbuff.is_null() {
            deflateEnd(&mut self.strm);
            free(self.outbuff as _);
            self.outbuff = null_mut();
        }
    }
}

struct inflate_corpora<'a> {
    cf: &'a mut corpus_file,
    compressed: *mut u8,
    compressed_size: usize,
    outbuff: *mut u8,
    strm: z_stream,
}

impl<'a> inflate_corpora<'a> {
    unsafe fn new(cf: &'a mut corpus_file) -> Self {
        inflate_corpora { cf, compressed: null_mut(), compressed_size: 0, outbuff: null_mut(), strm: zeroed() }
    }

    unsafe fn set_up(&mut self) {
        let mut err: c_int;

        if !load_corpus_file(self.cf) {
            return;
        }

        self.outbuff = malloc(self.cf.size) as *mut u8;

        /* Pre-compress the file for inflate benchmarking */
        let comp_bound: z_uintmax_t = deflateBound(null_mut(), self.cf.size as _) as z_uintmax_t;
        self.compressed = malloc(comp_bound as usize) as *mut u8;

        if !self.compressed.is_null() {
            let mut dstrm: z_stream = zeroed();

            err = deflateInit2(&mut dstrm, Z_BEST_COMPRESSION, Z_DEFLATED, -MAX_WBITS,
                               MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY);
            if err == Z_OK {
                dstrm.avail_in = self.cf.size as u32;
                dstrm.next_in = self.cf.data.as_ref().unwrap().as_ptr();
                dstrm.next_out = self.compressed;
                dstrm.avail_out = comp_bound as u32;

                err = deflate(&mut dstrm, Z_FINISH);
                if err == Z_STREAM_END {
                    self.compressed_size = dstrm.total_out as usize;
                }
                deflateEnd(&mut dstrm);
            }
        }

        inflateInit2(&mut self.strm, -MAX_WBITS);
    }

    unsafe fn bench(&mut self, state: &mut State) {
        if self.compressed.is_null() || self.outbuff.is_null() {
            state.skip_with_error("setup failed");
            return;
        }

        let mut error: Option<&'static str> = None;
        state.iterate(|| {
            if error.is_some() {
                return;
            }

            let mut err: c_int = inflateReset(&mut self.strm);
            if err != Z_OK {
                error = Some("inflateReset did not return Z_OK");
                return;
            }

            self.strm.avail_in = self.compressed_size as u32;
            self.strm.next_in = self.compressed;
            self.strm.avail_out = self.cf.size as u32;
            self.strm.next_out = self.outbuff;

            err = inflate(&mut self.strm, Z_FINISH);
            if err != Z_STREAM_END {
                error = Some("inflate did not return Z_STREAM_END");
            }
        });
        if let Some(msg) = error {
            state.skip_with_error(msg);
        }

        state.counters.insert("compressed", self.strm.total_out as f64);
        state.counters.insert("ratio", self.cf.size as f64 / self.strm.total_out as f64);
    }

    unsafe fn tear_down(&mut self) {
        if !self.compressed.is_null() {
            inflateEnd(&mut self.strm);
            free(self.compressed as _);
            self.compressed = null_mut();
        }
        free(self.outbuff as _);
        self.outbuff = null_mut();
    }
}

/* Dynamic benchmark registration at startup */
pub fn register(list: &mut Vec<Benchmark>) {
    let levels: [c_int; 5] = [1, 3, 6, 8, 9];

    let prefix_len = CORPORA_DIR.len() + 1;

    for cf in discover_corpora() {
        let label = cf.path[prefix_len..].to_string();
        let cf = Rc::new(RefCell::new(cf));

        for level in levels {
            let cf = cf.clone();
            list.push(Benchmark {
                name: format!("deflate_corpora/{}/level:{}", label, level),
                args: vec![vec![]].into(),
                func: Box::new(move |state| unsafe {
                    let mut cf = cf.borrow_mut();
                    let mut fixture = deflate_corpora::new(&mut cf, level);
                    fixture.set_up();
                    fixture.bench(state);
                    fixture.tear_down();
                }),
            });
        }

        list.push(Benchmark {
            name: format!("inflate_corpora/{}", label),
            args: vec![vec![]].into(),
            func: Box::new(move |state| unsafe {
                let mut cf = cf.borrow_mut();
                let mut fixture = inflate_corpora::new(&mut cf);
                fixture.set_up();
                fixture.bench(state);
                fixture.tear_down();
            }),
        });
    }
}
