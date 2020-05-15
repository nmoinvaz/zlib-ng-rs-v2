/* Compresses a user-specified number of chunks from stdin into stdout as a single gzip stream.
 * Each chunk is compressed with a user-specified level.
 */

use std::env::args;
use std::ffi::{c_int, c_uint, c_ulong};
use std::io::{Read, Write, stdin, stdout};
use std::mem::zeroed;
use std::process::ExitCode;
use z::zlib::*;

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

fn read_all(buf: &mut [u8]) -> bool {
    let mut total_read = 0;
    while total_read < buf.len() {
        let n_read = match stdin().read(&mut buf[total_read..]) {
            Ok(n) => n,
            Err(err) => {
                eprintln!("fread\n: {}", err);
                return false;
            }
        };
        if n_read == 0 {
            eprintln!("Premature EOF");
            return false;
        }
        total_read += n_read;
    }
    true
}

fn write_all(buf: &[u8]) -> bool {
    if let Err(err) = stdout().write_all(buf) {
        eprintln!("fwrite\n: {}", err);
        return false;
    }
    true
}

unsafe fn compress_chunk(strm: &mut z_stream, level: c_int, size: c_int, last: bool) -> bool {
    let mut err: c_int = 0;
    let compsize: c_ulong;
    let mut buf: Vec<u8>;

    err = deflateParams(strm, level, Z_DEFAULT_STRATEGY);
    if err != Z_OK {
        eprintln!("deflateParams() failed with code {}", err);
        return false;
    }

    compsize = 100 + 2 * deflateBound(strm, size as c_ulong);
    buf = vec![0; size as usize + compsize as usize];
    let (input, output) = buf.split_at_mut(size as usize);
    if !read_all(input) {
        return false;
    }

    strm.next_in = input.as_ptr();
    strm.avail_in = size as c_uint;
    strm.next_out = output.as_mut_ptr();
    strm.avail_out = compsize as c_uint;

    err = deflate(strm, if last { Z_FINISH } else { Z_SYNC_FLUSH });
    if (!last && err != Z_OK) || (last && err != Z_STREAM_END) {
        eprintln!("deflate() failed with code {}", err);
        return false;
    }
    if strm.avail_in != 0 {
        eprintln!("deflate() did not consume {} bytes of input", strm.avail_in);
        return false;
    }
    write_all(&output[..compsize as usize - strm.avail_out as usize])
}

/* ===========================================================================
 * Usage:  switchlevels level1 size1 [level2 size2 ...]
 */

fn main() -> ExitCode {
    let argv: Vec<c_int> = args().map(|arg| arg.parse().unwrap_or(0)).collect();
    let mut ret = ExitCode::FAILURE;
    set_binary_mode(0);
    set_binary_mode(1);
    unsafe {
        let mut err: c_int = 0;
        let mut strm: z_stream = zeroed();

        err = deflateInit2(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, MAX_WBITS + 16, 8, Z_DEFAULT_STRATEGY);
        if err != Z_OK {
            eprintln!("deflateInit() failed with code {}", err);
            return ret;
        }
        'deflate_end: {
            let mut i = 1;
            while i + 1 < argv.len() {
                let level = argv[i];
                let size = argv[i + 1];
                if !compress_chunk(&mut strm, level, size, i + 3 >= argv.len()) {
                    break 'deflate_end;
                }
                i += 2;
            }
            ret = ExitCode::SUCCESS;
        }
        deflateEnd(&mut strm);
    }
    ret
}
