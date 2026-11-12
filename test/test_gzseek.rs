/* test_gzseek.rs - Test seeking of .gz files */

#[cfg(not(feature = "no_gzcompress"))]
use std::ffi::{CStr, c_int, c_void};
#[cfg(not(feature = "no_gzcompress"))]
use std::ptr::copy_nonoverlapping;
#[cfg(not(feature = "no_gzcompress"))]
use z::zconf::SEEK_SET;
#[cfg(not(feature = "no_gzcompress"))]
use z::zlib::*;

#[cfg(not(feature = "no_gzcompress"))]
unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

#[cfg(not(feature = "no_gzcompress"))]
const TESTFILE: &CStr = c"seek.gz";
#[cfg(not(feature = "no_gzcompress"))]
const MARK: &[u8; 12] = b"SECRETSECRET"; /* 12 bytes */

#[test]
fn gzip_seek() {
    #[cfg(feature = "no_gzcompress")]
    {
        eprintln!("NO_GZCOMPRESS -- gz* functions cannot compress");
    }
    #[cfg(not(feature = "no_gzcompress"))]
    unsafe {
        let mut buffer: [u8; 6000] = [0; 6000];
        let mut file: gzFile;
        let pos: i64;

        let p = malloc(size_of::<*mut c_void>() * 40) as *mut *mut c_void;
        assert!(!p.is_null());
        for i in 0..40 {
            *p.add(i) = malloc(8192);
            if (*p.add(i)).is_null() {
                continue;
            }
            let mut o: usize = 0;
            while o + 12 <= 8192 {
                copy_nonoverlapping(MARK.as_ptr(), (*p.add(i) as *mut u8).add(o), 12);
                o += 12;
            }
        }
        for i in 0..40 {
            free(*p.add(i));
        }
        free(p as *mut c_void);

        /* Write gz file with zeroes */
        file = gzopen(TESTFILE.as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        gzbuffer(file, 8192);
        pos = gzseek(file, 6000, SEEK_SET) as i64;
        assert_eq!(pos, 6000);
        gzclose(file);

        /* Open gz file we previously wrote */
        file = gzopen(TESTFILE.as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());

        let (mut total, mut nonzero): (usize, usize) = (0, 0);
        let mut hits: c_int = 0;
        let mut n: c_int;
        loop {
            n = gzread(file, buffer.as_mut_ptr() as *mut c_void, size_of_val(&buffer) as u32);
            if n <= 0 {
                break;
            }
            total += n as usize;
            for i in 0..n as usize {
                if buffer[i] != 0 {
                    nonzero += 1;
                }
            }
            let mut i: usize = 0;
            while i + 12 <= n as usize {
                if &buffer[i..i + 12] == MARK {
                    hits += 1;
                }
                i += 1;
            }
        }
        assert_eq!(nonzero, 0);
        assert_eq!(hits, 0);
        assert_eq!(total, 6000);

        gzclose(file);
    }
}
