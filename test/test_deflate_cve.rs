/* test_deflate_cve.rs - Test deflate() round-trips the sample inputs from past CVEs */

use crate::test_data_p::get_data_file;
use std::ffi::{c_int, c_ulong, c_void};
use std::mem::zeroed;
use std::slice::from_raw_parts;
use z::zconf::MAX_WBITS;
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

/* CVE-2018-25032 - Memory corruption when compressing if the input has many distant matches.
 * Sample inputs by Tavis Ormandy (Z_FIXED) and Eric Biggers (default strategy). */
struct cve_2018_25032_param {
    file: &'static str,
    size: usize,
    strategy: i32,
    level: i32,
    name: &'static str,
}

#[rustfmt::skip]
static cve_2018_25032_params: [cve_2018_25032_param; 6] = [
    cve_2018_25032_param { file: "../CVE-2018-25032/fixed.txt",   size: 32768, strategy: Z_FIXED,            level: 6, name: "fixed_level_6" },
    cve_2018_25032_param { file: "../CVE-2018-25032/fixed.txt",   size: 32768, strategy: Z_FIXED,            level: 1, name: "fixed_level_1" },
    cve_2018_25032_param { file: "../CVE-2018-25032/fixed.txt",   size: 32768, strategy: Z_FIXED,            level: 2, name: "fixed_level_2" },
    cve_2018_25032_param { file: "../CVE-2018-25032/default.txt", size: 48192, strategy: Z_DEFAULT_STRATEGY, level: 6, name: "default_level_6" },
    cve_2018_25032_param { file: "../CVE-2018-25032/default.txt", size: 48192, strategy: Z_DEFAULT_STRATEGY, level: 1, name: "default_level_1" },
    cve_2018_25032_param { file: "../CVE-2018-25032/default.txt", size: 48192, strategy: Z_DEFAULT_STRATEGY, level: 2, name: "default_level_2" },
];

unsafe fn roundtrip(p: &cve_2018_25032_param) {
    let mut strm: z_stream;
    let mut err: c_int;

    let src: *mut u8 = get_data_file(p.file, p.size);
    assert!(!src.is_null(), "cannot read {}", p.file);

    strm = zeroed();
    err = deflateInit2(&mut strm, p.level, Z_DEFLATED, -MAX_WBITS, 1, p.strategy);
    assert_eq!(err, Z_OK);

    let compr_size: usize = deflateBound(&mut strm, p.size as c_ulong) as usize;
    let compr = malloc(compr_size) as *mut u8;
    assert!(!compr.is_null());

    /* The whole input goes to a single Z_FINISH call, as in the original reproducer */
    strm.next_in = src;
    strm.avail_in = p.size as u32;
    strm.next_out = compr;
    strm.avail_out = compr_size as u32;
    err = deflate(&mut strm, Z_FINISH);
    assert_eq!(err, Z_STREAM_END);
    let compr_len: usize = strm.total_out as usize;
    err = deflateEnd(&mut strm);
    assert_eq!(err, Z_OK);

    let uncompr = malloc(p.size) as *mut u8;
    assert!(!uncompr.is_null());

    strm = zeroed();
    err = inflateInit2(&mut strm, -MAX_WBITS);
    assert_eq!(err, Z_OK);

    strm.next_in = compr;
    strm.avail_in = compr_len as u32;
    strm.next_out = uncompr;
    strm.avail_out = p.size as u32;
    err = inflate(&mut strm, Z_FINISH);
    assert_eq!(err, Z_STREAM_END);
    assert_eq!(strm.total_out, p.size as _);
    err = inflateEnd(&mut strm);
    assert_eq!(err, Z_OK);

    assert!(from_raw_parts(uncompr, p.size) == from_raw_parts(src, p.size));

    free(src as *mut c_void);
    free(compr as *mut c_void);
    free(uncompr as *mut c_void);
}

#[test]
fn deflate_cve_2018_25032_roundtrip() {
    for p in &cve_2018_25032_params {
        eprintln!("{}", p.name);
        unsafe { roundtrip(p) };
    }
}
