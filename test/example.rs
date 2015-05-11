/* example.rs -- usage example of the zlib compression library
 * Copyright (C) 1995-2006, 2011 Jean-loup Gailly.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* @(#) $Id$ */

use z::zlib::*;
use std::ffi::{CStr, CString, c_int, c_uint};
#[cfg(not(any(feature = "no_deflate", feature = "no_gzcompress", feature = "z_solo")))]
use std::ffi::c_char;
#[cfg(any(not(any(feature = "no_deflate", feature = "no_gzcompress")), feature = "z_solo"))]
use std::ffi::c_void;
use std::process::exit;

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

static dictionary: &CStr = c"hello";
static mut dictId: uLong = 0; /* Adler32 value of the dictionary */

fn strcpy(dest: &mut [Byte], source: &CStr) {
    let source = source.to_bytes_with_nul();
    dest[..source.len()].copy_from_slice(source);
}

#[cfg(not(feature = "z_solo"))]
const TESTFILE: &CStr = c"foo.gz";

fn string(s: &[Byte]) -> &CStr {
    CStr::from_bytes_until_nul(s).unwrap()
}

#[cfg(feature = "z_solo")]
unsafe extern "C" fn myalloc(q: *mut c_void, n: c_uint, m: c_uint) -> *mut c_void {
    unsafe extern "C" {
        fn calloc(n: usize, m: usize) -> *mut c_void;
    }
    calloc(n as usize, m as usize)
}

#[cfg(feature = "z_solo")]
unsafe extern "C" fn myfree(q: *mut c_void, p: *mut c_void) {
    unsafe extern "C" {
        fn free(p: *mut c_void);
    }
    free(p);
}

#[cfg(feature = "z_solo")]
static zalloc: alloc_func = Some(myalloc);
#[cfg(feature = "z_solo")]
static zfree: free_func = Some(myfree);
#[cfg(not(feature = "z_solo"))]
static zalloc: alloc_func = None;
#[cfg(not(feature = "z_solo"))]
static zfree: free_func = None;

/* ===========================================================================
 * Test compress() and uncompress()
 */
#[cfg(not(feature = "z_solo"))]
unsafe fn test_compress(compr: &mut [Byte], uncompr: &mut [Byte]) {
    let mut comprLen: uLong = compr.len() as uLong;
    let mut uncomprLen: uLong = uncompr.len() as uLong;
    let mut err: c_int;
    let len: uLong = hello.count_bytes() as uLong + 1;

    err = compress(compr.as_mut_ptr(), &mut comprLen, hello.as_ptr() as *const Bytef, len);
    CHECK_ERR!(err, "compress");

    strcpy(uncompr, c"garbage");

    err = uncompress(uncompr.as_mut_ptr(), &mut uncomprLen, compr.as_mut_ptr(), comprLen);
    CHECK_ERR!(err, "uncompress");

    if string(uncompr) != hello {
        eprintln!("bad uncompress");
        exit(1);
    } else {
        println!("uncompress(): {}", string(uncompr).to_string_lossy());
    }
}

/* ===========================================================================
 * Test read/write of .gz files
 */
