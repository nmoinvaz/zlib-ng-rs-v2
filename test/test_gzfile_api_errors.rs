/* test_gzfile_api_errors.rs - Verify that the gzFile API functions reject invalid parameters and report errors correctly */

use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::ptr::{null, null_mut};
use std::slice::from_raw_parts;
use std::fs::OpenOptions;
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::sync::Mutex;
use z::zlib::*;

/* Several tests use the same file, and the tests run at the same time. */
static files: Mutex<()> = Mutex::new(());

const O_RDONLY: c_int = 0;
const O_WRONLY: c_int = 1;
const O_RDWR: c_int = 2;
const SEEK_SET: c_int = 0;
const SEEK_CUR: c_int = 1;
const SEEK_END: c_int = 2;

unsafe extern "C" {
    fn remove(path: *const c_char) -> c_int;
    #[cfg_attr(windows, link_name = "_close")]
    fn close(fd: c_int) -> c_int;
    #[cfg_attr(windows, link_name = "_open")]
    fn open(path: *const c_char, oflag: c_int, ...) -> c_int;
    #[cfg_attr(windows, link_name = "_dup")]
    fn dup(fd: c_int) -> c_int;
    #[cfg_attr(windows, link_name = "_dup2")]
    fn dup2(fd: c_int, fd2: c_int) -> c_int;
    fn strstr(haystack: *const c_char, needle: *const c_char) -> *mut c_char;
}

const MIPS: bool = cfg!(any(target_arch = "mips", target_arch = "mips32r6", target_arch = "mips64", target_arch = "mips64r6"));
const SPARC: bool = cfg!(any(target_arch = "sparc", target_arch = "sparc64"));
const LINUX: bool = cfg!(any(target_os = "linux", target_os = "emscripten")) && !SPARC;
const O_CREAT: c_int = if cfg!(windows) || MIPS { 0x100 } else if LINUX { 0x40 } else { 0x200 };
const O_TRUNC: c_int = if cfg!(windows) || LINUX { 0x200 } else { 0x400 };
const O_BINARY: c_int = if cfg!(windows) { 0x8000 } else if cfg!(target_os = "cygwin") { 0x10000 } else { 0 };

/* ========================================================================== */
/* Helpers                                                                    */
/* ========================================================================== */

/* Write raw bytes to a file, bypassing the library under test.
 * The file is created with owner-only permissions. */
unsafe fn write_raw_file(path: *const c_char, data: *const u8, len: usize) -> bool {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(0o600);
    let Ok(mut file) = options.open(CStr::from_ptr(path).to_str().unwrap()) else {
        return false;
    };
    file.write_all(from_raw_parts(data, len)).is_ok()
}

/* Write data to a gzip file using the library itself. */
unsafe fn write_gzip_file(path: *const c_char, data: *const u8, len: usize) -> bool {
    let file: gzFile = gzopen(path, c"wb".as_ptr());
    if file.is_null() {
        return false;
    }
    let written: c_int = gzwrite(file, data as *const c_void, len as u32);
    let ret: c_int = gzclose(file);
    if written != len as c_int || ret != Z_OK {
        remove(path);
        return false;
    }
    true
}

/* ========================================================================== */
/* gzopen / gzdopen                                                           */
/* ========================================================================== */

/* gzopen() with a NULL path:
 * - the call is rejected without touching the file system. */
#[test]
fn open_null_path() {
    unsafe {
        assert!(gzopen(null(), c"rb".as_ptr()).is_null());
    }
}

/* gzopen() with a NULL mode string:
 * - the call is rejected before any file operation. */
#[test]
fn open_null_mode() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        assert!(gzopen(c"gzapi_err_none.gz".as_ptr(), null()).is_null());
    }
}

/* gzopen() with a mode that contains no "r", "w", or "a":
 * - "", "b" (binary only), and "f9" (strategy/level only) are all rejected. */
#[test]
fn open_mode_without_direction() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        assert!(gzopen(c"gzapi_err_none.gz".as_ptr(), c"".as_ptr()).is_null());
        assert!(gzopen(c"gzapi_err_none.gz".as_ptr(), c"b".as_ptr()).is_null());
        assert!(gzopen(c"gzapi_err_none.gz".as_ptr(), c"f9".as_ptr()).is_null());
    }
}

/* gzopen() with a mode requesting simultaneous read and write:
 * - "r+" and "w+" are rejected, as the state machine cannot do both;
 * - the file exists and is readable, so NULL can only come from the mode
 *   rejection itself rather than from open(2) failing. */
#[test]
fn open_plus_mode() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_raw_file(c"gzapi_err_plus.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let mut file: gzFile = gzopen(c"gzapi_err_plus.gz".as_ptr(), c"r+".as_ptr());
        assert!(file.is_null());
        if !file.is_null() {
            gzclose(file);
        }
        file = gzopen(c"gzapi_err_plus.gz".as_ptr(), c"w+".as_ptr());
        assert!(file.is_null());
        if !file.is_null() {
            gzclose(file);
        }
        remove(c"gzapi_err_plus.gz".as_ptr());
    }
}

/* gzopen() for reading a file that does not exist:
 * - open(2) fails and the call returns NULL. */
#[test]
fn open_missing_file() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        assert!(gzopen(c"gzapi_err/no/such/directory/file.gz".as_ptr(), c"rb".as_ptr()).is_null());
    }
}

