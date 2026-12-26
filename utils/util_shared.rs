/* util_shared.rs -- Portability macros shared by the command-line utilities
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#![allow(dead_code)]

use std::ffi::{OsStr, OsString, c_int};

pub const STDIN: c_int = 0;
pub const STDOUT: c_int = 1;

/* The C runtime, which the library uses, translates the line ends of these streams by default. */
#[cfg(any(windows, target_os = "cygwin"))]
pub fn set_binary_mode(fd: c_int) {
    unsafe extern "C" {
        #[cfg_attr(windows, link_name = "_setmode")]
        fn setmode(fd: c_int, mode: c_int) -> c_int;
    }
    const O_BINARY: c_int = if cfg!(windows) { 0x8000 } else { 0x10000 };
    unsafe { setmode(fd, O_BINARY) };
}
#[cfg(not(any(windows, target_os = "cygwin")))]
pub fn set_binary_mode(_fd: c_int) {}

/* Default read/write i/o buffer size based on GZBUFSIZE */
/* CVE2018-* checks fail if buffer is not at least 48K */
pub const GZBUFSIZE: i32 = 131072;

pub const MAXPATHLEN: usize = if cfg!(windows) { 260 } else if cfg!(any(target_os = "linux", target_os = "android")) { 4096 } else { 1024 };

/* ===========================================================================
 * Sanitize file path or return None on error
 */
pub fn sanitize_path(r#in: &OsStr) -> Option<OsString> {
    if r#in.len() > MAXPATHLEN {
        return None;
    }
    #[cfg(windows)]
    return std::path::absolute(r#in).ok().map(|path| path.into_os_string());
    #[cfg(not(windows))]
    return std::fs::canonicalize(r#in).ok().map(|path| path.into_os_string());
}