#[cfg(not(feature = "z_solo"))]
unsafe fn test_gzio(
    fname: &CStr,
    uncompr: &mut [Byte],
) {
    #[cfg(feature = "no_gzcompress")]
    eprintln!("NO_GZCOMPRESS -- gz* functions cannot compress");
    #[cfg(not(feature = "no_gzcompress"))]
    {
        let uncomprLen: uLong = uncompr.len() as uLong;
        let mut err: c_int = 0;
        let len: c_int = hello.count_bytes() as c_int + 1;
        let mut file: gzFile;
        let pos: z_off_t;

        file = gzopen(fname.as_ptr(), c"wb".as_ptr());
        if file.is_null() {
            eprintln!("gzopen error");
            exit(1);
        }
        gzputc(file, b'h' as c_int);
        if gzputs(file, c"ello".as_ptr()) != 4 {
            eprintln!("gzputs err: {}", CStr::from_ptr(gzerror(file, &mut err)).to_string_lossy());
            exit(1);
        }
        if gzprintf(file, c", %s!".as_ptr(), c"hello".as_ptr()) != 8 {
            eprintln!("gzprintf err: {}", CStr::from_ptr(gzerror(file, &mut err)).to_string_lossy());
            exit(1);
        }
        gzseek(file, 1, SEEK_CUR); /* add one zero byte */
        gzclose(file);

        file = gzopen(fname.as_ptr(), c"rb".as_ptr());
        if file.is_null() {
            eprintln!("gzopen error");
            exit(1);
        }
        strcpy(uncompr, c"garbage");

        if gzread(file, uncompr.as_mut_ptr() as *mut c_void, uncomprLen as c_uint) != len {
            eprintln!("gzread err: {}", CStr::from_ptr(gzerror(file, &mut err)).to_string_lossy());
            exit(1);
        }
        if string(uncompr) != hello {
            eprintln!("bad gzread: {}", string(uncompr).to_string_lossy());
            exit(1);
        } else {
            println!("gzread(): {}", string(uncompr).to_string_lossy());
        }

        pos = gzseek(file, -8, SEEK_CUR);
        if pos != 6 || gztell(file) != pos {
            eprintln!("gzseek error, pos={}, gztell={}", pos, gztell(file));
            exit(1);
        }

        if gzgetc(file) != b' ' as c_int {
            eprintln!("gzgetc error");
            exit(1);
        }

        if gzungetc(b' ' as c_int, file) != b' ' as c_int {
            eprintln!("gzungetc error");
            exit(1);
        }

        gzgets(file, uncompr.as_mut_ptr() as *mut c_char, uncomprLen as c_int);
        if string(uncompr).count_bytes() != 7 { /* " hello!" */
            eprintln!("gzgets err after gzseek: {}", CStr::from_ptr(gzerror(file, &mut err)).to_string_lossy());
            exit(1);
        }
        if string(uncompr).to_bytes() != &hello.to_bytes()[6..] {
            eprintln!("bad gzgets after gzseek");
            exit(1);
        } else {
            println!("gzgets() after gzseek: {}", string(uncompr).to_string_lossy());
        }

        gzclose(file);
    }
}

/* ===========================================================================
 * Test deflate() with small buffers
 */
