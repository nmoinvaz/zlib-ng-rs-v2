/* test_dict_params.rs - Test deflateParams() after a preset dictionary */

use crate::test_data_p::gen_random_data;
use std::ffi::{c_int, c_void};
use std::mem::zeroed;
use std::slice::from_raw_parts;
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

const DICT_SIZE: usize = 16 * 1024;
const DICT_INPUT_SIZE: usize = 4096;
const DICT_COMPR_SIZE: usize = 2 * DICT_INPUT_SIZE;

struct dictionary_params {
    level: c_int,
    strategy: c_int,
    to_level: c_int,
    to_strategy: c_int,
    name: &'static str,
}

/* Verifies that deflateParams() can switch from a configuration that never reads the hash table
 * to one that does, and still compress input that matches the dictionary. */
unsafe fn round_trip(p: &dictionary_params) {
    let dict: *mut u8 = gen_random_data(DICT_SIZE);
    assert!(!dict.is_null());
    let compr = malloc(DICT_COMPR_SIZE) as *mut u8;
    assert!(!compr.is_null());
    let uncompr = malloc(DICT_INPUT_SIZE) as *mut u8;
    assert!(!uncompr.is_null());

    /* The input is the end of the dictionary, so it compresses only if the dictionary is hashed. */
    let input: *const u8 = dict.add(DICT_SIZE - DICT_INPUT_SIZE);
    let (mut c_stream, mut d_stream): (z_stream, z_stream) = (zeroed(), zeroed());

    assert_eq!(deflateInit2(&mut c_stream, p.level, Z_DEFLATED, 15, 8, p.strategy), Z_OK, "{}", p.name);
    /* A configuration that never reads the hash table loads the dictionary without hashing it. */
    assert_eq!(deflateSetDictionary(&mut c_stream, dict, DICT_SIZE as _), Z_OK, "{}", p.name);
    /* Switching to a configuration that reads the hash table must rebuild it from the window. */
    assert_eq!(deflateParams(&mut c_stream, p.to_level, p.to_strategy), Z_OK, "{}", p.name);

    c_stream.next_in = input as _;
    c_stream.avail_in = DICT_INPUT_SIZE as _;
    c_stream.next_out = compr;
    c_stream.avail_out = DICT_COMPR_SIZE as _;
    assert_eq!(deflate(&mut c_stream, Z_FINISH), Z_STREAM_END, "{}", p.name);
    let compr_len: u32 = c_stream.total_out as u32;
    assert_eq!(deflateEnd(&mut c_stream), Z_OK, "{}", p.name);

    assert_eq!(inflateInit(&mut d_stream), Z_OK, "{}", p.name);
    d_stream.next_in = compr;
    d_stream.avail_in = compr_len;
    d_stream.next_out = uncompr;
    d_stream.avail_out = DICT_INPUT_SIZE as _;
    assert_eq!(inflate(&mut d_stream, Z_NO_FLUSH), Z_NEED_DICT, "{}", p.name);
    assert_eq!(inflateSetDictionary(&mut d_stream, dict, DICT_SIZE as _), Z_OK, "{}", p.name);
    assert_eq!(inflate(&mut d_stream, Z_NO_FLUSH), Z_STREAM_END, "{}", p.name);
    assert_eq!(inflateEnd(&mut d_stream), Z_OK, "{}", p.name);

    assert_eq!(d_stream.total_out as usize, DICT_INPUT_SIZE, "{}", p.name);
    assert!(from_raw_parts(uncompr, DICT_INPUT_SIZE) == from_raw_parts(input, DICT_INPUT_SIZE), "{}", p.name);
    /* Matches are found through the hash table, so if it was not rebuilt from the window the
     * input is emitted as literals. */
    assert!((compr_len as usize) < DICT_INPUT_SIZE / 2, "{}", p.name);

    free(dict as *mut c_void);
    free(compr as *mut c_void);
    free(uncompr as *mut c_void);
}

#[test]
fn dictionary_rebuild() {
    let params = [
        dictionary_params { level: 0, strategy: Z_DEFAULT_STRATEGY, to_level: 6, to_strategy: Z_DEFAULT_STRATEGY, name: "stored_to_level6" },
        dictionary_params { level: 6, strategy: Z_HUFFMAN_ONLY, to_level: 6, to_strategy: Z_DEFAULT_STRATEGY, name: "huffman_to_default" },
        dictionary_params { level: 6, strategy: Z_RLE, to_level: 6, to_strategy: Z_DEFAULT_STRATEGY, name: "rle_to_default" },
    ];
    for p in &params {
        unsafe { round_trip(p) };
    }
}
