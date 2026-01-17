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

#![cfg_attr(feature = "lib_fuzzing_engine", no_main)]

#[cfg(not(feature = "lib_fuzzing_engine"))]
#[path = "standalone_fuzz_target_runner.rs"]
mod standalone_fuzz_target_runner;

use z::zlib::*;
use std::ffi::{CStr, CString, OsStr, OsString, c_char, c_int, c_uchar, c_uint};
use std::fs::{File, remove_file};
use std::io::Write;
use std::process::exit;
#[cfg(feature = "use_mmap")]
use std::{ffi::c_long, io::Read, os::fd::AsFd, os::fd::AsRawFd, ptr::null_mut};

#[cfg(feature = "use_mmap")]
trait Input: Read + AsFd {}
#[cfg(feature = "use_mmap")]
impl<T: Read + AsFd> Input for T {}
#[cfg(not(feature = "use_mmap"))]
use std::io::{Read, Read as Input};

const GZ_SUFFIX: &CStr = c".gz";
const SUFFIX_LEN: usize = GZ_SUFFIX.count_bytes();

const BUFLEN: usize = 16384;         /* read buffer size */
const BUFLENW: usize = BUFLEN * 3; /* write buffer size */
const MAX_NAME_LEN: usize = 1024;

static prog: &str = "minigzip_fuzzer";

/* ===========================================================================
 * Display error message and exit
 */
fn error(msg: &str) -> ! {
    eprintln!("{}: {}", prog, msg);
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
        error(&gzerror_string(out));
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
        eprintln!("{}: filename too long", prog);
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
        eprintln!("{}: can't gzopen {}", prog, outfile.to_string_lossy());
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
        eprintln!("{}: filename too long", prog);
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
        eprintln!("{}: can't gzopen {}", prog, infile.to_string_lossy());
        exit(1);
    }
    let out = match File::create(&outfile) {
        Ok(out) => out,
        Err(err) => perror(&file.to_string_lossy(), err),
    };

    gz_uncompress(r#in, out);

    let _ = remove_file(infile);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn LLVMFuzzerTestOneInput(data: *const u8, dataLen: usize) -> c_int {
    let mut inFileName = OsStr::new("minigzip_fuzzer.out");
    let outFileName = OsStr::new("minigzip_fuzzer.out.gz");
    let mut outmode: [u8; 20] = [0; 20];
    let mut buf: [c_uchar; BUFLEN];
    let mut offset: u32 = 0;

    /* Discard inputs larger than 1Mb. */
    static kMaxSize: usize = 1024 * 1024;
    if dataLen < 1 || dataLen > kMaxSize {
        return 0;
    }

    let r#in = File::create(inFileName);
    if r#in.and_then(|mut r#in| r#in.write_all(std::slice::from_raw_parts(data, dataLen))).is_err() {
        error("failed fwrite");
    }

    outmode[..2].copy_from_slice(b"wb");

    /* Compression level: [0..9]. */
    outmode[2] = b'0' + (*data % 10);

    match *data.add(dataLen - 1) % 6 {
        1 => {
            /* compress with Z_FILTERED */
            outmode[3] = b'f';
        }
        2 => {
            /* compress with Z_HUFFMAN_ONLY */
            outmode[3] = b'h';
        }
        3 => {
            /* compress with Z_RLE */
            outmode[3] = b'R';
        }
        4 => {
            /* compress with Z_FIXED */
            outmode[3] = b'F';
        }
        5 => {
            /* direct */
            outmode[3] = b'T';
        }
        _ => outmode[3] = 0,
    }

    file_compress(inFileName, &outmode);

    /* gzopen does not support reading in direct mode */
    if outmode[3] == b'T' {
        inFileName = outFileName;
    } else {
        file_uncompress(outFileName);
    }

    /* Check that the uncompressed file matches the input data. */
    let mut r#in = match File::open(inFileName) {
        Ok(r#in) => r#in,
        Err(err) => perror(&inFileName.to_string_lossy(), err),
    };

    buf = [0; BUFLEN];
    loop {
        let len = match r#in.read(&mut buf) {
            Ok(len) => len,
            Err(err) => perror("fread", err),
        };
        if len == 0 {
            break;
        }
        assert!(*std::slice::from_raw_parts(data.add(offset as usize), len) == buf[..len]);
        offset += len as u32;
    }

    /* This function must return 0. */
    0
}

#[cfg(not(feature = "lib_fuzzing_engine"))]
fn main() {
    standalone_fuzz_target_runner::main();
}
