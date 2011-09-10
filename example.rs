/* example.rs -- usage example of the zlib compression library
 * Copyright (C) 1995 Jean-loup Gailly.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* $Id: example.c,v 1.9 1995/05/03 17:27:09 jloup Exp $ */

use z::zlib::*;
use std::ffi::{CStr, CString, c_int, c_uint};
use std::process::exit;

const BUFLEN: usize = 4096;

macro_rules! CHECK_ERR {
    ($err:expr, $msg:expr) => {
        if $err != Z_OK {
            eprintln!("{} error: {}", $msg, $err);
            exit(1);
        }
    };
}

static hello: &CStr = c"hello, hello!";
/* "hello world" would be more standard, but the repeated "hello"
 * stresses the compression code better, sorry...
 */

fn strcpy(dest: &mut [Byte], source: &CStr) {
    let source = source.to_bytes_with_nul();
    dest[..source.len()].copy_from_slice(source);
}

fn string(s: &[Byte]) -> &CStr {
    CStr::from_bytes_until_nul(s).unwrap()
}

/* ===========================================================================
 * Test compress() and uncompress()
 */
unsafe fn test_compress() {
    let mut compr: [Byte; BUFLEN] = [0; BUFLEN];
    let mut comprLen: uLong = compr.len() as uLong;
    let mut uncompr: [Byte; BUFLEN] = [0; BUFLEN];
    let mut uncomprLen: uLong = uncompr.len() as uLong;
    let mut err: c_int;
    let len: uLong = hello.count_bytes() as uLong + 1;

    err = compress(compr.as_mut_ptr(), &mut comprLen, hello.as_ptr() as *mut Byte, len);
    CHECK_ERR!(err, "compress");

    strcpy(&mut uncompr, c"garbage");

    err = uncompress(uncompr.as_mut_ptr(), &mut uncomprLen, compr.as_mut_ptr(), comprLen);
    CHECK_ERR!(err, "uncompress");

    if string(&uncompr) != hello {
        eprintln!("bad uncompress");
    } else {
        println!("uncompress(): {}", string(&uncompr).to_string_lossy());
    }
}

/* ===========================================================================
 * Test read/write of .gz files
 */
unsafe fn test_gzio(
    out: &CStr,   /* output file */
    r#in: &CStr,  /* input file */
) {
    let mut uncompr: [Byte; BUFLEN] = [0; BUFLEN];
    let mut uncomprLen: c_int = uncompr.len() as c_int;
    let mut err: c_int = 0;
    let len: c_int = hello.count_bytes() as c_int + 1;
    let mut file: gzFile;

    file = gzopen(out.as_ptr(), c"wb".as_ptr());
    if file.is_null() {
        eprintln!("gzopen error");
        exit(1);
    }

    if gzwrite(file, hello.as_ptr() as voidnp, len as c_uint) != len {
        eprintln!("gzwrite err: {}", CStr::from_ptr(gzerror(file, &mut err)).to_string_lossy());
    }
    gzclose(file);

    file = gzopen(r#in.as_ptr(), c"rb".as_ptr());
    if file.is_null() {
        eprintln!("gzopen error");
    }
    strcpy(&mut uncompr, c"garbage");

    uncomprLen = gzread(file, uncompr.as_mut_ptr() as voidnp, uncomprLen as c_uint);
    if uncomprLen != len {
        eprintln!("gzread err: {}", CStr::from_ptr(gzerror(file, &mut err)).to_string_lossy());
    }
    gzclose(file);

    if string(&uncompr) != hello {
        eprintln!("bad gzread");
    } else {
        println!("gzread(): {}", string(&uncompr).to_string_lossy());
    }
}

/* ===========================================================================
 * Test deflate() with small buffers
 */
unsafe fn test_deflate(compr: &mut [Byte]) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;
    let len: uLong = hello.count_bytes() as uLong + 1;

    c_stream.zalloc = None;
    c_stream.zfree = None;

    err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    c_stream.next_in = hello.as_ptr() as *mut Byte;
    c_stream.next_out = compr.as_mut_ptr();

    while c_stream.total_in != len {
        c_stream.avail_out = 1; /* force small buffers */
        c_stream.avail_in = 1;
        err = deflate(&mut c_stream, Z_NO_FLUSH);
        CHECK_ERR!(err, "deflate");
    }
    /* Finish the stream, still forcing small buffers: */
    loop {
        c_stream.avail_out = 1;
        err = deflate(&mut c_stream, Z_FINISH);
        if err == Z_STREAM_END {
            break;
        }
        CHECK_ERR!(err, "deflate");
    }

    err = deflateEnd(&mut c_stream);
    CHECK_ERR!(err, "deflateEnd");
}

