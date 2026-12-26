/* minideflate.rs -- test deflate/inflate under specific conditions
 * Copyright (C) 2020 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use std::env::args_os;
use std::ffi::{OsString, c_int};
use std::fs::{File, remove_file};
use std::io::{Read, Write, stdin, stdout};
use std::mem::zeroed;
use std::process::exit;
use std::ptr::null_mut;
use std::slice;
use util_shared::{GZBUFSIZE, MAXPATHLEN, STDIN, STDOUT, sanitize_path, set_binary_mode};
use z::zutil::*;

mod util_shared;

macro_rules! CHECK_ERR {
    ($err:expr, $msg:expr) => {
        if $err != Z_OK {
            eprintln!("{} error: {}", $msg, $err);
            exit(1);
        }
    };
}

fn malloc(size: i32) -> Option<Vec<u8>> {
    let size = usize::try_from(size).ok()?;
    let mut buf = Vec::new();
    buf.try_reserve_exact(size).ok()?;
    buf.resize(size, 0);
    Some(buf)
}

/* Returns less than asked for only at the end of the file or after an error. */
fn fread(buf: &mut [u8], file: &mut dyn Read) -> usize {
    let mut total = 0;
    while total < buf.len() {
        match file.read(&mut buf[total..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => total += n,
        }
    }
    total
}

unsafe fn fwrite(buf: *const u8, size: usize, file: &mut dyn Write) {
    let _ = file.write_all(slice::from_raw_parts(buf, size));
}

/* ===========================================================================
 * deflate() using specialized parameters
 */
unsafe fn deflate_params(fin: &mut dyn Read, fout: &mut dyn Write, read_buf_size: i32, write_buf_size: i32, level: i32,
    window_bits: i32, mem_level: i32, strategy: i32, flush: i32) {
    let mut c_stream: z_stream = zeroed(); /* compression stream */
    let mut read: i32;
    let mut err: c_int;

    let Some(mut read_buf) = malloc(read_buf_size) else {
        eprintln!("failed to create read buffer ({})", read_buf_size);
        return;
    };
    let Some(mut write_buf) = malloc(write_buf_size) else {
        eprintln!("failed to create write buffer ({})", write_buf_size);
        return;
    };
    let write_buf: *mut u8 = write_buf.as_mut_ptr();

    c_stream.zalloc = None;
    c_stream.zfree = None;
    c_stream.opaque = null_mut();
    c_stream.total_in = 0;
    c_stream.total_out = 0;
    c_stream.next_out = write_buf;
    c_stream.avail_out = write_buf_size as u32;

    err = deflateInit2(&mut c_stream, level, Z_DEFLATED, window_bits, mem_level, strategy);
    CHECK_ERR!(err, "deflateInit2");

    /* Process input using our read buffer and flush type,
     * output to stdout only once write buffer is full */
    loop {
        read = fread(&mut read_buf, fin) as i32;
        if read <= 0 {
            break;
        }

        c_stream.next_in = read_buf.as_ptr();
        c_stream.avail_in = read as u32;

        loop {
            err = deflate(&mut c_stream, flush);
            if err == Z_STREAM_END {
                break;
            }
            CHECK_ERR!(err, "deflate");

            if c_stream.next_out == write_buf.wrapping_add(write_buf_size as usize) {
                fwrite(write_buf, write_buf_size as usize, fout);
                c_stream.next_out = write_buf;
                c_stream.avail_out = write_buf_size as u32;
            }
            if c_stream.next_in >= read_buf.as_ptr().add(read as usize) {
                break;
            }
        }
        /* End of the file or a read error */
        if (read as usize) < read_buf.len() {
            break;
        }
        if err != Z_OK {
            break;
        }
    }

    /* Finish the stream if necessary */
    if flush != Z_FINISH {
        c_stream.avail_in = 0;
        loop {
            if c_stream.next_out == write_buf.wrapping_add(write_buf_size as usize) {
                fwrite(write_buf, write_buf_size as usize, fout);
                c_stream.next_out = write_buf;
                c_stream.avail_out = write_buf_size as u32;
            }

            err = deflate(&mut c_stream, Z_FINISH);
            if err == Z_STREAM_END {
                break;
            }
            CHECK_ERR!(err, "deflate");
        }
    }

    /* Output remaining data in write buffer */
    if c_stream.next_out != write_buf {
        fwrite(write_buf, c_stream.next_out.offset_from(write_buf) as usize, fout);
    }

    err = deflateEnd(&mut c_stream);
    CHECK_ERR!(err, "deflateEnd");
}

/* ===========================================================================
 * inflate() using specialized parameters
 */
unsafe fn inflate_params(fin: &mut dyn Read, fout: &mut dyn Write, read_buf_size: i32, write_buf_size: i32, window_bits: i32,
    flush: i32) {
    let mut d_stream: z_stream = zeroed(); /* decompression stream */
    let mut read: i32;
    let mut err: c_int;


    let Some(mut read_buf) = malloc(read_buf_size) else {
        eprintln!("failed to create read buffer ({})", read_buf_size);
        return;
    };
    let Some(mut write_buf) = malloc(write_buf_size) else {
        eprintln!("failed to create write buffer ({})", write_buf_size);
        return;
    };
    let write_buf: *mut u8 = write_buf.as_mut_ptr();

    d_stream.zalloc = None;
    d_stream.zfree = None;
    d_stream.opaque = null_mut();
    d_stream.total_in = 0;
    d_stream.total_out = 0;
    d_stream.next_out = write_buf;
    d_stream.avail_out = write_buf_size as u32;

    err = inflateInit2(&mut d_stream, window_bits);
    CHECK_ERR!(err, "inflateInit2");

    /* Process input using our read buffer and flush type,
     * output to stdout only once write buffer is full */
    loop {
        read = fread(&mut read_buf, fin) as i32;
        if read <= 0 {
            break;
        }

        d_stream.next_in = read_buf.as_ptr();
        d_stream.avail_in = read as u32;

        loop {
            err = inflate(&mut d_stream, flush);

            /* Ignore Z_BUF_ERROR if we are finishing and read buffer size is
             * purposefully limited */
            if flush == Z_FINISH && err == Z_BUF_ERROR && read_buf_size != GZBUFSIZE {
                err = Z_OK;
            }

            if err == Z_STREAM_END {
                break;
            }
            CHECK_ERR!(err, "inflate");

            if d_stream.next_out == write_buf.wrapping_add(write_buf_size as usize) {
                fwrite(write_buf, write_buf_size as usize, fout);
                d_stream.next_out = write_buf;
                d_stream.avail_out = write_buf_size as u32;
            }
            if d_stream.next_in >= read_buf.as_ptr().add(read as usize) {
                break;
            }
        }
        if err != Z_OK {
            break;
        }
    }

    /* Finish the stream if necessary */
    if flush != Z_FINISH {
        d_stream.avail_in = 0;
        loop {
            if d_stream.next_out == write_buf.wrapping_add(write_buf_size as usize) {
                fwrite(write_buf, write_buf_size as usize, fout);
                d_stream.next_out = write_buf;
                d_stream.avail_out = write_buf_size as u32;
            }

            err = inflate(&mut d_stream, Z_FINISH);
            if err == Z_STREAM_END {
                break;
            }
            CHECK_ERR!(err, "inflate");
        }
    }

    /* Output remaining data in write buffer */
    if d_stream.next_out != write_buf {
        fwrite(write_buf, d_stream.next_out.offset_from(write_buf) as usize, fout);
    }

    err = inflateEnd(&mut d_stream);
    CHECK_ERR!(err, "inflateEnd");
}

fn show_help() {
    print!(concat!("Usage: minideflate [-c][-d][-k] [-f|-h|-R|-F] [-m level] [-r/-t size] [-s flush] [-w bits] [-0 to -9] [input file]\n\n",
        "  -c : write to standard output\n",
        "  -d : decompress\n",
        "  -k : keep input file\n",
        "  -f : compress with Z_FILTERED\n",
        "  -h : compress with Z_HUFFMAN_ONLY\n",
        "  -R : compress with Z_RLE\n",
        "  -F : compress with Z_FIXED\n",
        "  -m : memory level (1 to 8)\n",
        "  -w : window bits..\n",
        "     :   -1 to -15 for raw deflate\n",
        "     :    0 to  15 for deflate (adler32)\n",
        "     :   16 to  31 for gzip (crc32)\n",
        "  -s : flush type (0 to 5)\n",
        "  -r : read buffer size\n",
        "  -t : write buffer size\n",
        "  -0 to -9 : compression level\n\n"));
}

fn main() {
    let argv: Vec<OsString> = args_os().collect();
    let atoi = |arg: &OsString| arg.to_string_lossy().parse::<i32>().unwrap_or(0);
    let mut i;
    let mut mem_level: i32 = DEF_MEM_LEVEL;
    let mut window_bits: i32 = i32::MAX;
    let mut strategy: i32 = Z_DEFAULT_STRATEGY;
    let mut level: i32 = Z_DEFAULT_COMPRESSION;
    let mut read_buf_size: i32 = GZBUFSIZE;
    let mut write_buf_size: i32 = GZBUFSIZE;
    let mut flush: i32 = Z_NO_FLUSH;
    let mut copyout = false;
    let mut uncompr = false;
    let mut keep = false;
    let mut fin: Box<dyn Read> = Box::new(stdin());
    let mut fout: Box<dyn Write> = Box::new(stdout());

    if argv.len() == 1 {
        show_help();
        exit(64);   /* EX_USAGE */
    }

    i = 1;
    while i < argv.len() {
        let arg = argv[i].as_encoded_bytes();
        if arg == b"-m" && i + 1 < argv.len() {
            i += 1;
            mem_level = atoi(&argv[i]);
        } else if arg == b"-w" && i + 1 < argv.len() {
            i += 1;
            window_bits = atoi(&argv[i]);
        } else if arg == b"-r" && i + 1 < argv.len() {
            i += 1;
            read_buf_size = atoi(&argv[i]);
        } else if arg == b"-t" && i + 1 < argv.len() {
            i += 1;
            write_buf_size = atoi(&argv[i]);
        } else if arg == b"-s" && i + 1 < argv.len() {
            i += 1;
            flush = atoi(&argv[i]);
        } else if arg == b"-c" {
            copyout = true;
        } else if arg == b"-d" {
            uncompr = true;
        } else if arg == b"-k" {
            keep = true;
        } else if arg == b"-f" {
            strategy = Z_FILTERED;
        } else if arg == b"-F" {
            strategy = Z_FIXED;
        } else if arg == b"-h" {
            strategy = Z_HUFFMAN_ONLY;
        } else if arg == b"-R" {
            strategy = Z_RLE;
        } else if arg.len() == 2 && arg[0] == b'-' && arg[1] >= b'0' && arg[1] <= b'9' {
            level = (arg[1] - b'0') as i32;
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

    set_binary_mode(STDIN);
    set_binary_mode(STDOUT);

    if i != argv.len() {
        let Some(input_file) = sanitize_path(&argv[i]) else {
            eprintln!("Invalid input path: {}", argv[i].to_string_lossy());
            exit(1);
        };

        match File::open(&input_file) {
            Ok(file) => fin = Box::new(file),
            Err(_) => {
                eprintln!("Failed to open file: {}", argv[i].to_string_lossy());
                exit(1);
            }
        }
        if !copyout {
            let mut out_file: OsString = input_file.clone();
            if !uncompr {
                if window_bits < 0 {
                    out_file.push(".zraw");
                } else if window_bits > MAX_WBITS {
                    out_file.push(".gz");
                } else {
                    out_file.push(".z");
                }
            } else {
                let mut out_ext = out_file.as_encoded_bytes().iter().rposition(|&c| c == b'.');
                let mut out_sep = out_file.as_encoded_bytes().iter().rposition(|&c| c == b'/');
                if out_sep.is_none() {
                    out_sep = out_file.as_encoded_bytes().iter().rposition(|&c| c == b'\\');
                }
                if out_sep > out_ext { // directory name has a dot
                    out_ext = None;
                }
                if let Some(out_ext) = out_ext {
                    if out_file.as_encoded_bytes()[out_ext..].eq_ignore_ascii_case(b".zraw") && window_bits == i32::MAX {
                        eprintln!("Must specify window bits for raw deflate stream");
                        exit(1);
                    }
                    out_file = unsafe { OsString::from_encoded_bytes_unchecked(out_file.as_encoded_bytes()[..out_ext].to_vec()) };
                }
            }
            if out_file.len() > MAXPATHLEN {
                eprintln!("Output path is too long");
                exit(1);
            }
            let output_file = sanitize_path(&out_file).unwrap_or(out_file);
            if input_file == output_file {
                eprintln!("Must specify -c when input file has no extension");
                exit(1);
            }
            match File::create(&output_file) {
                Ok(file) => fout = Box::new(file),
                Err(_) => {
                    eprintln!("Failed to open file: {}", output_file.to_string_lossy());
                    exit(1);
                }
            }
        }
    }

    if window_bits == i32::MAX {
        window_bits = MAX_WBITS;
        /* Auto-detect wrapper for inflateInit */
        if uncompr {
            window_bits += 32;
        }
    }

    unsafe {
        if uncompr {
            inflate_params(&mut fin, &mut fout, read_buf_size, write_buf_size, window_bits, flush);
        } else {
            deflate_params(&mut fin, &mut fout, read_buf_size, write_buf_size, level, window_bits, mem_level, strategy, flush);
        }
    }

    if i != argv.len() {
        drop(fin);
        if !copyout && !keep {
            let _ = remove_file(&argv[i]);
        }
    }
}