/* gzopen() with a forced transparent read ("rT"):
 * - forcing direct mode on a read is rejected;
 * - the file exists and is readable, so NULL can only come from the mode
 *   rejection itself rather than from open(2) failing. */
#[test]
fn open_forced_transparent_read() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_raw_file(c"gzapi_err_rt.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_rt.gz".as_ptr(), c"rT".as_ptr());
        assert!(file.is_null());
        if !file.is_null() {
            gzclose(file);
        }
        remove(c"gzapi_err_rt.gz".as_ptr());
    }
}

/* gzopen() with a forced raw write ("wG"):
 * - forcing gzip-off on a write is rejected. */
#[test]
fn open_forced_direct_write() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        assert!(gzopen(c"gzapi_err_none.gz".as_ptr(), c"wG".as_ptr()).is_null());
    }
}

/* gzopen() with exclusive creation ("x") of a file that already exists:
 * - the open fails, and the existing contents are left intact. */
#[test]
fn open_exclusive_existing() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_raw_file(c"gzapi_err_excl.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        assert!(gzopen(c"gzapi_err_excl.gz".as_ptr(), c"wbx".as_ptr()).is_null());

        let file: gzFile = gzopen(c"gzapi_err_excl.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), 5);
        assert!(buf[..size_of_val(&data)] == data[..size_of_val(&data)]);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_excl.gz".as_ptr());
    }
}

/* gzdopen() with an invalid file descriptor:
 * - fd -1 is rejected without consulting the mode. */
#[test]
fn dopen_negative_fd() {
    unsafe {
        assert!(gzdopen(-1, c"rb".as_ptr()).is_null());
    }
}

/* gzdopen() with a negative file descriptor other than -1:
 * - -2 and -5 are rejected too, instead of creating a file named after the
 *   descriptor. */
#[test]
fn dopen_other_negative_fd() {
    unsafe {
        assert!(gzdopen(-2, c"wb".as_ptr()).is_null());
        assert!(gzdopen(-5, c"wb".as_ptr()).is_null());
        remove(c"<fd:-2>".as_ptr());
        remove(c"<fd:-5>".as_ptr());
    }
}

/* gzdopen() with a read-write mode on a valid descriptor:
 * - "+" is rejected even though the underlying fd is open. */
#[test]
fn dopen_plus_mode() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_raw_file(c"gzapi_err_dopen.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let fd: c_int = open(c"gzapi_err_dopen.gz".as_ptr(), O_RDWR);
        assert!(fd >= 0);
        let gz: gzFile = gzdopen(fd, c"r+b".as_ptr());
        assert!(gz.is_null());
        /* gzdopen() takes ownership of the fd on success; only close it via
           gzclose in that case, otherwise release it directly. */
        if !gz.is_null() {
            gzclose(gz);
        } else {
            close(fd);
        }
        remove(c"gzapi_err_dopen.gz".as_ptr());
    }
}

/* ========================================================================== */
/* gzclose / gzclose_r / gzclose_w                                            */
/* ========================================================================== */

/* gzclose() with a NULL descriptor:
 * - the call is rejected with Z_STREAM_ERROR. */
#[test]
fn close_null() {
    unsafe {
        assert_eq!(gzclose(null_mut()), Z_STREAM_ERROR);
    }
}

/* gzclose_r() and gzclose_w() with a NULL descriptor:
 * - both are rejected with Z_STREAM_ERROR. */
#[test]
fn close_rw_null() {
    unsafe {
        assert_eq!(gzclose_r(null_mut()), Z_STREAM_ERROR);
        assert_eq!(gzclose_w(null_mut()), Z_STREAM_ERROR);
    }
}

/* gzclose_r() on a write-mode descriptor:
 * - the call is rejected with Z_STREAM_ERROR;
 * - the state survives, so the regular gzclose() still finalizes and closes it. */
#[test]
fn close_r_on_write_file() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_close_rw.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_close_rw.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzclose_r(file), Z_STREAM_ERROR);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_close_rw.gz".as_ptr());
    }
}

/* gzclose_w() on a read-mode descriptor:
 * - the call is rejected with Z_STREAM_ERROR;
 * - the state survives, so the regular gzclose() still closes it. */
#[test]
fn close_w_on_read_file() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_close_rw.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_close_rw.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzclose_w(file), Z_STREAM_ERROR);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_close_rw.gz".as_ptr());
    }
}

/* ========================================================================== */
/* gztell / gzoffset / gzeof / gzerror / gzclearerr                           */
/* ========================================================================== */

/* gztell() with a NULL descriptor:
 * - the call is rejected with -1. */
#[test]
fn tell_null() {
    unsafe {
        assert_eq!(gztell(null_mut()), -1);
    }
}

/* gzoffset() with a NULL descriptor:
 * - the call is rejected with -1. */
#[test]
fn offset_null() {
    unsafe {
        assert_eq!(gzoffset(null_mut()), -1);
    }
}

/* gzeof() with a NULL descriptor:
 * - the call is rejected by returning 0 (no end-of-file state). */
#[test]
fn eof_null() {
    unsafe {
        assert_eq!(gzeof(null_mut()), 0);
    }
}

/* gzerror() with a NULL descriptor:
 * - the call returns NULL and leaves the caller's error code untouched. */
#[test]
fn error_null_file() {
    unsafe {
        let mut errnum: c_int = Z_OK;
        assert!(gzerror(null_mut(), &mut errnum).is_null());
        assert_eq!(errnum, Z_OK);
    }
}

/* gzerror() on a healthy descriptor with a NULL errnum:
 * - the call returns the (empty) message and does not write through NULL. */
