/* minigzip.rs -- simulate gzip using the zlib compression library
 * Copyright (C) 1995-2006, 2010, 2011, 2016 Jean-loup Gailly
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/*
 * minigzip is a minimal implementation of the gzip utility. This is
 * only an example of using zlib and isn't meant to replace the
 * full-featured gzip. No attempt is made to deal with file systems
 * limiting names to 14 or 8+3 characters, etc... Error checking is
 * very limited. So use minigzip only for testing; use gzip for the
 * real thing.
 */

use util_shared::{GZBUFSIZE, MAXPATHLEN, STDIN, STDOUT, sanitize_path, set_binary_mode};
use z::zlib::*;
use std::ffi::{CStr, CString, OsStr, OsString, c_char, c_int, c_uchar, c_uint};
use std::fs::{File, remove_file};
use std::io::{Write, stdin, stdout};
use std::process::exit;
use std::sync::OnceLock;
#[cfg(windows)]
use std::os::windows::io::{AsRawHandle, FromRawHandle};
#[cfg(not(windows))]
use std::os::fd::FromRawFd;
#[cfg(feature = "use_mmap")]
use std::{ffi::c_long, io::Read, os::fd::AsFd, os::fd::AsRawFd, ptr::null_mut};

#[cfg(feature = "use_mmap")]
trait Input: Read + AsFd {}
#[cfg(feature = "use_mmap")]
impl<T: Read + AsFd> Input for T {}
#[cfg(not(feature = "use_mmap"))]
use std::io::Read as Input;

mod util_shared;

const GZ_SUFFIX: &CStr = c".gz";
const SUFFIX_LEN: usize = GZ_SUFFIX.count_bytes();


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

/* ===========================================================================
 * Display last error message of gzFile, close it and exit
 */
unsafe fn gz_fatal(file: gzFile) -> ! {
    let mut err: c_int = 0;
    eprintln!("{}: {}", prog.get().unwrap(), CStr::from_ptr(gzerror(file, &mut err)).to_string_lossy());
    gzclose(file);
    exit(1);
}

fn c_string(s: &OsStr) -> CString {
    CString::new(s.as_encoded_bytes()).unwrap()
}

/* MMAP version, Miguel Albrecht <malbrech@eso.org> */
/* ===========================================================================
 * Try compressing the input file at once using mmap. Return Z_OK if
 * success, Z_ERRNO otherwise.
 */
#[cfg(feature = "use_mmap")]
unsafe fn gz_compress_mmap(r#in: &impl Input, out: gzFile) -> c_int {
    unsafe extern "C" {
        fn mmap(addr: voidp, len: usize, prot: c_int, flags: c_int, fd: c_int, offset: c_long) -> voidp;
        fn munmap(addr: voidp, len: usize) -> c_int;
    }
    const PROT_READ: c_int = 1;
    const MAP_SHARED: c_int = 1;
    const MAP_FAILED: voidp = -1_isize as voidp;
    let ifd = r#in.as_fd();
    let buf: voidp;     /* mmap'ed buffer for the entire input file */
    let buf_len: usize; /* length of the input file */
    let len: usize;
    let st_size: u64;

    /* Determine the size of the file, needed for mmap: */
    st_size = match ifd.try_clone_to_owned().and_then(|fd| File::from(fd).metadata()) {
        Ok(sb) => sb.len(),
        Err(_) => return Z_ERRNO,
    };
    /* Check size_t overflow */
    if st_size == 0 || st_size > isize::MAX as u64 {
        return Z_ERRNO;
    }
    buf_len = st_size as usize;

    /* Now do the actual mmap: */
    buf = mmap(null_mut(), buf_len, PROT_READ, MAP_SHARED, ifd.as_raw_fd(), 0);
    if buf == MAP_FAILED {
        return Z_ERRNO;
    }

    /* Compress the whole file at once: */
    len = gzfwrite(buf, 1, buf_len, out);

    if len != buf_len {
        gz_fatal(out);
    }

    munmap(buf, buf_len);
    if gzclose(out) != Z_OK {
        error("failed gzclose");
    }
    Z_OK
}

/* ===========================================================================
 * Compress input to output then close both files.
 */

