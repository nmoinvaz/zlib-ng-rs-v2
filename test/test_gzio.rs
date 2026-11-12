/* test_gzio.rs - Test read/write of .gz files */

#![cfg_attr(feature = "no_gzcompress", allow(unused_imports))]

use crate::test_shared::*;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::null_mut;
use std::sync::Mutex;
use z::zlib::*;

unsafe extern "C" {
    fn strlen(s: *const c_char) -> usize;
    fn strcpy(dst: *mut c_char, src: *const c_char) -> *mut c_char;
}

const TESTFILE: *const c_char = c"foo.gz".as_ptr();

/* The tests share TESTFILE, and run at the same time. */
static testfile: Mutex<()> = Mutex::new(());

#[test]
fn gzip_readwrite() {
    let _guard = testfile.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(feature = "no_gzcompress")]
    {
        eprintln!("NO_GZCOMPRESS -- gz* functions cannot compress");
    }
    #[cfg(not(feature = "no_gzcompress"))]
    unsafe {
        let mut uncompr: [u8; 128] = [0; 128];
        let (compr_len, uncompr_len): (u32, u32);
        let mut pos: i64;
        let mut file: gzFile;
        let mut err: c_int = 0;

        uncompr_len = size_of_val(&uncompr) as u32;

        /* Write gz file with test data */
        file = gzopen(TESTFILE, c"wb".as_ptr());
        assert!(!file.is_null());
        /* Write hello, hello! using gzputs and gzprintf */
        gzputc(file, 'h' as c_int);
        assert_eq!(gzputs(file, c"ello".as_ptr()), 4);
        assert_eq!(gzprintf(file, c", %s!".as_ptr(), c"hello".as_ptr()), 8);
        /* Write string null-teriminator using gzseek */
        assert!(gzseek(file, 1, SEEK_CUR) >= 0);
        /* Write hello, hello! using gzfwrite using best compression level */
        assert_eq!(gzsetparams(file, Z_BEST_COMPRESSION, Z_DEFAULT_STRATEGY), Z_OK);
        assert_ne!(gzfwrite(hello as *const c_void, hello_len as _, 1, file), 0);
        /* Flush compressed bytes to file */
        assert_eq!(gzflush(file, Z_SYNC_FLUSH), Z_OK);
        compr_len = gzoffset(file) as u32;
        gzclose(file);

        /* Open gz file we previously wrote */
        file = gzopen(TESTFILE, c"rb".as_ptr());
        assert!(!file.is_null());

        /* Read uncompressed data - hello, hello! string twice */
        strcpy(uncompr.as_mut_ptr() as *mut c_char, c"garbages".as_ptr());
        assert_eq!(gzread(file, uncompr.as_mut_ptr() as *mut c_void, uncompr_len), hello_len + hello_len);
        assert_eq!(CStr::from_ptr(uncompr.as_ptr() as *const c_char), CStr::from_ptr(hello));

        /* Check position at the end of the gz file */
        assert_eq!(gzeof(file), 1);

        /* Seek backwards mid-string and check char reading with gzgetc and gzungetc */
        pos = gzseek(file, -22, SEEK_CUR) as i64;
        assert_eq!(pos, 6);
        assert_eq!(gztell(file) as i64, pos);
        assert_eq!(gzgetc(file), ' ' as c_int);
        assert_eq!(gzungetc(' ' as c_int, file), ' ' as c_int);
        /* Read first hello, hello! string with gzgets */
        strcpy(uncompr.as_mut_ptr() as *mut c_char, c"garbages".as_ptr());
        gzgets(file, uncompr.as_mut_ptr() as *mut c_char, uncompr_len as c_int);
        assert_eq!(strlen(uncompr.as_ptr() as *const c_char), 7); /* " hello!" */
        assert_eq!(CStr::from_ptr(uncompr.as_ptr() as *const c_char), CStr::from_ptr(hello.add(6)));

        /* Seek to second hello, hello! string */
        pos = gzseek(file, 14, SEEK_SET) as i64;
        assert_eq!(pos, 14);
        assert_eq!(gztell(file) as i64, pos);

        /* Check position not at end of file */
        assert_eq!(gzeof(file), 0);
        /* Read first hello, hello! string with gzfread */
        strcpy(uncompr.as_mut_ptr() as *mut c_char, c"garbages".as_ptr());
        gzfread(uncompr.as_mut_ptr() as *mut c_void, uncompr_len as _, 1, file);
        assert_eq!(CStr::from_ptr(uncompr.as_ptr() as *const c_char), CStr::from_ptr(hello));

        pos = gzoffset(file) as i64;
        assert!(pos >= 0);
        assert_eq!(pos, compr_len as i64 + 10);

        /* Trigger an error and clear it with gzclearerr */
        gzfread(uncompr.as_mut_ptr() as *mut c_void, usize::MAX as _, usize::MAX as _, file);
        gzerror(file, &mut err);
        assert_ne!(err, 0);

        gzclearerr(file);
        gzerror(file, &mut err);
        assert_eq!(err, 0);

        gzclose(file);

        assert_eq!(gzclose(null_mut()), Z_STREAM_ERROR);
    }
}

#[test]
fn gzip_setparams_invalid_parameters() {
    let _guard = testfile.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(feature = "no_gzcompress")]
    {
        eprintln!("NO_GZCOMPRESS -- gz* functions cannot compress");
    }
    #[cfg(not(feature = "no_gzcompress"))]
    unsafe {
        let mut file: gzFile = gzopen(TESTFILE, c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzsetparams(file, Z_BEST_COMPRESSION + 1, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
        assert_eq!(gzclose(file), Z_OK);

        file = gzopen(TESTFILE, c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzsetparams(file, Z_DEFAULT_COMPRESSION, Z_FIXED + 1), Z_STREAM_ERROR);
        assert_eq!(gzclose(file), Z_OK);

        file = gzopen(TESTFILE, c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzwrite(file, c"x".as_ptr() as *const c_void, 1), 1);
        assert_eq!(gzsetparams(file, Z_BEST_COMPRESSION + 1, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
        assert_eq!(gzsetparams(file, Z_DEFAULT_COMPRESSION, Z_FIXED + 1), Z_STREAM_ERROR);
        assert_eq!(gzclose(file), Z_OK);
    }
}

#[test]
fn gzip_setparams_small_output_buffer() {
    let _guard = testfile.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(feature = "no_gzcompress")]
    {
        eprintln!("NO_GZCOMPRESS -- gz* functions cannot compress");
    }
    #[cfg(not(feature = "no_gzcompress"))]
    unsafe {
        let mut input: Vec<u8> = vec![0; 100000];
        let mut output: Vec<u8> = vec![0; input.len()];
        let mut random: u32 = 1;

        for byte in &mut input {
            random = random.wrapping_mul(1664525).wrapping_add(1013904223);
            *byte = (random >> 24) as u8;
        }

        let mut file: gzFile = gzopen(TESTFILE, c"wb1".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzbuffer(file, 9), 0);
        assert_eq!(gzwrite(file, input.as_ptr() as *const c_void, input.len() as u32), input.len() as c_int);
        assert_eq!(gzsetparams(file, 9, Z_DEFAULT_STRATEGY), Z_OK);
        assert_eq!(gzclose(file), Z_OK);

        file = gzopen(TESTFILE, c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzread(file, output.as_mut_ptr() as *mut c_void, output.len() as u32), output.len() as c_int);
        assert!(output == input);
        assert_eq!(gzclose(file), Z_OK);
    }
}