#[test]
fn error_null_errnum() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_error.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_error.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(CStr::from_ptr(gzerror(file, null_mut())), c"");
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_error.gz".as_ptr());
    }
}

/* gzclearerr() with a NULL descriptor:
 * - the call is a no-op and does not crash. */
#[test]
fn clearerr_null() {
    unsafe {
        gzclearerr(null_mut());
    }
}

/* ========================================================================== */
/* gzrewind / gzseek                                                          */
/* ========================================================================== */

/* gzrewind() with a NULL descriptor:
 * - the call is rejected with -1. */
#[test]
fn rewind_null() {
    unsafe {
        assert_eq!(gzrewind(null_mut()), -1);
    }
}

/* gzrewind() on a write-mode descriptor:
 * - rewinding only makes sense while reading, so the call is rejected. */
#[test]
fn rewind_write_file() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_rewind.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_rewind.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzrewind(file), -1);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_rewind.gz".as_ptr());
    }
}

/* gzseek() with a NULL descriptor:
 * - the call is rejected with -1. */
#[test]
fn seek_null() {
    unsafe {
        assert_eq!(gzseek(null_mut(), 0, SEEK_SET), -1);
    }
}

/* gzseek() with an unsupported whence:
 * - SEEK_END is not supported by the gzip format and is rejected. */
#[test]
fn seek_invalid_whence() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_seek.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_seek.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzseek(file, 0, SEEK_END), -1);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_seek.gz".as_ptr());
    }
}

/* gzseek() backwards on a write-mode descriptor:
 * - gzip output cannot be rewritten in place, so back seeks are rejected. */
#[test]
fn seek_write_backward() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_seek.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_seek.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzseek(file, -1, SEEK_CUR), -1);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_seek.gz".as_ptr());
    }
}

/* gzseek() rejected for landing before the start of a write stream:
 * - the 100 byte zero fill requested by the first seek is still pending after
 *   the rejected seek, so gztell() keeps reporting 100. */
#[test]
fn seek_write_rejected_keeps_position() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let file: gzFile = gzopen(c"gzapi_err_seek.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzseek(file, 100, SEEK_SET), 100);
        assert_eq!(gztell(file), 100);
        assert_eq!(gzseek(file, -101, SEEK_CUR), -1);
        assert_eq!(gztell(file), 100);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_seek.gz".as_ptr());
    }
}

/* gzseek() past the end of a read stream, run by gzungetc(-1):
 * - the skip stops at the end of the 10 bytes, so gztell() reports 10 rather
 *   than the requested 100, and gzeof() is set, for gzip and plain files. */
#[test]
fn seek_read_past_end() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 10] = [b'0', b'1', b'2', b'3', b'4', b'5', b'6', b'7', b'8', b'9'];
        assert!(write_gzip_file(c"gzapi_err_seek.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));
        assert!(write_raw_file(c"gzapi_err_seek.txt".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let paths: [&CStr; 2] = [c"gzapi_err_seek.gz", c"gzapi_err_seek.txt"];
        for path in paths {
            let file: gzFile = gzopen(path.as_ptr(), c"rb".as_ptr());
            assert!(!file.is_null(), "{:?}", path);
            assert_eq!(gzseek(file, 100, SEEK_SET), 100, "{:?}", path);
            assert_eq!(gzungetc(-1, file), -1, "{:?}", path);
            assert_eq!(gztell(file), 10, "{:?}", path);
            assert_eq!(gzeof(file), 1, "{:?}", path);
            assert_eq!(gzclose(file), Z_OK, "{:?}", path);
            remove(path.as_ptr());
        }
    }
}

/* gzseek() to a position before the start of a read stream:
 * - after consuming all 5 bytes, seeking to -6 relative lands before byte 0
 *   and is rejected. */
#[test]
fn seek_read_before_start() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_seek.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_seek.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), 5);
        assert_eq!(gzseek(file, -6, SEEK_CUR), -1);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_seek.gz".as_ptr());
    }
}

/* ========================================================================== */
/* gzbuffer                                                                   */
/* ========================================================================== */

/* gzbuffer() with a NULL descriptor:
 * - the call is rejected with -1. */
#[test]
fn buffer_null() {
    unsafe {
        assert_eq!(gzbuffer(null_mut(), 8192), -1);
    }
}

/* gzbuffer() with a size below the minimum:
 * - sizes under 8 are clamped up to 8 and the call succeeds. */
#[test]
fn buffer_zero_size() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_buffer.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_buffer.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzbuffer(file, 0), 0);
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), 5);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_buffer.gz".as_ptr());
    }
}

/* gzbuffer() with a size above GZBUFSIZE_MAX:
 * - in native mode the request is rejected with -1 and Z_MEM_ERROR;
 * - in compat mode the size is silently clamped to GZBUFSIZE_MAX
 *   (1 GiB, per gzguts.h), so the call succeeds. */
#[test]
fn buffer_too_large() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_buffer.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_buffer.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        #[cfg(feature = "zlib_compat")]
        assert_eq!(gzbuffer(file, (1 << 30) + 1), 0);
        #[cfg(not(feature = "zlib_compat"))]
        assert_eq!(gzbuffer(file, (1 << 30) + 1), -1);
        #[cfg(not(feature = "zlib_compat"))]
        let mut errnum: c_int = Z_OK;
        #[cfg(not(feature = "zlib_compat"))]
        {
            gzerror(file, &mut errnum);
        }
        #[cfg(not(feature = "zlib_compat"))]
        assert_eq!(errnum, Z_MEM_ERROR);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_buffer.gz".as_ptr());
    }
}