unsafe fn gz_compress(mut r#in: impl Input, out: gzFile) {
    let mut buf: Vec<c_uchar>;
    let mut len: usize;

    #[cfg(feature = "use_mmap")]
    {
        /* Try first compressing with mmap. If mmap fails (minigzip used in a
         * pipe), use the normal fread loop.
         */
        if gz_compress_mmap(&r#in, out) == Z_OK {
            return;
        }
    }
    buf = vec![0; GZBUFSIZE as usize];
    loop {
        len = match r#in.read(&mut buf) {
            Ok(len) => len,
            Err(err) => {
                drop(buf);
                perror("fread", err)
            }
        };
        if len == 0 {
            break;
        }

        if gzwrite(out, buf.as_mut_ptr() as voidp, len as c_uint) != len as c_int {
            gz_fatal(out);
        }
    }
    drop(buf);
    drop(r#in);
    if gzclose(out) != Z_OK {
        error("failed gzclose");
    }
}

/* ===========================================================================
 * Uncompress input to output then close both files.
 */
unsafe fn gz_uncompress(r#in: gzFile, mut out: impl Write) {
    let mut buf: Vec<c_uchar> = vec![0; GZBUFSIZE as usize];
    let mut len: c_int;

    loop {
        len = gzread(r#in, buf.as_mut_ptr() as voidp, buf.len() as c_uint);
        if len < 0 {
            drop(buf);
            gz_fatal(r#in);
        }
        if len == 0 {
            break;
        }

        if out.write_all(&buf[..len as usize]).is_err() {
            drop(buf);
            error("failed fwrite");
        }
    }
    drop(buf);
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
unsafe fn file_compress(file: &OsStr, mode: &[u8], keep: bool) {
    let Some(infile) = sanitize_path(file) else {
        eprintln!("{}: invalid path {}", prog.get().unwrap(), file.to_string_lossy());
        exit(1);
    };

    if infile.len() + SUFFIX_LEN > MAXPATHLEN {
        eprintln!("{}: filename too long", prog.get().unwrap());
        exit(1);
    }

    let mut outfile: OsString = infile.clone();
    outfile.push(GZ_SUFFIX.to_str().unwrap());

    let r#in = match File::open(&infile) {
        Ok(r#in) => r#in,
        Err(err) => perror(&infile.to_string_lossy(), err),
    };
    let out: gzFile = gzopen(c_string(&outfile).as_ptr(), mode.as_ptr() as *const c_char);
    if out.is_null() {
        eprintln!("{}: can't gzopen {}", prog.get().unwrap(), outfile.to_string_lossy());
        exit(1);
    }
    gz_compress(r#in, out);

    if !keep {
        let _ = remove_file(infile);
    }
}


/* ===========================================================================
 * Uncompress the given file and remove the original.
 */
unsafe fn file_uncompress(file: &OsStr, keep: bool) {
    let mut infile: OsString;
    let outfile: OsString;
    let mut len: usize;

    if let Some(path) = sanitize_path(file) {
        infile = path;
    } else {
        // File name isn't valid, check if it ends with GZ_SUFFIX. If not, append and try again.
        len = file.len();
        if len > SUFFIX_LEN && &file.as_encoded_bytes()[len - SUFFIX_LEN..] == GZ_SUFFIX.to_bytes() {
            eprintln!("{}: invalid path {}", prog.get().unwrap(), file.to_string_lossy());
            exit(1);
        }
        if len + SUFFIX_LEN > MAXPATHLEN {
            eprintln!("{}: filename too long", prog.get().unwrap());
            exit(1);
        }
        let mut buf = file.to_owned();
        buf.push(GZ_SUFFIX.to_str().unwrap());
        infile = match sanitize_path(&buf) {
            Some(path) => path,
            None => {
                eprintln!("{}: invalid path {}", prog.get().unwrap(), file.to_string_lossy());
                exit(1);
            }
        };
    }

    len = infile.len();
    if len > SUFFIX_LEN && &infile.as_encoded_bytes()[len - SUFFIX_LEN..] == GZ_SUFFIX.to_bytes() {
        outfile = OsString::from_encoded_bytes_unchecked(infile.as_encoded_bytes()[..len - 3].to_vec());
    } else {
        if len + SUFFIX_LEN > MAXPATHLEN {
            eprintln!("{}: filename too long", prog.get().unwrap());
            exit(1);
        }
        outfile = infile.clone();
        let mut buf = infile;
        buf.push(GZ_SUFFIX.to_str().unwrap());
        infile = match sanitize_path(&buf) {
            Some(path) => path,
            None => {
                eprintln!("{}: invalid path {}", prog.get().unwrap(), file.to_string_lossy());
                exit(1);
            }
        };
    }
    // Make sure outfile doesn't resolve back to infile
    if sanitize_path(&outfile).is_some_and(|out_real| infile == out_real) {
        eprintln!("{}: input and output paths are the same", prog.get().unwrap());
        exit(1);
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

    if !keep {
        let _ = remove_file(infile);
    }
}


/* The first use closes stdout, like fclose() in C. */
unsafe fn stdout_file() -> File {
    #[cfg(windows)]
    return File::from_raw_handle(stdout().as_raw_handle());
    #[cfg(not(windows))]
    return File::from_raw_fd(1);
}

fn show_help() {
    print!(concat!("Usage: minigzip [-c] [-d] [-k] [-f|-h|-R|-F|-T] [-A] [-0 to -9] [files...]\n\n",
           "  -c : write to standard output\n",
           "  -d : decompress\n",
           "  -k : keep input files\n",
           "  -f : compress with Z_FILTERED\n",
           "  -h : compress with Z_HUFFMAN_ONLY\n",
           "  -R : compress with Z_RLE\n",
           "  -F : compress with Z_FIXED\n",
           "  -T : stored raw\n",
           "  -A : auto detect type\n",
           "  -0 to -9 : compression level\n\n"));
}

fn main() {
    let argv: Vec<OsString> = std::env::args_os().collect();
    let mut copyout = false;
    let mut uncompr = false;
    let mut keep = false;
    let mut i = 0;
    let mut file: gzFile;
    let outmode: CString;
    let mut strategy: &[u8] = b"";
    let mut level: &[u8] = b"6";
    let mut r#type: &[u8] = b"b";

    prog.set(argv[i].to_string_lossy().into_owned()).unwrap();
    let bname = prog.get().unwrap().rsplit('/').next().unwrap();

    if bname == "gunzip" {
        uncompr = true;
    } else if bname == "zcat" {
        copyout = true;
        uncompr = true;
    }

    i = 1;
    while i < argv.len() {
        let arg = argv[i].as_encoded_bytes();
        if arg == b"-c" {
            copyout = true;
        } else if arg == b"-d" {
            uncompr = true;
        } else if arg == b"-k" {
            keep = true;
        } else if arg == b"-A" {
            r#type = b"";
        } else if arg.len() == 2 && arg[0] == b'-' && (arg[1] == b'f' || arg[1] == b'h' ||
                arg[1] == b'R' || arg[1] == b'F' || arg[1] == b'T') {
            strategy = &arg[1..];
        } else if arg.len() == 2 && arg[0] == b'-' && arg[1] >= b'0' && arg[1] <= b'9' {
            level = &arg[1..];
        } else if arg == b"--help" {
            show_help();
            return;
        } else if arg.starts_with(b"-") {
            show_help();
            exit(64);   /* EX_USAGE */
        } else {
            break;
        }
        i += 1;
    }

    outmode = CString::new([b"w", r#type, strategy, level].concat()).unwrap();

    unsafe {
        if i == argv.len() {
            set_binary_mode(STDIN);
            set_binary_mode(STDOUT);
            if uncompr {
                file = gzdopen(STDIN, c"rb".as_ptr());
                if file.is_null() {
                    error("can't gzdopen stdin");
                }
                gz_uncompress(file, stdout().lock());
            } else {
                file = gzdopen(STDOUT, outmode.as_ptr());
                if file.is_null() {
                    error("can't gzdopen stdout");
                }
                gz_compress(stdin().lock(), file);
            }
        } else {
            if copyout {
                set_binary_mode(STDOUT);
            }
            while i < argv.len() {
                if uncompr {
                    if copyout {
                        let Some(input_file) = sanitize_path(&argv[i]) else {
                            eprintln!("{}: invalid path {}", prog.get().unwrap(), argv[i].to_string_lossy());
                            exit(1);
                        };
                        file = gzopen(c_string(&input_file).as_ptr(), c"rb".as_ptr());
                        if file.is_null() {
                            eprintln!("{}: can't gzopen {}", prog.get().unwrap(), input_file.to_string_lossy());
                        } else {
                            gz_uncompress(file, stdout_file());
                        }
                    } else {
                        file_uncompress(&argv[i], keep);
                    }
                } else {
                    if copyout {
                        let Some(input_file) = sanitize_path(&argv[i]) else {
                            eprintln!("{}: invalid path {}", prog.get().unwrap(), argv[i].to_string_lossy());
                            exit(1);
                        };
                        match File::open(&input_file) {
                            Err(err) => eprintln!("{}: {}", input_file.to_string_lossy(), err),
                            Ok(r#in) => {
                                file = gzdopen(STDOUT, outmode.as_ptr());
                                if file.is_null() {
                                    error("can't gzdopen stdout");
                                }

                                gz_compress(r#in, file);
                            }
                        }
                    } else {
                        file_compress(&argv[i], outmode.as_bytes_with_nul(), keep);
                    }
                }
                i += 1;
            }
        }
    }
}
