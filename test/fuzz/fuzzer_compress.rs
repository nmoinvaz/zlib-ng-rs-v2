#![cfg_attr(feature = "lib_fuzzing_engine", no_main)]

#[cfg(not(feature = "lib_fuzzing_engine"))]
#[path = "standalone_fuzz_target_runner.rs"]
mod standalone_fuzz_target_runner;

use std::ffi::{c_int, c_uchar, c_uint};
use std::slice::from_raw_parts;
use z::zbuild::{z_size_t, z_uintmax_t};
use z::zlib::*;

static mut data: *const u8 = std::ptr::null();
static mut dataLen: usize = 0;

unsafe fn check_compress_level(compr: &mut [u8], uncompr: &mut [u8], level: c_int) {
    let mut comprLen: z_size_t = compr.len() as z_size_t;
    let mut uncomprLen: z_size_t = uncompr.len() as z_size_t;
    compress2(compr.as_mut_ptr(), &raw mut comprLen as *mut z_uintmax_t, data, dataLen as z_uintmax_t, level);
    uncompress(uncompr.as_mut_ptr(), &raw mut uncomprLen as *mut z_uintmax_t, compr.as_ptr(), comprLen as z_uintmax_t);

    /* Make sure compress + uncompress gives back the input data. */
    assert!(dataLen == uncomprLen as usize);
    assert!(*from_raw_parts(data, dataLen) == uncompr[..dataLen]);
}

macro_rules! put_byte {
    ($s:expr, $i:expr, $c:expr) => { $s[$i] = $c as c_uchar };
}

fn write_zlib_header(s: &mut [u8]) {
    let level_flags: c_uint = 0; /* compression level (0..3) */
    let w_bits: c_uint = 8;      /* window size log2(w_size)  (8..16) */
    let mut header: c_uint = (Z_DEFLATED as c_uint + ((w_bits - 8) << 4)) << 8;
    header |= level_flags << 6;

    header += 31 - (header % 31);

    /* s is guaranteed to be longer than 2 bytes. */
    put_byte!(s, 0, header >> 8);
    put_byte!(s, 1, header & 0xff);
}

unsafe fn check_decompress(compr: &mut [u8]) {
    /* We need to write a valid zlib header of size two bytes. Copy the input data
       in a larger buffer. Do not modify the input data to avoid libFuzzer error:
       fuzz target overwrites its const input. */
    let copyLen: usize = dataLen + 2;
    let mut copy: Vec<u8> = vec![0; copyLen];
    let mut comprLen: z_size_t = compr.len() as z_size_t;
    copy[2..].copy_from_slice(from_raw_parts(data, dataLen));
    write_zlib_header(&mut copy);

    uncompress(compr.as_mut_ptr(), &raw mut comprLen as *mut z_uintmax_t, copy.as_ptr(), copyLen as z_uintmax_t);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn LLVMFuzzerTestOneInput(d: *const u8, size: usize) -> c_int {
    /* compressBound does not provide enough space for low compression levels. */
    let comprLen: z_size_t = 100 + 2 * compressBound(size as z_uintmax_t) as z_size_t;
    let uncomprLen: z_size_t = size as z_size_t;

    /* Discard inputs larger than 1Mb. */
    static kMaxSize: usize = 1024 * 1024;

    if size < 1 || size > kMaxSize {
        return 0;
    }

    data = d;
    dataLen = size;
    let mut compr: Vec<u8> = vec![0; comprLen as usize];
    let mut uncompr: Vec<u8> = vec![0; uncomprLen as usize];

    check_compress_level(&mut compr, &mut uncompr, 1);
    check_compress_level(&mut compr, &mut uncompr, 3);
    check_compress_level(&mut compr, &mut uncompr, 6);
    check_compress_level(&mut compr, &mut uncompr, 7);

    check_decompress(&mut compr);

    /* This function must return 0. */
    0
}

#[cfg(not(feature = "lib_fuzzing_engine"))]
fn main() {
    standalone_fuzz_target_runner::main();
}