/* gzbuffer() after the buffers have already been allocated:
 * - the size is fixed once any I/O has happened, so the call is rejected. */
#[test]
fn buffer_after_io() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_buffer.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_buffer.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), 5);
        assert_eq!(gzbuffer(file, 8192), -1);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_buffer.gz".as_ptr());
    }
}

/* ========================================================================== */
/* gzread / gzfread                                                           */
/* ========================================================================== */

/* A minimal gzip member for "hello" whose CRC32 trailer is deliberately
   wrong (0xDEADBEEF), so the checksum verification in inflate fails. */
unsafe fn write_corrupt_crc_file(path: *const c_char) -> bool {
    let bytes: [u8; 28] = [
        31, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, /* gzip header */
        0x01, 0x05, 0x00, 0xfa, 0xff, /* final stored block, len=5 */
        b'h', b'e', b'l', b'l', b'o', /* payload */
        0xde, 0xad, 0xbe, 0xef, /* wrong CRC32 */
        0x05, 0x00, 0x00, 0x00, /* ISIZE = 5 */
    ];
    write_raw_file(path, bytes.as_ptr(), size_of_val(&bytes))
}

/* A gzip member whose stored block claims 100 payload bytes but the file
   ends after 3 of them, so inflate runs out of input mid-block. */
unsafe fn write_truncated_file(path: *const c_char) -> bool {
    let bytes: [u8; 18] = [
        31, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, /* gzip header */
        0x00, /* stored block, not final */
        0x64, 0x00, /* LEN = 100 */
        0x9b, 0xff, /* NLEN = ~100 */
        b'a', b'b', b'c', /* only 3 of 100 bytes */
    ];
    write_raw_file(path, bytes.as_ptr(), size_of_val(&bytes))
}

/* gzread() with a NULL descriptor:
 * - the call is rejected with -1. */
#[test]
fn read_null() {
    unsafe {
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzread(null_mut(), buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), -1);
    }
}

/* gzread() on a write-mode descriptor:
 * - the call is rejected with -1. */
#[test]
fn read_write_file() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_read.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_read.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), -1);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_read.gz".as_ptr());
    }
}

/* gzread() with a length that does not fit in an int:
 * - the call is rejected with -1 and Z_STREAM_ERROR. */
#[test]
fn read_len_overflow() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_read.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_read.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, 0xFFFFFFFF), -1);
        let mut errnum: c_int = Z_OK;
        gzerror(file, &mut errnum);
        assert_eq!(errnum, Z_STREAM_ERROR);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_read.gz".as_ptr());
    }
}

/* gzread() with a NULL buffer and nonzero length:
 * - the call is rejected with -1 instead of writing through the NULL pointer;
 * - the descriptor remains usable for subsequent reads. */
#[test]
fn read_null_buf() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_read.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_read.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzread(file, null_mut(), 10), -1);
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), 5);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_read.gz".as_ptr());
    }
}

/* gzfread() with a zero item size:
 * - the call returns 0 without touching the descriptor. */
#[test]
fn fread_zero_size() {
    unsafe {
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzfread(buf.as_mut_ptr() as *mut c_void, 0, 1, null_mut()), 0);
    }
}

/* gzfread() with a NULL descriptor:
 * - the call returns 0. */
#[test]
fn fread_null_file() {
    unsafe {
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzfread(buf.as_mut_ptr() as *mut c_void, 1, 16, null_mut()), 0);
    }
}

/* gzfread() with size * nitems overflowing size_t:
 * - the call is rejected with 0 and Z_STREAM_ERROR. */
#[test]
fn fread_overflow() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_read.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_read.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzfread(buf.as_mut_ptr() as *mut c_void, usize::MAX / 2 + 1, 3, file), 0);
        let mut errnum: c_int = Z_OK;
        gzerror(file, &mut errnum);
        assert_eq!(errnum, Z_STREAM_ERROR);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_read.gz".as_ptr());
    }
}

/* gzread() on a file with a corrupted CRC32 trailer:
 * - the first read returns the 5 payload bytes decoded before the check;
 * - the error code is already Z_DATA_ERROR after that read;
 * - the error message names the file and reports the checksum mismatch,
 *   proving that validation reached the CRC trailer (a wrong NLEN would
 *   fail earlier with "invalid stored block lengths");
 * - the next read fails with -1. */
#[test]
fn read_corrupt_crc() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        assert!(write_corrupt_crc_file(c"gzapi_err_crc.gz".as_ptr()));

        let file: gzFile = gzopen(c"gzapi_err_crc.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), 5);
        assert!(&buf[..5] == from_raw_parts(c"hello".as_ptr() as *const u8, 5));
        let mut errnum: c_int = Z_OK;
        let msg: *const c_char = gzerror(file, &mut errnum);
        assert_eq!(errnum, Z_DATA_ERROR);
        assert!(!msg.is_null());
        assert!(!strstr(msg, c"gzapi_err_crc.gz".as_ptr()).is_null());
        assert!(!strstr(msg, c"incorrect data check".as_ptr()).is_null());
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), -1);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_crc.gz".as_ptr());
    }
}

/* gzread() on a stream truncated mid-block:
 * - the first read returns the 3 payload bytes that precede the truncation;
 * - the error code is Z_BUF_ERROR with an "unexpected end of file" message;
 * - further reads return 0 (end-of-file) while the error is retained;
 * - gzclearerr() resets the state to Z_OK and an empty message. */