unsafe fn test_deflate(compr: &mut [Byte]) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;
    let len: uLong = hello.count_bytes() as uLong + 1;

    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = std::ptr::null_mut();

    err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    c_stream.next_in = hello.as_ptr() as *mut Bytef;
    c_stream.next_out = compr.as_mut_ptr();

    while c_stream.total_in != len && c_stream.total_out < compr.len() as uLong {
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
unsafe fn test_inflate(compr: &mut [Byte], uncompr: &mut [Byte]) {
    let mut err: c_int;
    let mut d_stream: z_stream = std::mem::zeroed(); /* decompression stream */

    strcpy(uncompr, c"garbage");

    d_stream.zalloc = zalloc;
    d_stream.zfree = zfree;
    d_stream.opaque = std::ptr::null_mut();

    d_stream.next_in = compr.as_mut_ptr();
    d_stream.avail_in = 0;
    d_stream.next_out = uncompr.as_mut_ptr();

    err = inflateInit(&mut d_stream);
    CHECK_ERR!(err, "inflateInit");

    while d_stream.total_out < uncompr.len() as uLong && d_stream.total_in < compr.len() as uLong {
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

    if string(uncompr) != hello {
        eprintln!("bad inflate");
        exit(1);
    } else {
        println!("inflate(): {}", string(uncompr).to_string_lossy());
    }
}

/* ===========================================================================
 * Test deflate() with large buffers and dynamic change of compression level
 */
unsafe fn test_large_deflate(compr: &mut [Byte], uncompr: &mut [Byte]) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;

    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = std::ptr::null_mut();

    err = deflateInit(&mut c_stream, Z_BEST_SPEED);
    CHECK_ERR!(err, "deflateInit");

    c_stream.next_out = compr.as_mut_ptr();
    c_stream.avail_out = compr.len() as uInt;

    /* At this point, uncompr is still mostly zeroes, so it should compress
     * very well:
     */
    c_stream.next_in = uncompr.as_mut_ptr();
    c_stream.avail_in = uncompr.len() as uInt;
    err = deflate(&mut c_stream, Z_NO_FLUSH);
    CHECK_ERR!(err, "deflate");
    if c_stream.avail_in != 0 {
        eprintln!("deflate not greedy");
        exit(1);
    }

    /* Feed in already compressed data and switch to no compression: */
    deflateParams(&mut c_stream, Z_NO_COMPRESSION, Z_DEFAULT_STRATEGY);
    c_stream.next_in = compr.as_mut_ptr();
    c_stream.avail_in = compr.len() as uInt / 2;
    err = deflate(&mut c_stream, Z_NO_FLUSH);
    CHECK_ERR!(err, "deflate");

    /* Switch back to compressing mode: */
    deflateParams(&mut c_stream, Z_BEST_COMPRESSION, Z_FILTERED);
    c_stream.next_in = uncompr.as_mut_ptr();
    c_stream.avail_in = uncompr.len() as uInt;
    err = deflate(&mut c_stream, Z_NO_FLUSH);
    CHECK_ERR!(err, "deflate");

    err = deflate(&mut c_stream, Z_FINISH);
    if err != Z_STREAM_END {
        eprintln!("deflate should report Z_STREAM_END");
        exit(1);
    }
    err = deflateEnd(&mut c_stream);
    CHECK_ERR!(err, "deflateEnd");
}

/* ===========================================================================
 * Test inflate() with large buffers
 */
unsafe fn test_large_inflate(compr: &mut [Byte], uncompr: &mut [Byte]) {
    let mut err: c_int;
    let mut d_stream: z_stream = std::mem::zeroed(); /* decompression stream */

    strcpy(uncompr, c"garbage");

    d_stream.zalloc = zalloc;
    d_stream.zfree = zfree;
    d_stream.opaque = std::ptr::null_mut();

    d_stream.next_in = compr.as_mut_ptr();
    d_stream.avail_in = compr.len() as uInt;

    err = inflateInit(&mut d_stream);
    CHECK_ERR!(err, "inflateInit");

    loop {
        d_stream.next_out = uncompr.as_mut_ptr(); /* discard the output */
        d_stream.avail_out = uncompr.len() as uInt;
        err = inflate(&mut d_stream, Z_NO_FLUSH);
        if err == Z_STREAM_END {
            break;
        }
        CHECK_ERR!(err, "large inflate");
    }

    err = inflateEnd(&mut d_stream);
    CHECK_ERR!(err, "inflateEnd");

    if d_stream.total_out != (2 * uncompr.len() + compr.len() / 2) as uLong {
        eprintln!("bad large inflate: {}", d_stream.total_out);
        exit(1);
    } else {
        println!("large_inflate(): OK");
    }
}

/* ===========================================================================
 * Test deflate() with full flush
 */
unsafe fn test_flush(compr: &mut [Byte], comprLen: &mut usize) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;
    let len: c_int = hello.count_bytes() as c_int + 1;

    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = std::ptr::null_mut();

    err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    c_stream.next_in = hello.as_ptr() as *mut Bytef;
    c_stream.next_out = compr.as_mut_ptr();
    c_stream.avail_in = 3;
    c_stream.avail_out = *comprLen as uInt;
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

    *comprLen = c_stream.total_out as usize;
}

/* ===========================================================================
 * Test inflateSync()
 */
unsafe fn test_sync(compr: &mut [Byte], uncompr: &mut [Byte]) {
    let mut err: c_int;
    let mut d_stream: z_stream = std::mem::zeroed(); /* decompression stream */

    strcpy(uncompr, c"garbage");

    d_stream.zalloc = zalloc;
    d_stream.zfree = zfree;
    d_stream.opaque = std::ptr::null_mut();

    d_stream.next_in = compr.as_mut_ptr();
    d_stream.avail_in = 2; /* just read the zlib header */

    err = inflateInit(&mut d_stream);
    CHECK_ERR!(err, "inflateInit");

    d_stream.next_out = uncompr.as_mut_ptr();
    d_stream.avail_out = uncompr.len() as uInt;

    inflate(&mut d_stream, Z_NO_FLUSH);
    CHECK_ERR!(err, "inflate");

    d_stream.avail_in = compr.len() as uInt - 2; /* read all compressed data */
    err = inflateSync(&mut d_stream);            /* but skip the damaged part */
    CHECK_ERR!(err, "inflateSync");

    err = inflate(&mut d_stream, Z_FINISH);
    if err != Z_DATA_ERROR {
        eprintln!("inflate should report DATA_ERROR");
        /* Because of incorrect adler32 */
        exit(1);
    }
    err = inflateEnd(&mut d_stream);
    CHECK_ERR!(err, "inflateEnd");

    println!("after inflateSync(): hel{}", string(uncompr).to_string_lossy());
}

/* ===========================================================================
 * Test deflate() with preset dictionary
 */
