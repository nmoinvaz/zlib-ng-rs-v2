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

/* @(#) $Id$ */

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

#[cfg(feature = "use_mmap")]
trait Input: Read + AsFd {}
#[cfg(feature = "use_mmap")]
impl<T: Read + AsFd> Input for T {}
#[cfg(not(feature = "use_mmap"))]
use std::io::Read as Input;

const GZ_SUFFIX: &CStr = c".gz";
const SUFFIX_LEN: usize = GZ_SUFFIX.count_bytes();

#[cfg(any(feature = "s390_dfltcc_deflate", feature = "s390_dfltcc_inflate"))]
const BUFLEN: usize = 262144;        /* DFLTCC works faster with larger buffers */
#[cfg(not(any(feature = "s390_dfltcc_deflate", feature = "s390_dfltcc_inflate")))]
const BUFLEN: usize = 16384;         /* read buffer size */
const BUFLENW: usize = BUFLEN * 3; /* write buffer size */
const MAX_NAME_LEN: usize = 1024;

/* without WITH_GZFILEOP, create simplified gz* functions using deflate and inflate */
#[cfg(not(feature = "with_gzfileop"))]
mod solo {
    use super::*;
    use std::io::Read;
    use std::ptr::{null, null_mut};

    unsafe extern "C" fn myalloc(q: voidpf, n: c_uint, m: c_uint) -> voidpf {
        unsafe extern "C" {
            fn calloc(n: usize, m: usize) -> voidpf;
            fn malloc(n: usize) -> voidpf;
            #[cfg(not(any(windows, target_vendor = "apple")))]
            fn memalign(alignment: usize, n: usize) -> voidpf;
        }
        #[cfg(all(not(feature = "unaligned_ok"), not(any(windows, target_vendor = "apple"))))]
        return memalign(16, n.wrapping_mul(m) as usize);
        #[cfg(all(not(feature = "unaligned_ok"), any(windows, target_vendor = "apple")))]
        return malloc(n.wrapping_mul(m) as usize);
        #[cfg(feature = "unaligned_ok")]
        return calloc(n as usize, m as usize);
    }

    unsafe extern "C" fn myfree(q: voidpf, p: voidpf) {
        unsafe extern "C" {
            fn free(p: voidpf);
        }
        free(p);
    }

    pub struct gzFile_s {
        file: File,
        write: bool,
        err: c_int,
        msg: *const c_char,
        strm: z_stream,
        buf: Vec<c_uchar>,
    }
    pub type gzFile = *mut gzFile_s;

    pub unsafe fn gzopen(path: *const c_char, mode: *const c_char) -> gzFile {
        gz_open(path, -1, mode)
    }

    pub unsafe fn gzdopen(fd: c_int, mode: *const c_char) -> gzFile {
        gz_open(null(), fd, mode)
    }

    unsafe fn gz_open(path: *const c_char, fd: c_int, mode: *const c_char) -> gzFile {
        let write = CStr::from_ptr(mode).to_bytes().contains(&b'w');
        let mut strm: z_stream = std::mem::zeroed();
        let ret: c_int;
        let mut level: c_int = Z_DEFAULT_COMPRESSION;
        let mut plevel: *const c_char = mode;

        strm.zalloc = Some(myalloc);
        strm.zfree = Some(myfree);
        /* the stream must not move once it is initialized */
        let file = if path.is_null() {
            #[cfg(windows)]
            {
                unsafe extern "C" {
                    fn _get_osfhandle(fd: c_int) -> isize;
                }
                File::from_raw_handle(_get_osfhandle(fd) as _)
            }
            #[cfg(not(windows))]
            File::from_raw_fd(fd)
        } else {
            let path = OsStr::from_encoded_bytes_unchecked(CStr::from_ptr(path).to_bytes());
            match if write { File::create(path) } else { File::open(path) } {
                Ok(file) => file,
                Err(_) => return null_mut(),
            }
        };
        let gz = Box::into_raw(Box::new(gzFile_s { file, write, err: 0, msg: c"".as_ptr(), strm, buf: vec![0; if write { BUFLENW } else { BUFLEN }] }));
        while *plevel != 0 {
            if (b'0'..=b'9').contains(&(*plevel as u8)) {
                level = *plevel as c_int - b'0' as c_int;
                break;
            }
            plevel = plevel.add(1);
        }
        if write {
            ret = deflateInit2(&raw mut (*gz).strm, level, 8, 15 + 16, 8, 0);
        } else {
            ret = inflateInit2(&raw mut (*gz).strm, 15 + 16);
        }
        if ret != Z_OK {
            drop(Box::from_raw(gz));
            return null_mut();
        }
        gz
    }