#[test]
fn read_truncated_stream() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        assert!(write_truncated_file(c"gzapi_err_trunc.gz".as_ptr()));

        let file: gzFile = gzopen(c"gzapi_err_trunc.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), 3);
        assert_eq!(buf[0], b'a');
        assert_eq!(buf[1], b'b');
        assert_eq!(buf[2], b'c');
        let mut errnum: c_int = Z_OK;
        let mut msg: *const c_char = gzerror(file, &mut errnum);
        assert_eq!(errnum, Z_BUF_ERROR);
        assert!(!msg.is_null());
        assert!(!strstr(msg, c"unexpected end of file".as_ptr()).is_null());
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), 0);

        gzclearerr(file);
        msg = gzerror(file, &mut errnum);
        assert_eq!(errnum, Z_OK);
        assert_eq!(CStr::from_ptr(msg), c"");
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_trunc.gz".as_ptr());
    }
}

/* gzread() after a fatal error has been set:
 * - the read that hits the error still returns the data decoded before it;
 * - further reads are rejected with -1 without consuming input. */
#[test]
fn read_after_fatal_error() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        assert!(write_corrupt_crc_file(c"gzapi_err_crc.gz".as_ptr()));

        let file: gzFile = gzopen(c"gzapi_err_crc.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), 5);
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), -1);
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), -1);
        let mut errnum: c_int = Z_OK;
        gzerror(file, &mut errnum);
        assert_eq!(errnum, Z_DATA_ERROR);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_crc.gz".as_ptr());
    }
}

/* gzread() on an empty file:
 * - the read returns 0 with no error;
 * - gzeof() reports end-of-file. */
#[test]
fn read_empty_file() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let none: u8 = 0;
        assert!(write_raw_file(c"gzapi_err_empty.gz".as_ptr(), &none, 0));

        let file: gzFile = gzopen(c"gzapi_err_empty.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), 0);
        let mut errnum: c_int = Z_OK;
        gzerror(file, &mut errnum);
        assert_eq!(errnum, Z_OK);
        assert_eq!(gzeof(file), 1);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_empty.gz".as_ptr());
    }
}

/* ========================================================================== */
/* gzgetc / gzungetc                                                          */
/* ========================================================================== */

/* gzgetc_() (the compat-mode entry point to the checked gzgetc()
 * implementation) with a NULL descriptor:
 * - the call is rejected with -1.
 * The plain gzgetc() entry point is a speed macro that does not check for a
 * NULL descriptor (by design, matching upstream zlib), so the NULL case can
 * only be exercised through gzgetc_(). */
#[cfg(feature = "zlib_compat")]
#[test]
fn getc_null() {
    unsafe {
        assert_eq!(gzgetc_(null_mut()), -1);
    }
}

/* gzgetc() on a write-mode descriptor:
 * - the call is rejected with -1. */
#[test]
fn getc_write_file() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_getc.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_getc.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzgetc(file), -1);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_getc.gz".as_ptr());
    }
}

/* gzgetc() at end-of-file:
 * - the call returns -1;
 * - no error is recorded and gzeof() reports end-of-file. */
#[test]
fn getc_eof() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_getc.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_getc.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), 5);
        assert_eq!(gzgetc(file), -1);
        let mut errnum: c_int = Z_OK;
        gzerror(file, &mut errnum);
        assert_eq!(errnum, Z_OK);
        assert_eq!(gzeof(file), 1);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_getc.gz".as_ptr());
    }
}

/* gzungetc() with a NULL descriptor:
 * - the call is rejected with -1. */
#[test]
fn ungetc_null_file() {
    unsafe {
        assert_eq!(gzungetc(0, null_mut()), -1);
    }
}

/* gzungetc() with a negative character:
 * - EOF cannot be pushed back and the call is rejected with -1. */
#[test]
fn ungetc_negative_c() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_ungetc.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_ungetc.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzungetc(-1, file), -1);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_ungetc.gz".as_ptr());
    }
}

/* gzungetc() on a write-mode descriptor:
 * - the call is rejected with -1. */
#[test]
fn ungetc_write_file() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_ungetc.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_ungetc.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzungetc(0, file), -1);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_ungetc.gz".as_ptr());
    }
}

/* gzungetc() past the push-back buffer capacity:
 * - with an 8-byte buffer (via gzbuffer) the output buffer holds 16 pushed
 *   characters, so the first 16 pushes succeed and the 17th is rejected;
 * - the rejection records Z_DATA_ERROR. */
#[test]
fn ungetc_overflow() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_ungetc.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_ungetc.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzbuffer(file, 8), 0);

        for i in 0..16 {
            assert_eq!(gzungetc(0x41 + i, file), 0x41 + i);
        }
        assert_eq!(gzungetc(0xff, file), -1);
        let mut errnum: c_int = Z_OK;
        let msg: *const c_char = gzerror(file, &mut errnum);
        assert_eq!(errnum, Z_DATA_ERROR);
        assert!(!msg.is_null());
        assert!(!strstr(msg, c"out of room to push characters".as_ptr()).is_null());
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_ungetc.gz".as_ptr());
    }
}

/* ========================================================================== */
/* gzgets / gzdirect                                                          */
/* ========================================================================== */

/* gzgets() with a NULL descriptor:
 * - the call returns NULL. */
