/* example.rs -- usage example of the zlib compression library
 * Copyright (C) 1995-2006, 2011, 2016 Jean-loup Gailly
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use z::deflate::deflate_state;
use z::zbuild::*;
use z::zlib::*;
use std::ffi::{CStr, CString, c_char, c_int, c_uchar, c_uint, c_ulong, c_void};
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
static mut dictId: c_ulong = 0; /* Adler32 value of the dictionary */

fn strcpy(dest: &mut [c_uchar], source: &CStr) {
    let source = source.to_bytes_with_nul();
    dest[..source.len()].copy_from_slice(source);
}

const TESTFILE: &CStr = c"foo.gz";

fn string(s: &[c_uchar]) -> &CStr {
    CStr::from_bytes_until_nul(s).unwrap()
}



static zalloc: alloc_func = None;
static zfree: free_func = None;

/* ===========================================================================
 * Test compress() and uncompress()
 */
unsafe fn test_compress(compr: &mut [c_uchar], uncompr: &mut [c_uchar]) {
    let mut comprLen: z_size_t = compr.len() as z_size_t;
    let mut uncomprLen: z_size_t = uncompr.len() as z_size_t;
    let mut err: c_int;
    let len: usize = hello.count_bytes() as usize + 1;

    err = compress(compr.as_mut_ptr(), &mut comprLen, hello.as_ptr() as *const c_uchar, len as z_size_t);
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
unsafe fn test_gzio(
    fname: &CStr,
    uncompr: &mut [c_uchar],
) {
    #[cfg(feature = "no_gzcompress")]
    eprintln!("NO_GZCOMPRESS -- gz* functions cannot compress");
    #[cfg(not(feature = "no_gzcompress"))]
    {
        let uncomprLen: z_size_t = uncompr.len() as z_size_t;
        let mut err: c_int = 0;
        let read: usize;
        let len: usize = hello.count_bytes() + 1;
        let mut file: gzFile;
        let mut pos: z_off64_t;
        let comprLen: z_off64_t;

        /* Write gz file with test data */
        file = gzopen(fname.as_ptr(), c"wb".as_ptr());
        if file.is_null() {
            eprintln!("gzopen error");
            exit(1);
        }
        /* Write hello, hello! using gzputs and gzprintf */
        gzputc(file, b'h' as c_int);
        if gzputs(file, c"ello".as_ptr()) != 4 {
            eprintln!("gzputs err: {}", CStr::from_ptr(gzerror(file, &mut err)).to_string_lossy());
            exit(1);
        }
        if gzprintf(file, c", %s!".as_ptr(), c"hello".as_ptr()) != 8 {
            eprintln!("gzprintf err: {}", CStr::from_ptr(gzerror(file, &mut err)).to_string_lossy());
            exit(1);
        }
        /* Write string null-teriminator using gzseek */
        if gzseek(file, 1, SEEK_CUR) < 0 {
            eprintln!("gzseek error, gztell={}", gztell(file));
            exit(1);
        }
        /* Write hello, hello! using gzfwrite using best compression level */
        if gzsetparams(file, Z_BEST_COMPRESSION, Z_DEFAULT_STRATEGY) != Z_OK {
            eprintln!("gzsetparams err: {}", CStr::from_ptr(gzerror(file, &mut err)).to_string_lossy());
            exit(1);
        }
        if gzfwrite(hello.as_ptr() as *const c_void, len, 1, file) == 0 {
            eprintln!("gzfwrite err: {}", CStr::from_ptr(gzerror(file, &mut err)).to_string_lossy());
            exit(1);
        }
        /* Flush compressed bytes to file */
        if gzflush(file, Z_SYNC_FLUSH) != Z_OK {
            eprintln!("gzflush err: {}", CStr::from_ptr(gzerror(file, &mut err)).to_string_lossy());
            exit(1);
        }
        comprLen = gzoffset(file) as z_off64_t;
        if comprLen <= 0 {
            eprintln!("gzoffset err: {}", CStr::from_ptr(gzerror(file, &mut err)).to_string_lossy());
            exit(1);
        }
        gzclose(file);

        /* Open gz file we previously wrote */
        file = gzopen(fname.as_ptr(), c"rb".as_ptr());
        if file.is_null() {
            eprintln!("gzopen error");
            exit(1);
        }
        /* Read uncompressed data - hello, hello! string twice */
        strcpy(uncompr, c"garbages");
        if gzread(file, uncompr.as_mut_ptr() as *mut c_void, uncomprLen as c_uint) != (len + len) as c_int {
            eprintln!("gzread err: {}", CStr::from_ptr(gzerror(file, &mut err)).to_string_lossy());
            exit(1);
        }
        if string(uncompr) != hello {
            eprintln!("bad gzread: {}", string(uncompr).to_string_lossy());
            exit(1);
        } else {
            println!("gzread(): {}", string(uncompr).to_string_lossy());
        }
        /* Check position at the end of the gz file */
        if gzeof(file) != 1 {
            eprintln!("gzeof err: not reporting end of stream");
            exit(1);
        }
        /* Seek backwards mid-string and check char reading with gzgetc and gzungetc */
        pos = gzseek(file, -22, SEEK_CUR) as z_off64_t;
        if pos != 6 || gztell(file) as z_off64_t != pos {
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
        /* Read first hello, hello! string with gzgets */
        strcpy(uncompr, c"garbages");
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
        /* Seek to second hello, hello! string */
        pos = gzseek(file, 14, SEEK_SET) as z_off64_t;
        if pos != 14 || gztell(file) as z_off64_t != pos {
            eprintln!("gzseek error, pos={}, gztell={}", pos, gztell(file));
            exit(1);
        }
        /* Check position not at end of file */
        if gzeof(file) != 0 {
            eprintln!("gzeof err: reporting end of stream");
            exit(1);
        }
        /* Read first hello, hello! string with gzfread */
        strcpy(uncompr, c"garbages");
        read = gzfread(uncompr.as_mut_ptr() as *mut c_void, uncomprLen as usize, 1, file);
        if string(uncompr) != hello {
            eprintln!("bad gzgets");
            exit(1);
        } else {
            println!("gzgets(): {}", string(uncompr).to_string_lossy());
        }
        pos = gzoffset(file) as z_off64_t;
        if pos < 0 || pos != comprLen + 10 {
            eprintln!("gzoffset err: wrong offset at end");
            exit(1);
        }
        /* Trigger an error and clear it with gzclearerr */
        gzfread(uncompr.as_mut_ptr() as *mut c_void, usize::MAX, usize::MAX, file);
        gzerror(file, &mut err);
        if err == 0 {
            eprintln!("gzerror err: no error returned");
            exit(1);
        }
        gzclearerr(file);
        gzerror(file, &mut err);
        if err != 0 {
            eprintln!("gzclearerr err: not zero {}", err);
            exit(1);
        }

        gzclose(file);

        if gzclose(std::ptr::null_mut()) != Z_STREAM_ERROR {
            eprintln!("gzclose unexpected return when handle null");
            exit(1);
        }
        let _ = read;
    }
}

/* ===========================================================================
 * Test deflate() with small buffers
 */
unsafe fn test_deflate(compr: &mut [c_uchar]) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;
    let len: usize = hello.count_bytes() as usize + 1;

    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = std::ptr::null_mut();
    c_stream.total_in = 0;
    c_stream.total_out = 0;

    err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    c_stream.next_in = hello.as_ptr() as *const c_uchar;
    c_stream.next_out = compr.as_mut_ptr();

    while c_stream.total_in as usize != len && (c_stream.total_out as usize) < compr.len() {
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
unsafe fn test_inflate(compr: &mut [c_uchar], uncompr: &mut [c_uchar]) {
    let mut err: c_int;
    let mut d_stream: z_stream = std::mem::zeroed(); /* decompression stream */

    strcpy(uncompr, c"garbage");

    d_stream.zalloc = zalloc;
    d_stream.zfree = zfree;
    d_stream.opaque = std::ptr::null_mut();

    d_stream.next_in = compr.as_ptr();
    d_stream.avail_in = 0;
    d_stream.next_out = uncompr.as_mut_ptr();
    d_stream.total_in = 0;
    d_stream.total_out = 0;

    err = inflateInit(&mut d_stream);
    CHECK_ERR!(err, "inflateInit");

    while (d_stream.total_out as usize) < uncompr.len() && (d_stream.total_in as usize) < compr.len() {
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

static mut diff: c_uint = 0;

/* ===========================================================================
 * Test deflate() with large buffers and dynamic change of compression level
 */
unsafe fn test_large_deflate(compr: &mut [c_uchar], uncompr: &mut [c_uchar], zng_params: bool) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;
    #[cfg(not(feature = "zlib_compat"))]
    let mut level: c_int = -1;
    #[cfg(not(feature = "zlib_compat"))]
    let mut strategy: c_int = -1;
    #[cfg(not(feature = "zlib_compat"))]
    let mut params: [zng_deflate_param_value; 2] = std::mem::zeroed();

    #[cfg(not(feature = "zlib_compat"))]
    {
        params[0].param = Z_DEFLATE_LEVEL;
        params[0].buf = &raw mut level as *mut c_void;
        params[0].size = size_of_val(&level);

        params[1].param = Z_DEFLATE_STRATEGY;
        params[1].buf = &raw mut strategy as *mut c_void;
        params[1].size = size_of_val(&strategy);
    }

    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = std::ptr::null_mut();

    err = deflateInit(&mut c_stream, Z_BEST_SPEED);
    CHECK_ERR!(err, "deflateInit");

    c_stream.next_out = compr.as_mut_ptr();
    c_stream.avail_out = compr.len() as c_uint;

    /* At this point, uncompr is still mostly zeroes, so it should compress
     * very well:
     */
    c_stream.next_in = uncompr.as_ptr();
    c_stream.avail_in = uncompr.len() as c_uint;
    err = deflate(&mut c_stream, Z_NO_FLUSH);
    CHECK_ERR!(err, "deflate");
    if c_stream.avail_in != 0 {
        eprintln!("deflate not greedy");
        exit(1);
    }

    /* Feed in already compressed data and switch to no compression: */
    if zng_params {
        #[cfg(not(feature = "zlib_compat"))]
        {
            zng_deflateGetParams(&mut c_stream, params.as_mut_ptr(), params.len());
            if level != Z_BEST_SPEED {
                eprintln!("Expected compression level Z_BEST_SPEED, got {}", level);
                exit(1);
            }
            if strategy != Z_DEFAULT_STRATEGY {
                eprintln!("Expected compression strategy Z_DEFAULT_STRATEGY, got {}", strategy);
                exit(1);
            }
            level = Z_NO_COMPRESSION;
            strategy = Z_DEFAULT_STRATEGY;
            zng_deflateSetParams(&mut c_stream, params.as_mut_ptr(), params.len());
        }
        #[cfg(feature = "zlib_compat")]
        {
            eprintln!("test_large_deflate() called with zng_params=1 in compat mode");
            exit(1);
        }
    } else {
        deflateParams(&mut c_stream, Z_NO_COMPRESSION, Z_DEFAULT_STRATEGY);
    }
    c_stream.next_in = compr.as_ptr();
    diff = c_stream.next_out.offset_from(compr.as_ptr()) as c_uint;
    c_stream.avail_in = diff;
    err = deflate(&mut c_stream, Z_NO_FLUSH);
    CHECK_ERR!(err, "deflate");

    /* Switch back to compressing mode: */
    if zng_params {
        #[cfg(not(feature = "zlib_compat"))]
        {
            level = -1;
            strategy = -1;
            zng_deflateGetParams(&mut c_stream, params.as_mut_ptr(), params.len());
            if level != Z_NO_COMPRESSION {
                eprintln!("Expected compression level Z_NO_COMPRESSION, got {}", level);
                exit(1);
            }
            if strategy != Z_DEFAULT_STRATEGY {
                eprintln!("Expected compression strategy Z_DEFAULT_STRATEGY, got {}", strategy);
                exit(1);
            }
            level = Z_BEST_COMPRESSION;
            strategy = Z_FILTERED;
            zng_deflateSetParams(&mut c_stream, params.as_mut_ptr(), params.len());
        }
        #[cfg(feature = "zlib_compat")]
        {
            eprintln!("test_large_deflate() called with zng_params=1 in compat mode");
            exit(1);
        }
    } else {
        deflateParams(&mut c_stream, Z_BEST_COMPRESSION, Z_FILTERED);
    }
    c_stream.next_in = uncompr.as_ptr();
    c_stream.avail_in = uncompr.len() as c_uint;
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
unsafe fn test_large_inflate(compr: &mut [c_uchar], uncompr: &mut [c_uchar]) {
    let mut err: c_int;
    let mut d_stream: z_stream = std::mem::zeroed(); /* decompression stream */

    strcpy(uncompr, c"garbage");

    d_stream.zalloc = zalloc;
    d_stream.zfree = zfree;
    d_stream.opaque = std::ptr::null_mut();

    d_stream.next_in = compr.as_ptr();
    d_stream.avail_in = compr.len() as c_uint;
    d_stream.total_in = 0;
    d_stream.total_out = 0;

    err = inflateInit(&mut d_stream);
    CHECK_ERR!(err, "inflateInit");

    loop {
        d_stream.next_out = uncompr.as_mut_ptr(); /* discard the output */
        d_stream.avail_out = uncompr.len() as c_uint;
        err = inflate(&mut d_stream, Z_NO_FLUSH);
        if err == Z_STREAM_END {
            break;
        }
        CHECK_ERR!(err, "large inflate");
    }

    err = inflateEnd(&mut d_stream);
    CHECK_ERR!(err, "inflateEnd");

    if d_stream.total_out as usize != 2 * uncompr.len() + diff as usize {
        eprintln!("bad large inflate: {}", d_stream.total_out);
        exit(1);
    } else {
        println!("large_inflate(): OK");
    }
}

/* ===========================================================================
 * Test deflate() with full flush
 */
unsafe fn test_flush(compr: &mut [c_uchar], comprLen: &mut z_size_t) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;
    let len: c_int = hello.count_bytes() as c_int + 1;

    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = std::ptr::null_mut();

    err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    c_stream.next_in = hello.as_ptr() as *const c_uchar;
    c_stream.next_out = compr.as_mut_ptr();
    c_stream.avail_in = 3;
    c_stream.avail_out = *comprLen as c_uint;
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

    *comprLen = c_stream.total_out as z_size_t;
}

/* ===========================================================================
 * Test inflateSync()
 */
unsafe fn test_sync(compr: &mut [c_uchar], uncompr: &mut [c_uchar]) {
    let mut err: c_int;
    let mut d_stream: z_stream = std::mem::zeroed(); /* decompression stream */

    strcpy(uncompr, c"garbage");

    d_stream.zalloc = zalloc;
    d_stream.zfree = zfree;
    d_stream.opaque = std::ptr::null_mut();

    d_stream.next_in = compr.as_ptr();
    d_stream.avail_in = 2; /* just read the zlib header */

    err = inflateInit(&mut d_stream);
    CHECK_ERR!(err, "inflateInit");

    d_stream.next_out = uncompr.as_mut_ptr();
    d_stream.avail_out = uncompr.len() as c_uint;

    err = inflate(&mut d_stream, Z_NO_FLUSH);
    CHECK_ERR!(err, "inflate");

    d_stream.avail_in = compr.len() as c_uint - 2; /* read all compressed data */
    err = inflateSync(&mut d_stream);            /* but skip the damaged part */
    CHECK_ERR!(err, "inflateSync");

    err = inflate(&mut d_stream, Z_FINISH);
    if err != Z_STREAM_END {
        eprintln!("inflate should report Z_STREAM_END");
        exit(1);
    }
    err = inflateEnd(&mut d_stream);
    CHECK_ERR!(err, "inflateEnd");

    println!("after inflateSync(): hel{}", string(uncompr).to_string_lossy());
}

/* ===========================================================================
 * Test deflate() with preset dictionary
 */
unsafe fn test_dict_deflate(compr: &mut [c_uchar]) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;

    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = std::ptr::null_mut();
    c_stream.adler = 0;

    err = deflateInit(&mut c_stream, Z_BEST_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    err = deflateSetDictionary(&mut c_stream,
                               dictionary.as_ptr() as *const c_uchar, dictionary.count_bytes() as c_uint + 1);
    CHECK_ERR!(err, "deflateSetDictionary");

    dictId = c_stream.adler as c_ulong;
    c_stream.next_out = compr.as_mut_ptr();
    c_stream.avail_out = compr.len() as c_uint;

    c_stream.next_in = hello.as_ptr() as *const c_uchar;
    c_stream.avail_in = hello.count_bytes() as c_uint + 1;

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
unsafe fn test_dict_inflate(compr: &mut [c_uchar], uncompr: &mut [c_uchar]) {
    let mut err: c_int;
    let mut check_dictionary: [u8; 10] = [0; 10];
    let mut check_dictionary_len: u32 = 0;
    let mut d_stream: z_stream = std::mem::zeroed(); /* decompression stream */

    strcpy(uncompr, c"garbage garbage garbage");

    d_stream.zalloc = zalloc;
    d_stream.zfree = zfree;
    d_stream.opaque = std::ptr::null_mut();
    d_stream.adler = 0;
    d_stream.next_in = compr.as_ptr();
    d_stream.avail_in = compr.len() as c_uint;

    err = inflateInit(&mut d_stream);
    CHECK_ERR!(err, "inflateInit");

    d_stream.next_out = uncompr.as_mut_ptr();
    d_stream.avail_out = uncompr.len() as c_uint;

    loop {
        err = inflate(&mut d_stream, Z_NO_FLUSH);
        if err == Z_STREAM_END {
            break;
        }
        if err == Z_NEED_DICT {
            if d_stream.adler as c_ulong != dictId {
                eprint!("unexpected dictionary");
                exit(1);
            }
            err = inflateSetDictionary(&mut d_stream, dictionary.as_ptr() as *const c_uchar,
                                       dictionary.count_bytes() as c_uint + 1);
        }
        CHECK_ERR!(err, "inflate with dict");
    }

    err = inflateGetDictionary(&mut d_stream, std::ptr::null_mut(), &mut check_dictionary_len);
    CHECK_ERR!(err, "inflateGetDictionary");
    if check_dictionary_len as usize != dictionary.count_bytes() + 1 {
        eprintln!("bad dictionary length");
        exit(1);
    }

    err = inflateGetDictionary(&mut d_stream, check_dictionary.as_mut_ptr(), &mut check_dictionary_len);
    CHECK_ERR!(err, "inflateGetDictionary");
    if check_dictionary[..dictionary.count_bytes() + 1] != *dictionary.to_bytes_with_nul() {
        eprintln!("bad dictionary");
        exit(1);
    }

    err = inflateEnd(&mut d_stream);
    CHECK_ERR!(err, "inflateEnd");

    if uncompr[..hello.count_bytes() + 1] != *hello.to_bytes_with_nul() {
        eprintln!("bad inflate with dict");
        exit(1);
    } else {
        println!("inflate with dictionary: {}", string(uncompr).to_string_lossy());
    }
}

/* ===========================================================================
 * Test deflateBound() with small buffers
 */
unsafe fn test_deflate_bound() {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;
    let len: c_uint = hello.count_bytes() as c_uint + 1;
    let estimateLen: c_int;
    let mut outBuf: Vec<c_uchar>;

    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = std::ptr::null_mut();
    c_stream.avail_in = len;
    c_stream.next_in = hello.as_ptr() as *const c_uchar;
    c_stream.avail_out = 0;
    c_stream.next_out = std::ptr::null_mut();

    err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    /* calculate actual output length and update structure */
    estimateLen = deflateBound(&mut c_stream, len as _) as c_int;
    outBuf = vec![0; estimateLen as usize];

    /* update zlib configuration */
    c_stream.avail_out = estimateLen as c_uint;
    c_stream.next_out = outBuf.as_mut_ptr();

    /* do the compression */
    err = deflate(&mut c_stream, Z_FINISH);
    if err == Z_STREAM_END {
        println!("deflateBound(): OK");
    } else {
        CHECK_ERR!(err, "deflate");
    }

    err = deflateEnd(&mut c_stream);
    CHECK_ERR!(err, "deflateEnd");
}

/* ===========================================================================
 * Test deflateCopy() with small buffers
 */
unsafe fn test_deflate_copy(compr: &mut [c_uchar]) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut c_stream_copy: z_stream = std::mem::zeroed();
    let mut err: c_int;
    let len: usize = hello.count_bytes() + 1;

    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = std::ptr::null_mut();

    err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    c_stream.next_in = hello.as_ptr() as *const c_uchar;
    c_stream.next_out = compr.as_mut_ptr();

    while c_stream.total_in as usize != len && (c_stream.total_out as usize) < compr.len() {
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

    err = deflateCopy(&mut c_stream_copy, &mut c_stream);
    CHECK_ERR!(err, "deflate_copy");

    if (*(c_stream.state as *mut deflate_state)).status == (*(c_stream_copy.state as *mut deflate_state)).status {
        println!("deflate_copy(): OK");
    }

    err = deflateEnd(&mut c_stream);
    CHECK_ERR!(err, "deflateEnd original");

    err = deflateEnd(&mut c_stream_copy);
    CHECK_ERR!(err, "deflateEnd copy");
}

/* ===========================================================================
 * Test deflateGetDictionary() with small buffers
 */
unsafe fn test_deflate_get_dict(compr: &mut [c_uchar]) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;
    let mut dictNew: Vec<c_uchar>;
    let mut dictLen: c_uint;

    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = std::ptr::null_mut();

    err = deflateInit(&mut c_stream, Z_BEST_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    c_stream.next_out = compr.as_mut_ptr();
    c_stream.avail_out = compr.len() as c_uint;

    c_stream.next_in = hello.as_ptr() as *const c_uchar;
    c_stream.avail_in = hello.count_bytes() as c_uint + 1;

    err = deflate(&mut c_stream, Z_FINISH);

    if err != Z_STREAM_END {
        eprintln!("deflate should report Z_STREAM_END");
        exit(1);
    }

    dictNew = vec![0; 256];
    dictLen = 0;
    err = deflateGetDictionary(&mut c_stream, dictNew.as_mut_ptr(), &mut dictLen);

    CHECK_ERR!(err, "deflateGetDictionary");
    if err == Z_OK {
        println!("deflateGetDictionary(): {}", string(&dictNew).to_string_lossy());
    }

    err = deflateEnd(&mut c_stream);
    CHECK_ERR!(err, "deflateEnd");
}

/* ===========================================================================
 * Test deflatePending() with small buffers
 */
unsafe fn test_deflate_pending(compr: &mut [c_uchar]) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;
    let mut bits: c_int = 0;
    let mut ped: c_uint = 0;
    let len: usize = hello.count_bytes() + 1;


    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = std::ptr::null_mut();

    err = deflateInit(&mut c_stream, Z_DEFAULT_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    c_stream.next_in = hello.as_ptr() as *const c_uchar;
    c_stream.next_out = compr.as_mut_ptr();

    while c_stream.total_in as usize != len && (c_stream.total_out as usize) < compr.len() {
        c_stream.avail_out = 1; /* force small buffers */
        c_stream.avail_in = 1;
        err = deflate(&mut c_stream, Z_NO_FLUSH);
        CHECK_ERR!(err, "deflate");
    }

    err = deflatePending(&mut c_stream, &mut ped, &mut bits);
    CHECK_ERR!(err, "deflatePending");

    if bits >= 0 && bits <= 7 {
        println!("deflatePending(): OK");
    } else {
        println!("deflatePending(): error");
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
 * Test deflatePrime() wrapping gzip around deflate stream
 */
unsafe fn test_deflate_prime(compr: &mut [c_uchar], uncompr: &mut [c_uchar]) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut d_stream: z_stream = std::mem::zeroed(); /* decompression stream */
    let mut err: c_int;
    let len: usize = hello.count_bytes() + 1;
    let crc: u32;


    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = std::ptr::null_mut();

    /* Raw deflate windowBits is -15 */
    err = deflateInit2(&mut c_stream, Z_DEFAULT_COMPRESSION, Z_DEFLATED, -MAX_WBITS, 8, Z_DEFAULT_STRATEGY);
    CHECK_ERR!(err, "deflateInit2");

    /* Gzip magic number */
    err = deflatePrime(&mut c_stream, 16, 0x8b1f);
    CHECK_ERR!(err, "deflatePrime");
    /* Gzip compression method (deflate) */
    err = deflatePrime(&mut c_stream, 8, 0x08);
    CHECK_ERR!(err, "deflatePrime");
    /* Gzip flags (one byte, using two odd bit calls) */
    err = deflatePrime(&mut c_stream, 3, 0x0);
    CHECK_ERR!(err, "deflatePrime");
    err = deflatePrime(&mut c_stream, 5, 0x0);
    CHECK_ERR!(err, "deflatePrime");
    /* Gzip modified time */
    err = deflatePrime(&mut c_stream, 32, 0x0);
    CHECK_ERR!(err, "deflatePrime");
    /* Gzip extra flags */
    err = deflatePrime(&mut c_stream, 8, 0x0);
    CHECK_ERR!(err, "deflatePrime");
    /* Gzip operating system */
    err = deflatePrime(&mut c_stream, 8, 255);
    CHECK_ERR!(err, "deflatePrime");

    c_stream.next_in = hello.as_ptr() as *const c_uchar;
    c_stream.avail_in = len as u32;
    c_stream.next_out = compr.as_mut_ptr();
    c_stream.avail_out = compr.len() as u32;

    err = deflate(&mut c_stream, Z_FINISH);
    if err != Z_STREAM_END {
        CHECK_ERR!(err, "deflate");
    }

    /* Gzip uncompressed data crc32 */
    crc = crc32(0, hello.as_ptr() as *const c_uchar, len as u32) as u32;
    err = deflatePrime(&mut c_stream, 32, crc as i32);
    CHECK_ERR!(err, "deflatePrime");
    /* Gzip uncompressed data length */
    err = deflatePrime(&mut c_stream, 32, len as i32);
    CHECK_ERR!(err, "deflatePrime");

    err = deflateEnd(&mut c_stream);
    CHECK_ERR!(err, "deflateEnd");

    d_stream.zalloc = zalloc;
    d_stream.zfree = zfree;
    d_stream.opaque = std::ptr::null_mut();

    d_stream.next_in = compr.as_ptr();
    d_stream.avail_in = c_stream.total_out as u32;
    d_stream.next_out = uncompr.as_mut_ptr();
    d_stream.avail_out = uncompr.len() as u32;
    d_stream.total_in = 0;
    d_stream.total_out = 0;

    /* Inflate with gzip header */
    err = inflateInit2(&mut d_stream, MAX_WBITS + 32);
    CHECK_ERR!(err, "inflateInit");

    err = inflate(&mut d_stream, Z_FINISH);
    if err != Z_BUF_ERROR {
        CHECK_ERR!(err, "inflate");
    }

    err = inflateEnd(&mut d_stream);
    CHECK_ERR!(err, "inflateEnd");

    if string(uncompr) != hello {
        eprintln!("bad deflatePrime");
        exit(1);
    }

    if err == Z_OK {
        println!("deflatePrime(): OK");
    }
}

/* ===========================================================================
 * Test deflateSetHeader() with small buffers
 */
unsafe fn test_deflate_set_header(compr: &mut [c_uchar]) {
    let mut head: gz_header = std::mem::zeroed();
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;
    let len: usize = hello.count_bytes() + 1;


    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = std::ptr::null_mut();

    /* gzip */
    err = deflateInit2(&mut c_stream, Z_DEFAULT_COMPRESSION, Z_DEFLATED, MAX_WBITS + 16, 8, Z_DEFAULT_STRATEGY);
    CHECK_ERR!(err, "deflateInit2");

    head.text = 1;
    head.comment = c"comment".as_ptr() as *mut u8;
    head.name = c"name".as_ptr() as *mut u8;
    head.hcrc = 1;
    head.extra = c"extra".as_ptr() as *mut u8;
    head.extra_len = CStr::from_ptr(head.extra as *const c_char).count_bytes() as u32;

    err = deflateSetHeader(&mut c_stream, &mut head);
    CHECK_ERR!(err, "deflateSetHeader");
    if err == Z_OK {
        println!("deflateSetHeader(): OK");
    }
    deflateBound(&mut c_stream, compr.len() as _);

    c_stream.next_in = hello.as_ptr() as *const c_uchar;
    c_stream.next_out = compr.as_mut_ptr();

    while c_stream.total_in as usize != len && (c_stream.total_out as usize) < compr.len() {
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
 * Test deflateTune() with small buffers
 */
unsafe fn test_deflate_tune(compr: &mut [c_uchar]) {
    let mut c_stream: z_stream = std::mem::zeroed(); /* compression stream */
    let mut err: c_int;
    let good_length: c_int = 3;
    let max_lazy: c_int = 5;
    let nice_length: c_int = 18;
    let max_chain: c_int = 6;
    let len: usize = hello.count_bytes() + 1;


    c_stream.zalloc = zalloc;
    c_stream.zfree = zfree;
    c_stream.opaque = std::ptr::null_mut();

    err = deflateInit(&mut c_stream, Z_BEST_COMPRESSION);
    CHECK_ERR!(err, "deflateInit");

    err = deflateTune(&mut c_stream, good_length, max_lazy, nice_length, max_chain);
    CHECK_ERR!(err, "deflateTune");
    if err == Z_OK {
        println!("deflateTune(): OK");
    }

    c_stream.next_in = hello.as_ptr() as *const c_uchar;
    c_stream.next_out = compr.as_mut_ptr();

    while c_stream.total_in as usize != len && (c_stream.total_out as usize) < compr.len() {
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
 * Usage:  example [output.gz  [input.gz]]
 */
fn main() {
    let argv: Vec<CString> = std::env::args_os()
        .map(|arg| CString::new(arg.into_encoded_bytes()).unwrap())
        .collect();
    let mut comprLen: z_size_t = 10000 * size_of::<c_int>() as z_size_t; /* don't overflow on MSDOS */
    let uncomprLen: z_size_t = comprLen;
    static myVersion: &CStr = z::PREFIX2!(VERSION);
    let mut compr: Vec<c_uchar> = vec![0; comprLen as usize];
    let mut uncompr: Vec<c_uchar> = vec![0; uncomprLen as usize];
    /* compr and uncompr are cleared to avoid reading uninitialized
     * data and to ensure that uncompr compresses well.
     */

    unsafe {
        if *zVersion() != *myVersion.as_ptr() {
            eprintln!("incompatible zlib version");
            exit(1);

        } else if CStr::from_ptr(zVersion()) != z::PREFIX2!(VERSION) {
            eprintln!("warning: different zlib version");
        }

        println!("zlib-ng version {} = 0x{:08x}, compile flags = 0x{:x}",
            ZLIBNG_VERSION.to_string_lossy(), ZLIBNG_VERNUM, zlibCompileFlags());

        test_compress(&mut compr, &mut uncompr);

        test_gzio(
            argv.get(1).map_or(TESTFILE, |arg| arg),
            &mut uncompr,
        );

        test_deflate(&mut compr);
        test_inflate(&mut compr, &mut uncompr);

        test_large_deflate(&mut compr, &mut uncompr, false);
        test_large_inflate(&mut compr, &mut uncompr);

        #[cfg(not(feature = "zlib_compat"))]
        {
            test_large_deflate(&mut compr, &mut uncompr, true);
            test_large_inflate(&mut compr, &mut uncompr);
        }

        test_flush(&mut compr, &mut comprLen);
        test_sync(&mut compr[..comprLen as usize], &mut uncompr);
        comprLen = uncomprLen;

        test_dict_deflate(&mut compr[..comprLen as usize]);
        test_dict_inflate(&mut compr[..comprLen as usize], &mut uncompr);

        test_deflate_bound();
        test_deflate_copy(&mut compr[..comprLen as usize]);
        test_deflate_get_dict(&mut compr[..comprLen as usize]);
        test_deflate_set_header(&mut compr[..comprLen as usize]);
        test_deflate_tune(&mut compr[..comprLen as usize]);
        test_deflate_pending(&mut compr[..comprLen as usize]);
        test_deflate_prime(&mut compr[..comprLen as usize], &mut uncompr);
    }
}
