/* minigzip.rs -- simulate gzip using the zlib compression library
 * Copyright (C) 1995-1998 Jean-loup Gailly.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/*
 * minigzip is a minimal implementation of the gzip utility. This is
 * only an example of using zlib and isn't meant to replace the
 * full-featured gzip. No attempt is made to deal with file systems
 * limiting names to 14 or 8+3 characters, etc... Error checking is
 * very limited. So use minigzip only for testing; use gzip for the
 * real thing. On MSDOS, use only on file names without extension
 * or in pipe mode.
 */

/* @(#) $Id$ */

use z::zlib::*;
use std::ffi::{CStr, CString, OsStr, OsString, c_char, c_int, c_uint};
use std::fs::{File, remove_file};
use std::io::{Read, Write, stdin, stdout};
use std::process::exit;
use std::sync::OnceLock;

/* The C runtime, which the library uses, translates the line ends of these streams by default. */
#[cfg(any(windows, target_os = "cygwin"))]
fn set_binary_mode(fd: c_int) {
    unsafe extern "C" {
        fn _setmode(fd: c_int, mode: c_int) -> c_int;
    }
    const O_BINARY: c_int = if cfg!(windows) { 0x8000 } else { 0x10000 };
    unsafe { _setmode(fd, O_BINARY) };
}
#[cfg(not(any(windows, target_os = "cygwin")))]
fn set_binary_mode(_fd: c_int) {}

const GZ_SUFFIX: &CStr = c".gz";
const SUFFIX_LEN: usize = GZ_SUFFIX.count_bytes();

const BUFLEN: usize = 4096;

static prog: OnceLock<String> = OnceLock::new();

/* ===========================================================================
 * Display error message and exit
 */
fn error(msg: &str) -> ! {
    eprintln!("{}: {}", prog.get().unwrap(), msg);
    exit(1);
}

fn perror(s: &str, err: std::io::Error) -> ! {
    eprintln!("{}: {}", s, err);
    exit(1);
}

unsafe fn gzerror_string(file: gzFile) -> String {
    let mut err: c_int = 0;
    CStr::from_ptr(gzerror(file, &mut err)).to_string_lossy().into_owned()
}

fn c_string(s: &OsStr) -> CString {
    CString::new(s.as_encoded_bytes()).unwrap()
}

/* ===========================================================================
 * Compress input to output then close both files.
 */
unsafe fn gz_compress(mut r#in: impl Read, out: gzFile) {
    let mut buf: [Byte; BUFLEN] = [0; BUFLEN];
    let mut len: usize;

    loop {
        len = match r#in.read(&mut buf) {
            Ok(len) => len,
            Err(err) => perror("fread", err),
        };
        if len == 0 {
            break;
        }

        if gzwrite(out, buf.as_mut_ptr() as voidp, len as c_uint) != len as c_int {
            error(&gzerror_string(out));
        }
    }
    drop(r#in);
    if gzclose(out) != Z_OK {
        error("failed gzclose");
    }
}

/* ===========================================================================
 * Uncompress input to output then close both files.
 */
unsafe fn gz_uncompress(r#in: gzFile, mut out: impl Write) {
    let mut buf: [Byte; BUFLEN] = [0; BUFLEN];
    let mut len: c_int;

    loop {
        len = gzread(r#in, buf.as_mut_ptr() as voidp, buf.len() as c_uint);
        if len < 0 {
            error(&gzerror_string(r#in));
        }
        if len == 0 {
            break;
        }

        if out.write_all(&buf[..len as usize]).is_err() {
            error("failed fwrite");
        }
    }
    if out.flush().is_err() {
        error("failed fclose");
    }

    if gzclose(r#in) != Z_OK {
        error("failed gzclose");
    }
}


/* ===========================================================================
 * Compress the given file: create a corresponding .gz file and remove the
 * original.
 */
unsafe fn file_compress(file: &OsStr) {
    let mut outfile: OsString = file.to_owned();
    outfile.push(GZ_SUFFIX.to_str().unwrap());

    let r#in = match File::open(file) {
        Ok(r#in) => r#in,
        Err(err) => perror(&file.to_string_lossy(), err),
    };
    let out: gzFile = gzopen(c_string(&outfile).as_ptr(), c"wb".as_ptr()); /* use "wb9" for maximal compression */
    if out.is_null() {
        eprintln!("{}: can't gzopen {}", prog.get().unwrap(), outfile.to_string_lossy());
        exit(1);
    }
    gz_compress(r#in, out);

    let _ = remove_file(file);
}


/* ===========================================================================
 * Uncompress the given file and remove the original.
 */
unsafe fn file_uncompress(file: &OsStr) {
    let infile: OsString;
    let outfile: OsString;
    let len = file.len();

    if len > SUFFIX_LEN && &file.as_encoded_bytes()[len - SUFFIX_LEN..] == GZ_SUFFIX.to_bytes() {
        infile = file.to_owned();
        outfile = OsString::from_encoded_bytes_unchecked(file.as_encoded_bytes()[..len - 3].to_vec());
    } else {
        outfile = file.to_owned();
        infile = {
            let mut buf = file.to_owned();
            buf.push(GZ_SUFFIX.to_str().unwrap());
            buf
        };
    }
    let r#in: gzFile = gzopen(c_string(&infile).as_ptr(), c"rb".as_ptr());
    if r#in.is_null() {
        eprintln!("{}: can't gzopen {}", prog.get().unwrap(), infile.to_string_lossy());
        exit(1);
    }
    let out = match File::create(&outfile) {
        Ok(out) => out,
        Err(err) => perror(&file.to_string_lossy(), err),
    };

    gz_uncompress(r#in, out);

    let _ = remove_file(infile);
}


/* ===========================================================================
 * Usage:  minigzip [-d] [-f] [-h] [-1 to -9] [files...]
 *   -d : decompress
 *   -f : compress with Z_FILTERED
 *   -h : compress with Z_HUFFMAN_ONLY
 *   -1 to -9 : compression level
 */

fn main() {
    let mut argv = std::env::args_os().peekable();
    let mut uncompr = false;
    let file: gzFile;
    let mut outmode = *b"wb6 \0";

    prog.set(argv.next().unwrap_or_default().to_string_lossy().into_owned()).unwrap();

    while let Some(arg) = argv.peek() {
        let arg = arg.as_encoded_bytes();
        if arg == b"-d" {
            uncompr = true;
        } else if arg == b"-f" {
            outmode[3] = b'f';
        } else if arg == b"-h" {
            outmode[3] = b'h';
        } else if arg.len() == 2 && arg[0] == b'-' && arg[1] >= b'1' && arg[1] <= b'9' {
            outmode[2] = arg[1];
        } else {
            break;
        }
        argv.next();
    }
    unsafe {
        if argv.peek().is_none() {
            set_binary_mode(0);
            set_binary_mode(1);
            if uncompr {
                file = gzdopen(0, c"rb".as_ptr());
                if file.is_null() {
                    error("can't gzdopen stdin");
                }
                gz_uncompress(file, stdout().lock());
            } else {
                file = gzdopen(1, outmode.as_ptr() as *const c_char);
                if file.is_null() {
                    error("can't gzdopen stdout");
                }
                gz_compress(stdin().lock(), file);
            }
        } else {
            for arg in argv {
                if uncompr {
                    file_uncompress(&arg);
                } else {
                    file_compress(&arg);
                }
            }
        }
    }
    exit(0);
}