#[test]
fn gets_null_file() {
    unsafe {
        let mut buf: [c_char; 16] = [0; 16];
        assert!(gzgets(null_mut(), buf.as_mut_ptr(), size_of_val(&buf) as c_int).is_null());
    }
}

/* gzgets() with a NULL destination buffer:
 * - the call returns NULL. */
#[test]
fn gets_null_buf() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_gets.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_gets.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert!(gzgets(file, null_mut(), 16).is_null());
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_gets.gz".as_ptr());
    }
}

/* gzgets() with a length below 1:
 * - the call returns NULL. */
#[test]
fn gets_zero_len() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_gets.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_gets.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [c_char; 16] = [0; 16];
        assert!(gzgets(file, buf.as_mut_ptr(), 0).is_null());
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_gets.gz".as_ptr());
    }
}

/* gzgets() with a length of 1:
 * - there is only room for the terminating zero, so the call returns an empty
 *   string and reads nothing. */
#[test]
fn gets_one_len() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_gets.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_gets.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [c_char; 16] = [b'x' as c_char, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(gzgets(file, buf.as_mut_ptr(), 1), buf.as_mut_ptr());
        assert_eq!(buf[0], b'\0' as c_char);
        assert_eq!(gzgetc(file), b'h' as c_int);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_gets.gz".as_ptr());
    }
}

/* gzgets() on a write-mode descriptor:
 * - the call returns NULL. */
#[test]
fn gets_write_file() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_gets.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_gets.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [c_char; 16] = [0; 16];
        assert!(gzgets(file, buf.as_mut_ptr(), size_of_val(&buf) as c_int).is_null());
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_gets.gz".as_ptr());
    }
}

/* gzgets() at end-of-file with nothing buffered:
 * - the call returns NULL and records no error. */
#[test]
fn gets_eof() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_gets.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_gets.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [u8; 16] = [0; 16];
        assert_eq!(gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32), 5);
        let mut line: [c_char; 16] = [0; 16];
        assert!(gzgets(file, line.as_mut_ptr(), size_of_val(&line) as c_int).is_null());
        let mut errnum: c_int = Z_OK;
        gzerror(file, &mut errnum);
        assert_eq!(errnum, Z_OK);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_gets.gz".as_ptr());
    }
}

/* gzdirect() with a NULL descriptor:
 * - the call returns 0. */
#[test]
fn direct_null() {
    unsafe {
        assert_eq!(gzdirect(null_mut()), 0);
    }
}

/* gzdirect() on transparent and gzip inputs:
 * - a plain (non-gzip) file is read transparently and reports 1;
 * - a gzip file is decompressed and reports 0. */
#[test]
fn direct_modes() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_raw_file(c"gzapi_err_direct_plain.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));
        assert!(write_gzip_file(c"gzapi_err_direct_gz.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let plain: gzFile = gzopen(c"gzapi_err_direct_plain.gz".as_ptr(), c"rb".as_ptr());
        assert!(!plain.is_null());
        assert_eq!(gzdirect(plain), 1);
        assert_eq!(gzclose(plain), Z_OK);

        let gzip: gzFile = gzopen(c"gzapi_err_direct_gz.gz".as_ptr(), c"rb".as_ptr());
        assert!(!gzip.is_null());
        assert_eq!(gzdirect(gzip), 0);
        assert_eq!(gzclose(gzip), Z_OK);
        remove(c"gzapi_err_direct_plain.gz".as_ptr());
        remove(c"gzapi_err_direct_gz.gz".as_ptr());
    }
}

/* gzdirect() after a deferred seek on a plain file:
 * - gzdirect() reads the start of the file to detect its type and must apply
 *   the pending 5-byte skip to what it read, so the next byte is '5'. */
#[test]
fn direct_pending_seek() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 20] = [b'0', b'1', b'2', b'3', b'4', b'5', b'6', b'7', b'8', b'9',
            b'a', b'b', b'c', b'd', b'e', b'f', b'g', b'h', b'i', b'j'];
        assert!(write_raw_file(c"gzapi_err_direct_plain.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_direct_plain.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzseek(file, 5, SEEK_CUR), 5);
        assert_eq!(gzdirect(file), 1);
        assert_eq!(gzgetc(file), b'5' as c_int);
        assert_eq!(gztell(file), 6);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_direct_plain.gz".as_ptr());
    }
}

/* ========================================================================== */
/* gzwrite / gzfwrite                                                         */
/* ========================================================================== */

/* gzwrite() with a NULL descriptor:
 * - the call returns 0. */
#[test]
fn write_null() {
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert_eq!(gzwrite(null_mut(), data.as_ptr() as *const c_void, size_of_val(&data) as u32), 0);
    }
}

/* gzwrite() on a read-mode descriptor:
 * - the call returns 0. */
#[test]
fn write_read_file() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_write.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_write.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzwrite(file, data.as_ptr() as *const c_void, size_of_val(&data) as u32), 0);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_write.gz".as_ptr());
    }
}

/* gzwrite() with a length that does not fit in an int:
 * - the call returns 0 and records Z_DATA_ERROR. */
#[test]
fn write_len_overflow() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_write.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_write.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzwrite(file, data.as_ptr() as *const c_void, 0xFFFFFFFF), 0);
        let mut errnum: c_int = Z_OK;
        gzerror(file, &mut errnum);
        assert_eq!(errnum, Z_DATA_ERROR);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_write.gz".as_ptr());
    }
}

