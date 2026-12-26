/* test_dict.rs - Test deflate() and inflate() with preset dictionary */

use crate::test_shared::*;
use std::ffi::{CStr, c_char, c_int, c_uint};
use std::mem::zeroed;
use std::ptr::null_mut;
use z::zbuild::z_size_t;
use z::zlib::*;

unsafe extern "C" {
    fn strcpy(dst: *mut c_char, src: *const c_char) -> *mut c_char;
}

/* Maximum dictionary size, according to inflateGetDictionary() description. */
const MAX_DICTIONARY_SIZE: usize = 32768;

static dictionary: &[u8] = b"hello\0";

#[test]
fn dictionary_basic() {
    unsafe {
        let (mut c_stream, mut d_stream): (z_stream, z_stream) = (zeroed(), zeroed());
        let (mut compr, mut uncompr): ([u8; 128], [u8; 128]) = ([0; 128], [0; 128]);
        let (mut compr_len, uncompr_len): (z_size_t, z_size_t) = (size_of_val(&compr) as _, size_of_val(&uncompr) as _);
        let dict_adler;
        let mut check_dict: [u8; MAX_DICTIONARY_SIZE] = [0; MAX_DICTIONARY_SIZE];
        let mut check_dict_len: u32 = 0;
        let mut err: c_int;

        err = deflateInit(&mut c_stream, Z_BEST_COMPRESSION);
        assert_eq!(err, Z_OK);

        err = deflateSetDictionary(&mut c_stream,
            dictionary.as_ptr(), dictionary.len() as c_uint);
        assert_eq!(err, Z_OK);

        dict_adler = c_stream.adler;
        c_stream.next_out = compr.as_mut_ptr();
        c_stream.avail_out = compr_len as u32;

        c_stream.next_in = hello as _;
        c_stream.avail_in = hello_len as u32;

        err = deflate(&mut c_stream, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);

        err = deflateEnd(&mut c_stream);
        assert_eq!(err, Z_OK);

        compr_len = c_stream.total_out as z_size_t;

        strcpy(uncompr.as_mut_ptr() as *mut c_char, c"garbage garbage garbage".as_ptr());

        d_stream.next_in = compr.as_ptr();
        d_stream.avail_in = compr_len as u32;

        err = inflateInit(&mut d_stream);
        assert_eq!(err, Z_OK);

        d_stream.next_out = uncompr.as_mut_ptr();
        d_stream.avail_out = uncompr_len as u32;

        loop {
            err = inflate(&mut d_stream, Z_NO_FLUSH);
            if err == Z_STREAM_END {
                break;
            }
            if err == Z_NEED_DICT {
                assert_eq!(d_stream.adler, dict_adler);
                err = inflateSetDictionary(&mut d_stream, dictionary.as_ptr(),
                    dictionary.len() as c_uint);
                assert_eq!(d_stream.adler, dict_adler);
            }
            assert_eq!(err, Z_OK);
        }

        err = inflateGetDictionary(&mut d_stream, null_mut(), &mut check_dict_len);
        assert_eq!(err, Z_OK);
        #[cfg(not(feature = "s390_dfltcc_inflate"))]
        assert!(check_dict_len as usize >= dictionary.len());

        err = inflateGetDictionary(&mut d_stream, check_dict.as_mut_ptr(), &mut check_dict_len);
        assert_eq!(err, Z_OK);
        #[cfg(not(feature = "s390_dfltcc_inflate"))]
        assert!(check_dict[..dictionary.len()] == *dictionary);

        err = inflateEnd(&mut d_stream);
        assert_eq!(err, Z_OK);

        assert_eq!(CStr::from_ptr(uncompr.as_ptr() as *const c_char), CStr::from_ptr(hello));
    }
}

/* The header and dictionary id consumed before Z_NEED_DICT count toward total_in. */
#[test]
fn dictionary_need_dict_total_in() {
    unsafe {
        let mut c_stream: z_stream = zeroed();
        let mut d_stream: z_stream = zeroed();
        let mut compr: [u8; 128] = [0; 128];
        let mut uncompr: [u8; 128] = [0; 128];
        let compr_len: u32;
        let mut err: c_int;

        err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
        assert_eq!(err, Z_OK);
        err = deflateSetDictionary(&mut c_stream, dictionary.as_ptr(), dictionary.len() as c_uint);
        assert_eq!(err, Z_OK);

        c_stream.next_in = hello as _;
        c_stream.avail_in = hello_len as u32;
        c_stream.next_out = compr.as_mut_ptr();
        c_stream.avail_out = size_of_val(&compr) as u32;
        err = deflate(&mut c_stream, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);
        compr_len = c_stream.total_out as u32;
        err = deflateEnd(&mut c_stream);
        assert_eq!(err, Z_OK);

        err = inflateInit(&mut d_stream);
        assert_eq!(err, Z_OK);
        d_stream.next_in = compr.as_ptr();
        d_stream.avail_in = compr_len;
        d_stream.next_out = uncompr.as_mut_ptr();
        d_stream.avail_out = size_of_val(&uncompr) as u32;

        err = inflate(&mut d_stream, Z_NO_FLUSH);
        assert_eq!(err, Z_NEED_DICT);
        /* Two header bytes and four dictionary id bytes. */
        assert_eq!(d_stream.total_in, 6);
        assert_eq!(d_stream.avail_in, compr_len - 6);

        err = inflateSetDictionary(&mut d_stream, dictionary.as_ptr(), dictionary.len() as c_uint);
        assert_eq!(err, Z_OK);
        err = inflate(&mut d_stream, Z_FINISH);
        assert_eq!(err, Z_STREAM_END);
        assert_eq!(d_stream.total_in as u32, compr_len);
        assert_eq!(d_stream.total_out as u32, hello_len as u32);

        err = inflateEnd(&mut d_stream);
        assert_eq!(err, Z_OK);
        assert_eq!(CStr::from_ptr(uncompr.as_ptr() as *const c_char), CStr::from_ptr(hello));
    }
}
