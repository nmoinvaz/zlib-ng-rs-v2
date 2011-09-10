/* zpipe.rs: example of proper use of zlib's inflate() and deflate()
   Not copyrighted -- provided to the public domain
   Version 1.4  11 December 2005  Mark Adler */

/* Version history:
   1.0  30 Oct 2004  First version
   1.1   8 Nov 2004  Add void casting for unused return values
                     Use switch statement for inflate() return values
   1.2   9 Nov 2004  Add assertions to document zlib guarantees
   1.3   6 Apr 2005  Remove incorrect assertion in inf()
   1.4  11 Dec 2005  Add hack to avoid MSDOS end-of-line conversions
                     Avoid some compiler warnings for input and output buffers
 */

use std::ffi::{c_int, c_uint};
use std::io::{ErrorKind, Read, Write, stderr, stdin, stdout};
use std::process::exit;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use z::zlib::*;

const CHUNK: usize = 16384;

static stdin_error: AtomicBool = AtomicBool::new(false);
static stdout_error: AtomicBool = AtomicBool::new(false);

/* fill the buffer like fread(), return the length and whether the file ended */
fn fread(buf: &mut [u8], source: &mut impl Read) -> Option<(usize, bool)> {
    let mut len = 0;
    while len < buf.len() {
        match source.read(&mut buf[len..]) {
            Ok(0) => return Some((len, true)),
            Ok(n) => len += n,
            Err(err) if err.kind() == ErrorKind::Interrupted => {}
            Err(_) => {
                stdin_error.store(true, Relaxed);
                return None;
            }
        }
    }
    Some((len, false))
}

fn fwrite(buf: &[u8], dest: &mut impl Write) -> bool {
    let ok = dest.write_all(buf).is_ok();
    if !ok {
        stdout_error.store(true, Relaxed);
    }
    ok
}

/* Compress from file source to file dest until EOF on source.
   def() returns Z_OK on success, Z_MEM_ERROR if memory could not be
   allocated for processing, Z_STREAM_ERROR if an invalid compression
   level is supplied, Z_VERSION_ERROR if the version of zlib.rs and the
   version of the library linked do not match, or Z_ERRNO if there is
   an error reading or writing the files. */
unsafe fn def(source: &mut impl Read, dest: &mut impl Write, level: c_int) -> c_int {
    let mut ret: c_int;
    let mut flush: c_int;
    let mut have: usize;
    let mut strm: z_stream = std::mem::zeroed();
    let mut r#in = [0u8; CHUNK];
    let mut out = [0u8; CHUNK];

    /* allocate deflate state */
    strm.zalloc = None;
    strm.zfree = None;
    strm.opaque = std::ptr::null_mut();
    ret = deflateInit(&mut strm, level);
    if ret != Z_OK {
        return ret;
    }

    /* compress until end of file */
    loop {
        let Some((len, eof)) = fread(&mut r#in, source) else {
            let _ = deflateEnd(&mut strm);
            return Z_ERRNO;
        };
        strm.avail_in = len as c_uint;
        flush = if eof { Z_FINISH } else { Z_NO_FLUSH };
        strm.next_in = r#in.as_mut_ptr();

        /* run deflate() on input until output buffer not full, finish
           compression if all of source has been read in */
        loop {
            strm.avail_out = CHUNK as c_uint;
            strm.next_out = out.as_mut_ptr();
            ret = deflate(&mut strm, flush); /* no bad return value */
            assert!(ret != Z_STREAM_ERROR); /* state not clobbered */
            have = CHUNK - strm.avail_out as usize;
            if !fwrite(&out[..have], dest) {
                let _ = deflateEnd(&mut strm);
                return Z_ERRNO;
            }
            if strm.avail_out != 0 {
                break;
            }
        }
        assert!(strm.avail_in == 0); /* all input will be used */

        /* done when last data in file processed */
        if flush == Z_FINISH {
            break;
        }
    }
    assert!(ret == Z_STREAM_END); /* stream will be complete */

    /* clean up and return */
    let _ = deflateEnd(&mut strm);
    Z_OK
}