/* gzwrite() with a NULL buffer and nonzero length:
 * - the call is rejected with 0 instead of reading through the NULL pointer;
 * - a NULL buffer with zero length is accepted (nothing is read from it);
 * - the descriptor remains usable for subsequent writes. */
#[test]
fn write_null_buf() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_write.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_write.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzwrite(file, null(), 10), 0);
        assert_eq!(gzwrite(file, null(), 0), 0);
        assert_eq!(gzwrite(file, data.as_ptr() as *const c_void, size_of_val(&data) as c_uint), 5);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_write.gz".as_ptr());
    }
}

/* gzfwrite() with a zero item size:
 * - the call returns 0 without touching the descriptor;
 * - on a valid write stream the guard still applies: the call returns 0
 *   and the stream position is unchanged (without the guard this would
 *   divide by zero). */
#[test]
fn fwrite_zero_size() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert_eq!(gzfwrite(data.as_ptr() as *const c_void, 0, 1, null_mut()), 0);

        let file: gzFile = gzopen(c"gzapi_err_fwrite_zero.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gztell(file), 0);
        assert_eq!(gzfwrite(data.as_ptr() as *const c_void, 0, 1, file), 0);
        assert_eq!(gztell(file), 0);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_fwrite_zero.gz".as_ptr());
    }
}

/* gzfwrite() with a NULL descriptor:
 * - the call returns 0. */
#[test]
fn fwrite_null_file() {
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert_eq!(gzfwrite(data.as_ptr() as *const c_void, 1, 5, null_mut()), 0);
    }
}

/* gzfwrite() with size * nitems overflowing size_t:
 * - the call is rejected with 0 and Z_STREAM_ERROR. */
#[test]
fn fwrite_overflow() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_write.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_write.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzfwrite(data.as_ptr() as *const c_void, usize::MAX / 2 + 1, 3, file), 0);
        let mut errnum: c_int = Z_OK;
        gzerror(file, &mut errnum);
        assert_eq!(errnum, Z_STREAM_ERROR);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_write.gz".as_ptr());
    }
}

/* ========================================================================== */
/* gzputc / gzputs                                                            */
/* ========================================================================== */

/* gzputc() with a NULL descriptor:
 * - the call is rejected with -1. */
#[test]
fn putc_null() {
    unsafe {
        assert_eq!(gzputc(null_mut(), b'a' as c_int), -1);
    }
}

/* gzputc() on a read-mode descriptor:
 * - the call is rejected with -1. */
#[test]
fn putc_read_file() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_putc.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_putc.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzputc(file, b'a' as c_int), -1);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_putc.gz".as_ptr());
    }
}

/* gzputs() with a NULL descriptor:
 * - the call is rejected with -1. */
#[test]
fn puts_null_file() {
    unsafe {
        assert_eq!(gzputs(null_mut(), c"hello".as_ptr()), -1);
    }
}

/* gzputs() on a read-mode descriptor:
 * - the call is rejected with -1 before the string is examined. */
#[test]
fn puts_read_file() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_puts.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_puts.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzputs(file, c"hello".as_ptr()), -1);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_puts.gz".as_ptr());
    }
}

/* gzputs() with a NULL string:
 * - the call is rejected with -1 instead of passing NULL to strlen();
 * - the descriptor remains usable for subsequent writes. */
#[test]
fn puts_null_string() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_puts.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_puts.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzputs(file, null()), -1);
        assert_eq!(gzputs(file, c"hello".as_ptr()), 5);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_puts.gz".as_ptr());
    }
}

/* ========================================================================== */
/* gzprintf                                                                   */
/* ========================================================================== */

/* gzprintf() with a NULL descriptor:
 * - the call is rejected with Z_STREAM_ERROR. */
#[test]
fn printf_null_file() {
    unsafe {
        assert_eq!(gzprintf(null_mut(), c"hello %d".as_ptr(), 42), Z_STREAM_ERROR);
    }
}

/* gzprintf() on a read-mode descriptor:
 * - the call is rejected with Z_STREAM_ERROR. */
#[test]
fn printf_read_file() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_printf.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_printf.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzprintf(file, c"hello %d".as_ptr(), 42), Z_STREAM_ERROR);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_printf.gz".as_ptr());
    }
}

/* gzprintf() with a NULL format string:
 * - the call is rejected with Z_STREAM_ERROR instead of passing the NULL
 *   format to vsnprintf();
 * - the descriptor remains usable for subsequent writes. */
#[test]
fn printf_null_format() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_printf.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_printf.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzprintf(file, null()), Z_STREAM_ERROR);
        assert_eq!(gzputs(file, c"hello".as_ptr()), 5);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_printf.gz".as_ptr());
    }
}

/* gzprintf() with output that does not fit in the buffer:
 * - with an 8-byte buffer (via gzbuffer) a 20-character result is refused;
 * - the call returns 0 and records no error, leaving the stream usable. */
#[test]
fn printf_output_too_large() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        assert!(write_gzip_file(c"gzapi_err_printf.gz".as_ptr(), c"x".as_ptr() as *const u8, 1));

        let file: gzFile = gzopen(c"gzapi_err_printf.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzbuffer(file, 8), 0);
        assert_eq!(gzprintf(file, c"%.*s".as_ptr(), 20, c"aaaaaaaaaaaaaaaaaaaa".as_ptr()), 0);
        let mut errnum: c_int = Z_OK;
        gzerror(file, &mut errnum);
        assert_eq!(errnum, Z_OK);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_printf.gz".as_ptr());
    }
}