unsafe fn test_dict_deflate(compr: &mut [Byte]) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;

    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = std::ptr::null_mut();

    err = deflateInit(&mut c_stream, Z_BEST_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    err = deflateSetDictionary(&mut c_stream,
                               dictionary.as_ptr() as *const Bytef, dictionary.count_bytes() as uInt + 1);
    CHECK_ERR!(err, "deflateSetDictionary");

    dictId = c_stream.adler as uLong;
    c_stream.next_out = compr.as_mut_ptr();
    c_stream.avail_out = compr.len() as uInt;

    c_stream.next_in = hello.as_ptr() as *mut Bytef;
    c_stream.avail_in = hello.count_bytes() as uInt + 1;

    err = deflate(&mut c_stream, Z_FINISH);
    if err != Z_STREAM_END {
        eprintln!("deflate should report Z_STREAM_END");
        exit(1);
    }
    err = deflateEnd(&mut c_stream);
    CHECK_ERR!(err, "deflateEnd");
}

/* ===========================================================================
 * Test inflate() with a preset dictionary
 */
unsafe fn test_dict_inflate(compr: &mut [Byte], uncompr: &mut [Byte]) {
    let mut err: c_int;
    let mut d_stream: z_stream = std::mem::zeroed(); /* decompression stream */

    strcpy(uncompr, c"garbage");

    d_stream.zalloc = zalloc;
    d_stream.zfree = zfree;
    d_stream.opaque = std::ptr::null_mut();

    d_stream.next_in = compr.as_mut_ptr();
    d_stream.avail_in = compr.len() as uInt;

    err = inflateInit(&mut d_stream);
    CHECK_ERR!(err, "inflateInit");

    d_stream.next_out = uncompr.as_mut_ptr();
    d_stream.avail_out = uncompr.len() as uInt;

    loop {
        err = inflate(&mut d_stream, Z_NO_FLUSH);
        if err == Z_STREAM_END {
            break;
        }
        if err == Z_NEED_DICT {
            if d_stream.adler as uLong != dictId {
                eprint!("unexpected dictionary");
                exit(1);
            }
            err = inflateSetDictionary(&mut d_stream, dictionary.as_ptr() as *const Bytef,
                                       dictionary.count_bytes() as uInt + 1);
        }
        CHECK_ERR!(err, "inflate with dict");
    }

    err = inflateEnd(&mut d_stream);
    CHECK_ERR!(err, "inflateEnd");

    if string(uncompr) != hello {
        eprintln!("bad inflate with dict");
        exit(1);
    } else {
        println!("inflate with dictionary: {}", string(uncompr).to_string_lossy());
    }
}

/* ===========================================================================
 * Usage:  example [output.gz  [input.gz]]
 */

fn main() {
    let argv: Vec<CString> = std::env::args_os()
        .map(|arg| CString::new(arg.into_encoded_bytes()).unwrap())
        .collect();
    let mut comprLen: usize = 10000 * size_of::<c_int>(); /* don't overflow on MSDOS */
    let uncomprLen: usize = comprLen;
    static myVersion: &CStr = ZLIB_VERSION;
    let mut compr: Vec<Byte> = vec![0; comprLen];
    let mut uncompr: Vec<Byte> = vec![0; uncomprLen];
    /* compr and uncompr are cleared to avoid reading uninitialized
     * data and to ensure that uncompr compresses well.
     */

    unsafe {
        if *zlibVersion() != *myVersion.as_ptr() {
            eprintln!("incompatible zlib version");
            exit(1);

        } else if CStr::from_ptr(zlibVersion()) != ZLIB_VERSION {
            eprintln!("warning: different zlib version");
        }

        println!("zlib version {} = 0x{:04x}, compile flags = 0x{:x}",
            ZLIB_VERSION.to_string_lossy(), ZLIB_VERNUM, zlibCompileFlags());

        #[cfg(not(feature = "z_solo"))]
        {
            test_compress(&mut compr, &mut uncompr);

            test_gzio(
                argv.get(1).map_or(TESTFILE, |arg| arg),
                &mut uncompr,
            );
        }

        test_deflate(&mut compr);
        test_inflate(&mut compr, &mut uncompr);

        test_large_deflate(&mut compr, &mut uncompr);
        test_large_inflate(&mut compr, &mut uncompr);

        test_flush(&mut compr, &mut comprLen);
        test_sync(&mut compr[..comprLen], &mut uncompr);
        comprLen = uncomprLen;

        test_dict_deflate(&mut compr[..comprLen]);
        test_dict_inflate(&mut compr[..comprLen], &mut uncompr);
    }
}
