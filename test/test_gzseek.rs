/* test_gzseek.rs - Test seeking of .gz files */

#[cfg(not(feature = "no_gzcompress"))]
use std::ffi::{CStr, c_int, c_void};
#[cfg(not(feature = "no_gzcompress"))]
use std::ptr::copy_nonoverlapping;
use z::zconf::{SEEK_CUR, SEEK_SET};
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

/* gzseek() and gztell() with the widest offset type of this build */
#[cfg(not(all(feature = "zlib_compat", not(any(target_os = "linux", target_os = "android")))))]
type seek_off_t = z::zconf::z_off64_t;
#[cfg(all(feature = "zlib_compat", not(any(target_os = "linux", target_os = "android"))))]
type seek_off_t = z::zconf::z_off_t;
#[cfg(not(all(feature = "zlib_compat", any(target_os = "linux", target_os = "android"))))]
use z::zlib::{gzseek as SEEK_GZSEEK, gztell as SEEK_GZTELL};
#[cfg(all(feature = "zlib_compat", any(target_os = "linux", target_os = "android")))]
use z::zlib::{gzseek64 as SEEK_GZSEEK, gztell64 as SEEK_GZTELL};
const SEEK_OFF_MAX: seek_off_t = (((1u64 << (size_of::<seek_off_t>() * 8 - 2)) - 1) * 2 + 1) as seek_off_t;

fn seek_uses_off64() -> bool {
    size_of::<seek_off_t>() == size_of::<z::zconf::z_off64_t>()
}

fn seek_write_raw(path: &str, data: &str) {
    std::fs::write(path, data).unwrap();
}