/* Decompress from file source to file dest until stream ends or EOF.
   inf() returns Z_OK on success, Z_MEM_ERROR if memory could not be
   allocated for processing, Z_DATA_ERROR if the deflate data is
   invalid or incomplete, Z_VERSION_ERROR if the version of zlib.rs and
   the version of the library linked do not match, or Z_ERRNO if there
   is an error reading or writing the files. */
unsafe fn inf(source: &mut impl Read, dest: &mut impl Write) -> c_int {
    let mut ret: c_int;
    let mut have: usize;
    let mut strm: z_stream = std::mem::zeroed();
    let mut r#in = [0u8; CHUNK];
    let mut out = [0u8; CHUNK];

    /* allocate inflate state */
    strm.zalloc = None;
    strm.zfree = None;
    strm.opaque = std::ptr::null_mut();
    strm.avail_in = 0;
    strm.next_in = std::ptr::null_mut();
    ret = inflateInit(&mut strm);
    if ret != Z_OK {
        return ret;
    }

    /* decompress until deflate stream ends or end of file */
    loop {
        let Some((len, _)) = fread(&mut r#in, source) else {
            let _ = inflateEnd(&mut strm);
            return Z_ERRNO;
        };
        strm.avail_in = len as c_uint;
        if strm.avail_in == 0 {
            break;
        }
        strm.next_in = r#in.as_mut_ptr();

        /* run inflate() on input until output buffer not full */
        loop {
            strm.avail_out = CHUNK as c_uint;
            strm.next_out = out.as_mut_ptr();
            ret = inflate(&mut strm, Z_NO_FLUSH);
            assert!(ret != Z_STREAM_ERROR); /* state not clobbered */
            match ret {
                Z_NEED_DICT | Z_DATA_ERROR | Z_MEM_ERROR => {
                    if ret == Z_NEED_DICT {
                        ret = Z_DATA_ERROR;
                    }
                    let _ = inflateEnd(&mut strm);
                    return ret;
                }
                _ => {}
            }
            have = CHUNK - strm.avail_out as usize;
            if !fwrite(&out[..have], dest) {
                let _ = inflateEnd(&mut strm);
                return Z_ERRNO;
            }
            if strm.avail_out != 0 {
                break;
            }
        }

        /* done when inflate() says it's done */
        if ret == Z_STREAM_END {
            break;
        }
    }

    /* clean up and return */
    let _ = inflateEnd(&mut strm);
    if ret == Z_STREAM_END { Z_OK } else { Z_DATA_ERROR }
}

/* report a zlib or i/o error */
fn zerr(ret: c_int) {
    let mut err = stderr();
    let _ = err.write_all(b"zpipe: ");
    match ret {
        Z_ERRNO => {
            if stdin_error.load(Relaxed) {
                eprintln!("error reading stdin");
            }
            if stdout_error.load(Relaxed) {
                eprintln!("error writing stdout");
            }
        }
        Z_STREAM_ERROR => eprintln!("invalid compression level"),
        Z_DATA_ERROR => eprintln!("invalid or incomplete deflate data"),
        Z_MEM_ERROR => eprintln!("out of memory"),
        Z_VERSION_ERROR => eprintln!("zlib version mismatch!"),
        _ => {}
    }
}

/* compress or decompress from stdin to stdout */
fn main() {
    let ret: c_int;
    let argv: Vec<_> = std::env::args_os().collect();

    /* do compression if no arguments */
    if argv.len() == 1 {
        ret = unsafe { def(&mut stdin().lock(), &mut stdout(), Z_DEFAULT_COMPRESSION) };
        if ret != Z_OK {
            zerr(ret);
        }
        exit(ret);
    }
    /* do decompression if -d specified */
    else if argv.len() == 2 && argv[1] == "-d" {
        ret = unsafe { inf(&mut stdin().lock(), &mut stdout()) };
        if ret != Z_OK {
            zerr(ret);
        }
        exit(ret);
    }
    /* otherwise, report usage */
    else {
        eprintln!("zpipe usage: zpipe [-d] < source > dest");
        exit(1);
    }
}