/* ===========================================================================
 * Test inflate() with small buffers
 */
unsafe fn test_inflate(compr: &mut [Byte]) {
    let mut uncompr: [Byte; BUFLEN] = [0; BUFLEN];
    let mut err: c_int;
    let mut d_stream: z_stream = std::mem::zeroed(); /* decompression stream */

    strcpy(&mut uncompr, c"garbage");

    d_stream.zalloc = None;
    d_stream.zfree = None;

    err = inflateInit(&mut d_stream);
    CHECK_ERR!(err, "inflateInit");

    d_stream.next_in = compr.as_mut_ptr();
    d_stream.next_out = uncompr.as_mut_ptr();

    loop {
        d_stream.avail_out = 1; /* force small buffers */
        d_stream.avail_in = 1;
        err = inflate(&mut d_stream, Z_NO_FLUSH);
        if err == Z_STREAM_END {
            break;
        }
        CHECK_ERR!(err, "inflate");
    }

    err = inflateEnd(&mut d_stream);
    CHECK_ERR!(err, "inflateEnd");

    if string(&uncompr) != hello {
        eprintln!("bad inflate");
    } else {
        println!("inflate(): {}", string(&uncompr).to_string_lossy());
    }
}

/* ===========================================================================
 * Test deflate() with full flush
 */
unsafe fn test_flush(compr: &mut [Byte]) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;
    let len: c_int = hello.count_bytes() as c_int + 1;

    c_stream.zalloc = None;
    c_stream.zfree = None;

    err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    c_stream.next_in = hello.as_ptr() as *mut Byte;
    c_stream.next_out = compr.as_mut_ptr();
    c_stream.avail_in = 3;
    c_stream.avail_out = BUFLEN as c_uint;
    err = deflate(&mut c_stream, Z_FULL_FLUSH);
    CHECK_ERR!(err, "deflate");

    compr[3] = compr[3].wrapping_add(1); /* force an error in first compressed block */
    c_stream.avail_in = len as c_uint - 3;

    err = deflate(&mut c_stream, Z_FINISH);
    if err != Z_STREAM_END {
        CHECK_ERR!(err, "deflate");
    }
    err = deflateEnd(&mut c_stream);
    CHECK_ERR!(err, "deflateEnd");
}

/* ===========================================================================
 * Test inflateSync()
 */
unsafe fn test_sync(compr: &mut [Byte]) {
    let mut uncompr: [Byte; BUFLEN] = [0; BUFLEN];
    let mut err: c_int;
    let mut d_stream: z_stream = std::mem::zeroed(); /* decompression stream */

    strcpy(&mut uncompr, c"garbage");

    d_stream.zalloc = None;
    d_stream.zfree = None;

    err = inflateInit(&mut d_stream);
    CHECK_ERR!(err, "inflateInit");

    d_stream.next_in = compr.as_mut_ptr();
    d_stream.next_out = uncompr.as_mut_ptr();
    d_stream.avail_in = 2; /* just read the zlib header */
    d_stream.avail_out = uncompr.len() as c_uint;

    inflate(&mut d_stream, Z_NO_FLUSH);
    CHECK_ERR!(err, "inflate");

    d_stream.avail_in = BUFLEN as c_uint - 2; /* let inflate read all compressed data */
    err = inflateSync(&mut d_stream); /* skip the damaged part */
    CHECK_ERR!(err, "inflateSync");

    err = inflate(&mut d_stream, Z_FINISH);
    if err != Z_DATA_ERROR {
        eprintln!("inflate should report DATA_ERROR");
        /* Because of incorrect adler32 */
    }
    err = inflateEnd(&mut d_stream);
    CHECK_ERR!(err, "inflateEnd");

    println!("after inflateSync(): hel{}", string(&uncompr).to_string_lossy());
}

/* ===========================================================================
 * Usage:  example [output.gz  [input.gz]]
 */

fn main() {
    let argv: Vec<CString> = std::env::args_os()
        .map(|arg| CString::new(arg.into_encoded_bytes()).unwrap())
        .collect();
    let mut compr: [Byte; BUFLEN] = [0; BUFLEN];

    unsafe {
        if *zlib_version != ZLIB_VERSION.as_ptr().read() {
            eprintln!("incompatible zlib version");
            exit(1);

        } else if CStr::from_ptr(zlib_version) != ZLIB_VERSION {
            eprintln!("warning: different zlib version");
        }
        test_compress();

        test_gzio(
            argv.get(1).map_or(c"foo.gz", |arg| arg),
            argv.get(2).map_or(c"foo.gz", |arg| arg),
        );

        test_deflate(&mut compr);
        test_inflate(&mut compr);

        test_flush(&mut compr);
        test_sync(&mut compr);
    }

    exit(0);
}