/* gzprintf() after failed writes, each followed by gzclearerr():
 * - a failed write can leave unconsumed input in the second half of the input buffer;
 * - later calls must not format past that buffer into compressed output not yet written,
 *   so the file reads back without a CRC error. */
#[test]
fn printf_after_failed_write() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let out: c_int = open(c"gzapi_err_printf.gz".as_ptr(), O_WRONLY | O_CREAT | O_TRUNC | O_BINARY, 0o600);
        assert!(out >= 0);
        let bad: c_int = open(c"gzapi_err_printf.gz".as_ptr(), O_RDONLY | O_BINARY); /* writes to it fail */
        assert!(bad >= 0);
        let fd: c_int = dup(out);
        assert!(fd >= 0);
        let mut file: gzFile = gzdopen(fd, c"wb0".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzbuffer(file, 131072), 0); /* a 64 KB half would fit in level 0's window */

        assert_eq!(gzprintf(file, c"%*s".as_ptr(), 65536, c"".as_ptr()), 65536);
        assert_eq!(gzflush(file, Z_SYNC_FLUSH), Z_OK); /* leaves the output buffer half full */
        assert!(dup2(bad, fd) >= 0);
        let mut failed: c_int = 0;
        for _ in 0..3 {
            if gzprintf(file, c"%*s".as_ptr(), 78643, c"".as_ptr()) < 0 {
                failed += 1;
            }
            gzclearerr(file);
        }
        assert!(failed > 0);
        assert!(dup2(out, fd) >= 0);
        assert_eq!(gzprintf(file, c"x".as_ptr()), 1);
        assert_eq!(gzclose(file), Z_OK);
        close(bad);
        close(out);

        file = gzopen(c"gzapi_err_printf.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        let mut buf: [c_char; 4096] = [0; 4096];
        let mut last: c_char = 0;
        let mut len: c_int;
        loop {
            len = gzread(file, buf.as_mut_ptr() as *mut c_void, size_of_val(&buf) as u32);
            if len <= 0 {
                break;
            }
            last = buf[(len - 1) as usize];
        }
        assert_eq!(len, 0);
        assert_eq!(last, b'x' as c_char);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_printf.gz".as_ptr());
    }
}

/* ========================================================================== */
/* gzflush / gzsetparams                                                      */
/* ========================================================================== */

/* gzflush() with a NULL descriptor:
 * - the call is rejected with Z_STREAM_ERROR. */
#[test]
fn flush_null() {
    unsafe {
        assert_eq!(gzflush(null_mut(), Z_FINISH), Z_STREAM_ERROR);
    }
}

/* gzflush() on a read-mode descriptor:
 * - the call is rejected with Z_STREAM_ERROR. */
#[test]
fn flush_read_file() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_flush.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_flush.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzflush(file, Z_FINISH), Z_STREAM_ERROR);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_flush.gz".as_ptr());
    }
}

/* gzflush() with an out-of-range flush value:
 * - values below 0 and above Z_FINISH are rejected with Z_STREAM_ERROR. */
#[test]
fn flush_invalid_value() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        assert!(write_gzip_file(c"gzapi_err_flush.gz".as_ptr(), c"x".as_ptr() as *const u8, 1));

        let file: gzFile = gzopen(c"gzapi_err_flush.gz".as_ptr(), c"wb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzflush(file, -1), Z_STREAM_ERROR);
        assert_eq!(gzflush(file, Z_FINISH + 1), Z_STREAM_ERROR);
        let mut errnum: c_int = Z_OK;
        gzerror(file, &mut errnum);
        assert_eq!(errnum, Z_OK);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_flush.gz".as_ptr());
    }
}

/* gzsetparams() with a NULL descriptor:
 * - the call is rejected with Z_STREAM_ERROR. */
#[test]
fn setparams_null() {
    unsafe {
        assert_eq!(gzsetparams(null_mut(), Z_BEST_COMPRESSION, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
    }
}

/* gzsetparams() on a read-mode descriptor:
 * - the call is rejected with Z_STREAM_ERROR. */
#[test]
fn setparams_read_file() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let data: [u8; 5] = [b'h', b'e', b'l', b'l', b'o'];
        assert!(write_gzip_file(c"gzapi_err_setparams.gz".as_ptr(), data.as_ptr(), size_of_val(&data)));

        let file: gzFile = gzopen(c"gzapi_err_setparams.gz".as_ptr(), c"rb".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzsetparams(file, Z_BEST_COMPRESSION, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_setparams.gz".as_ptr());
    }
}

/* gzsetparams() on a transparent ("wT") write descriptor:
 * - there is no deflate state to retune, so the call is rejected. */
#[test]
fn setparams_direct_write() {
    let _guard = files.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        assert!(write_gzip_file(c"gzapi_err_setparams.gz".as_ptr(), c"x".as_ptr() as *const u8, 1));

        let file: gzFile = gzopen(c"gzapi_err_setparams.gz".as_ptr(), c"wT".as_ptr());
        assert!(!file.is_null());
        assert_eq!(gzsetparams(file, Z_BEST_COMPRESSION, Z_DEFAULT_STRATEGY), Z_STREAM_ERROR);
        let mut errnum: c_int = Z_OK;
        gzerror(file, &mut errnum);
        assert_eq!(errnum, Z_OK);
        assert_eq!(gzclose(file), Z_OK);
        remove(c"gzapi_err_setparams.gz".as_ptr());
    }
}