    pub unsafe fn gzwrite(gz: gzFile, buf: voidp, len: c_uint) -> c_int {
        if gz.is_null() || !(*gz).write {
            return 0;
        }
        let strm = &raw mut (*gz).strm;
        (*strm).next_in = buf as *const c_uchar;
        (*strm).avail_in = len;
        loop {
            (*strm).next_out = (*gz).buf.as_mut_ptr();
            (*strm).avail_out = BUFLENW as c_uint;
            deflate(strm, Z_NO_FLUSH);
            let _ = (*gz).file.write_all(&(&(*gz).buf)[..BUFLENW - (*strm).avail_out as usize]);
            if (*strm).avail_out != 0 {
                break;
            }
        }
        len as c_int
    }

    pub unsafe fn gzread(gz: gzFile, buf: voidp, len: c_uint) -> c_int {

        if gz.is_null() || (*gz).write || (*gz).err != 0 {
            return 0;
        }
        let strm = &raw mut (*gz).strm;
        (*strm).next_out = buf as *mut c_uchar;
        (*strm).avail_out = len;
        loop {
            if (*strm).avail_in == 0 {
                (*strm).next_in = (*gz).buf.as_ptr();
                (*strm).avail_in = (*gz).file.read(&mut (&mut (*gz).buf)[..]).unwrap_or(0) as c_uint;
            }
            if (*strm).avail_in > 0 {
                let ret: c_int = inflate(strm, Z_NO_FLUSH);
                if ret == Z_DATA_ERROR {
                    (*gz).err = ret;
                    (*gz).msg = (*strm).msg;
                    return 0;
                } else if ret == Z_STREAM_END {
                    inflateReset(strm);
                }
            } else {
                break;
            }
            if (*strm).avail_out == 0 {
                break;
            }
        }
        (len - (*strm).avail_out) as c_int
    }

    pub unsafe fn gzclose(gz: gzFile) -> c_int {
        if gz.is_null() {
            return Z_STREAM_ERROR;
        }
        let strm = &raw mut (*gz).strm;
        if (*gz).write {
            (*strm).next_in = null();
            (*strm).avail_in = 0;
            loop {
                (*strm).next_out = (*gz).buf.as_mut_ptr();
                (*strm).avail_out = BUFLENW as c_uint;
                deflate(strm, Z_FINISH);
                let _ = (*gz).file.write_all(&(&(*gz).buf)[..BUFLENW - (*strm).avail_out as usize]);
                if (*strm).avail_out != 0 {
                    break;
                }
            }
            deflateEnd(strm);
        } else {
            inflateEnd(strm);
        }
        drop(Box::from_raw(gz));
        Z_OK
    }

    pub unsafe fn gzerror(gz: gzFile, err: *mut c_int) -> *const c_char {
        *err = (*gz).err;
        (*gz).msg
    }
}
#[cfg(not(feature = "with_gzfileop"))]
use solo::*;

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