#[test]
fn gzip_seek_offset_overflow() {
    if !seek_uses_off64() {
        eprintln!("z_off_t is narrower than z_off64_t");
        return;
    }

    unsafe {
        let off_max: seek_off_t = SEEK_OFF_MAX;
        let off_min: seek_off_t = -off_max - 1;

        seek_write_raw("seek_ovf.txt", "abcdef");
        let file: gzFile = gzopen(c"seek_ovf.txt".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(SEEK_GZSEEK(file, off_min, SEEK_SET), -1);
        assert_eq!(SEEK_GZSEEK(file, off_max, SEEK_SET), off_max);
        assert_eq!(SEEK_GZSEEK(file, 1, SEEK_CUR), -1);
        assert_eq!(SEEK_GZTELL(file), off_max);
        assert_eq!(gzclose(file), Z_OK);
        let _ = std::fs::remove_file("seek_ovf.txt");

        #[cfg(not(feature = "no_gzcompress"))]
        {
            let file: gzFile = gzopen(c"seek_ovf.gz".as_ptr(), c"wb".as_ptr());
            assert!(!file.is_null());
            assert_eq!(SEEK_GZSEEK(file, 1, SEEK_SET), 1);
            assert_eq!(SEEK_GZSEEK(file, off_max, SEEK_CUR), -1);
            assert_eq!(SEEK_GZSEEK(file, off_min, SEEK_CUR), -1);
            assert_eq!(SEEK_GZTELL(file), 1);
            assert_eq!(gzclose(file), Z_OK);
            let _ = std::fs::remove_file("seek_ovf.gz");
        }
    }
}

#[test]
fn gzip_seek_failure_keeps_position() {
    #[cfg(feature = "no_gzcompress")]
    {
        eprintln!("NO_GZCOMPRESS -- gz* functions cannot compress");
    }
    #[cfg(not(feature = "no_gzcompress"))]
    unsafe {
        let mut data: [u8; 1000] = [0; 1000];
        for i in 0..1000 {
            data[i] = b'a' + (i % 26) as u8;
        }

        /* a failed seek keeps the pending skip of a writer */
        let mut file: gzFile = gzopen(c"seek_fail.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzwrite(file, data.as_ptr() as *const c_void, 1), 1);
        assert_eq!(SEEK_GZSEEK(file, 100, SEEK_CUR), 101);
        assert_eq!(SEEK_GZSEEK(file, -200, SEEK_CUR), -1);
        assert_eq!(SEEK_GZTELL(file), 101);
        assert_eq!(gzwrite(file, data.as_ptr() as *const c_void, 1000), 1000);
        assert_eq!(gzclose(file), Z_OK);

        /* and of a reader */
        file = gzopen(c"seek_fail.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(SEEK_GZSEEK(file, 100, SEEK_SET), 100);
        assert_eq!(SEEK_GZSEEK(file, -200, SEEK_CUR), -1);
        assert_eq!(SEEK_GZTELL(file), 100);
        assert_eq!(gzgetc(file), 0);
        assert_eq!(SEEK_GZSEEK(file, 1, SEEK_SET), 1);
        assert_eq!(gzgetc(file), 0);
        assert_eq!(SEEK_GZSEEK(file, 101, SEEK_SET), 101);
        assert_eq!(gzgetc(file), b'a' as c_int);

        /* a seek before the start after gzungetc() at the start keeps the pushback */
        assert_eq!(gzrewind(file), 0);
        assert_eq!(gzungetc(b'x' as c_int, file), b'x' as c_int);
        assert_eq!(gzungetc(b'y' as c_int, file), b'y' as c_int);
        assert_eq!(SEEK_GZSEEK(file, -1, SEEK_SET), -1);
        assert_eq!(SEEK_GZTELL(file), -2);
        assert_eq!(gzgetc(file), b'y' as c_int);
        assert_eq!(gzgetc(file), b'x' as c_int);
        assert_eq!(gzclose(file), Z_OK);
        let _ = std::fs::remove_file("seek_fail.gz");
    }
}

#[test]
fn gzip_seek_from_negative_position() {
    unsafe {
        let off_max: seek_off_t = SEEK_OFF_MAX;

        /* transparent read: one byte read, two pushed back (position -1) */
        seek_write_raw("seek_neg.txt", "ab");
        let file: gzFile = gzopen(c"seek_neg.txt".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzgetc(file), b'a' as i32);
        assert_eq!(gzungetc(b'a' as i32, file), b'a' as i32);
        assert_eq!(gzungetc(b'x' as i32, file), b'x' as i32);
        assert_eq!(SEEK_GZTELL(file), -1);
        if seek_uses_off64() {
            assert_eq!(SEEK_GZSEEK(file, off_max, SEEK_SET), -1);
        }
        assert_eq!(SEEK_GZSEEK(file, 0, SEEK_CUR), -1);
        assert_eq!(SEEK_GZTELL(file), -1);
        assert_eq!(SEEK_GZSEEK(file, 2, SEEK_CUR), 1);
        assert_eq!(gzgetc(file), b'b' as i32);
        assert_eq!(gzclose(file), Z_OK);
        let _ = std::fs::remove_file("seek_neg.txt");

        #[cfg(not(feature = "no_gzcompress"))]
        {
            /* gzip read: one byte pushed back at the start (position -1) */
            let mut file: gzFile = gzopen(c"seek_neg.gz".as_ptr(), c"wb".as_ptr());
            assert!(!file.is_null());
            assert_eq!(gzwrite(file, b"ab".as_ptr() as *const c_void, 2), 2);
            assert_eq!(gzclose(file), Z_OK);

            file = gzopen(c"seek_neg.gz".as_ptr(), c"rb".as_ptr());
            assert!(!file.is_null());
            assert_eq!(gzungetc(b'x' as i32, file), b'x' as i32);
            if seek_uses_off64() {
                assert_eq!(SEEK_GZSEEK(file, off_max, SEEK_SET), -1);
            }
            assert_eq!(SEEK_GZTELL(file), -1);
            assert_eq!(SEEK_GZSEEK(file, 1, SEEK_CUR), 0);
            assert_eq!(gzgetc(file), b'a' as i32);
            assert_eq!(gzclose(file), Z_OK);
            let _ = std::fs::remove_file("seek_neg.gz");
        }
    }
}