unsafe fn gz_compress(mut r#in: impl Input, out: gzFile) {
    let mut buf: [c_uchar; BUFLEN] = [0; BUFLEN];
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

/* MMAP version, Miguel Albrecht <malbrech@eso.org> */

/* Try compressing the input file at once using mmap. Return Z_OK if
 * if success, Z_ERRNO otherwise.
 */
#[cfg(feature = "use_mmap")]
unsafe fn gz_compress_mmap(r#in: &impl Input, out: gzFile) -> c_int {
    unsafe extern "C" {
        fn mmap(addr: voidp, len: usize, prot: c_int, flags: c_int, fd: c_int, offset: c_long) -> voidp;
        fn munmap(addr: voidp, len: usize) -> c_int;
    }
    const PROT_READ: c_int = 1;
    const MAP_SHARED: c_int = 1;
    let len: c_int;
    let ifd = r#in.as_fd();
    let buf: voidp;     /* mmap'ed buffer for the entire input file */
    let buf_len: usize; /* length of the input file */

    /* Determine the size of the file, needed for mmap: */
    buf_len = match ifd.try_clone_to_owned().and_then(|fd| File::from(fd).metadata()) {
        Ok(sb) => sb.len() as usize,
        Err(_) => return Z_ERRNO,
    };
    if buf_len == 0 {
        return Z_ERRNO;
    }

    /* Now do the actual mmap: */
    buf = mmap(null_mut(), buf_len, PROT_READ, MAP_SHARED, ifd.as_raw_fd(), 0);
    if buf as isize == -1 {
        return Z_ERRNO;
    }

    /* Compress the whole file at once: */
    len = gzwrite(out, buf, buf_len as c_uint);

    if len != buf_len as c_int {
        error(&gzerror_string(out));
    }

    munmap(buf, buf_len);
    if gzclose(out) != Z_OK {
        error("failed gzclose");
    }
    Z_OK
}

/* ===========================================================================
 * Uncompress input to output then close both files.
 */
unsafe fn gz_uncompress(r#in: gzFile, mut out: impl Write) {
    let mut buf: [c_uchar; BUFLENW] = [0; BUFLENW];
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
unsafe fn file_compress(file: &OsStr, mode: &[u8]) {
    if file.len() + SUFFIX_LEN >= MAX_NAME_LEN {
        eprintln!("{}: filename too long", prog.get().unwrap());
        exit(1);
    }

    let mut outfile: OsString = file.to_owned();
    outfile.push(GZ_SUFFIX.to_str().unwrap());

    let r#in = match File::open(file) {
        Ok(r#in) => r#in,
        Err(err) => perror(&file.to_string_lossy(), err),
    };
    let out: gzFile = gzopen(c_string(&outfile).as_ptr(), mode.as_ptr() as *const c_char);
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

    if len + SUFFIX_LEN >= MAX_NAME_LEN {
        eprintln!("{}: filename too long", prog.get().unwrap());
        exit(1);
    }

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


/* The first use closes stdout, like fclose() in C. */
unsafe fn stdout_file() -> File {
    #[cfg(windows)]
    return File::from_raw_handle(stdout().as_raw_handle());
    #[cfg(not(windows))]
    return File::from_raw_fd(1);
}


/* ===========================================================================
 * Usage:  minigzip [-c] [-d] [-f] [-h] [-r] [-1 to -9] [files...]
 *   -c : write to standard output
 *   -d : decompress
 *   -f : compress with Z_FILTERED
 *   -h : compress with Z_HUFFMAN_ONLY
 *   -r : compress with Z_RLE
 *   -0 to -9 : compression level
 */

fn main() {
    let mut argv = std::env::args_os().peekable();
    let mut copyout = false;
    let mut uncompr = false;
    let mut file: gzFile;
    let mut outmode = *b"wb6 \0";

    prog.set(argv.next().unwrap_or_default().to_string_lossy().into_owned()).unwrap();
    let bname = prog.get().unwrap().rsplit('/').next().unwrap();

    if bname == "gunzip" {
        uncompr = true;
    } else if bname == "zcat" {
        copyout = true;
        uncompr = true;
    }

    while let Some(arg) = argv.peek() {
        let arg = arg.as_encoded_bytes();
        if arg == b"-c" {
            copyout = true;
        } else if arg == b"-d" {
            uncompr = true;
        } else if arg == b"-f" {
            outmode[3] = b'f';
        } else if arg == b"-h" {
            outmode[3] = b'h';
        } else if arg == b"-r" {
            outmode[3] = b'R';
        } else if arg.len() == 2 && arg[0] == b'-' && arg[1] >= b'0' && arg[1] <= b'9' {
            outmode[2] = arg[1];
        } else {
            break;
        }
        argv.next();
    }
    if outmode[3] == b' ' {
        outmode[3] = 0;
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
            if copyout {
                set_binary_mode(1);
            }
            for arg in argv {
                if uncompr {
                    if copyout {
                        file = gzopen(c_string(&arg).as_ptr(), c"rb".as_ptr());
                        if file.is_null() {
                            eprintln!("{}: can't gzopen {}", prog.get().unwrap(), arg.to_string_lossy());
                        } else {
                            gz_uncompress(file, stdout_file());
                        }
                    } else {
                        file_uncompress(&arg);
                    }
                } else {
                    if copyout {
                        match File::open(&arg) {
                            Err(err) => eprintln!("{}: {}", arg.to_string_lossy(), err),
                            Ok(r#in) => {
                                file = gzdopen(1, outmode.as_ptr() as *const c_char);
                                if file.is_null() {
                                    error("can't gzdopen stdout");
                                }

                                gz_compress(r#in, file);
                            }
                        }
                    } else {
                        file_compress(&arg, &outmode);
                    }
                }
            }
        }
    }
}
