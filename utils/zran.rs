/* zran.rs -- example of deflate stream indexing and random access
 * Copyright (C) 2005, 2012, 2018, 2023, 2024, 2025 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs */

// Illustrate the use of Z_BLOCK, inflatePrime(), and inflateSetDictionary()
// for random access of a compressed file. A file containing a raw deflate
// stream is provided on the command line. The compressed stream is decoded in
// its entirety, and an index built with access points about every SPAN bytes
// in the uncompressed output. The compressed file is left open, and can then
// be read randomly, having to decompress on the average SPAN/2 uncompressed
// bytes before getting to the desired block of data.
//
// An access point can be created at the start of any deflate block, by saving
// the starting file offset and bit of that block, and the 32K bytes of
// uncompressed data that precede that block. Also the uncompressed offset of
// that block is saved to provide a reference for locating a desired starting
// point in the uncompressed stream. deflate_index_build() decompresses the
// input raw deflate stream a block at a time, and at the end of each block
// decides if enough uncompressed data has gone by to justify the creation of a
// new access point. If so, that point is saved in a data structure that grows
// as needed to accommodate the points.
//
// To use the index, an offset in the uncompressed data is provided, for which
// the latest access point at or preceding that offset is located in the index.
// The input file is positioned to the specified location in the index, and if
// necessary the first few bits of the compressed data is read from the file.
// inflate is initialized with those bits and the 32K of uncompressed data, and
// decompression then proceeds until the desired offset in the file is reached.
// Then decompression continues to read the requested uncompressed data from
// the file.
//
// There is some fair bit of overhead to starting inflation for the random
// access, mainly copying the 32K byte dictionary. If small pieces of the file
// are being accessed, it would make sense to implement a cache to hold some
// lookahead to avoid many calls to deflate_index_extract() for small lengths.
//
// Another way to build an index would be to use inflateCopy(). That would not
// be constrained to have access points at block boundaries, but would require
// more memory per access point, and could not be saved to a file due to the
// use of pointers in the state. The approach here allows for storage of the
// index in a file.

use std::env::args_os;
use std::ffi::{OsString, c_int, c_uchar, c_uint};
use std::fs::{File, canonicalize};
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom, Write, stdout};
use std::mem::zeroed;
use std::process::exit;
use std::ptr::copy_nonoverlapping;
use z::zconf::z_off64_t;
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

// Access point.
struct point_t {
    out: z_off64_t,         // offset in uncompressed data
    r#in: z_off64_t,        // offset in compressed file of first full byte
    bits: c_int,            // 0, or number of bits (1-7) from byte at in-1
    dict: c_uint,           // number of bytes in window to use as a dictionary
    window: Vec<c_uchar>,   // preceding 32K (or less) of uncompressed data
}

// Access point list.
struct deflate_index {
    mode: c_int,            // -15 for raw, 15 for zlib, or 31 for gzip
    length: z_off64_t,      // total length of uncompressed data
    list: Vec<point_t>,     // allocated list of access points
    strm: z_stream,         // re-usable inflate engine for extraction
}

const WINSIZE: c_uint = 32768; // sliding window size
const CHUNK: usize = 16384;    // file input buffer size

fn malloc(size: usize) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    buf.try_reserve_exact(size).ok()?;
    buf.resize(size, 0);
    Some(buf)
}

// Returns less than asked for only at the end of the file.
fn fread(buf: &mut [u8], file: &mut impl Read) -> io::Result<usize> {
    let mut total = 0;
    while total < buf.len() {
        match file.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(err) if err.kind() == ErrorKind::Interrupted => {}
            Err(err) => return Err(err),
        }
    }
    Ok(total)
}

fn getc(file: &mut impl Read) -> io::Result<Option<u8>> {
    let mut c = [0];
    Ok(if fread(&mut c, file)? == 0 { None } else { Some(c[0]) })
}

// Deallocate an index built by deflate_index_build().
unsafe fn deflate_index_free(index: Option<Box<deflate_index>>) {
    if let Some(mut index) = index {
        inflateEnd(&mut index.strm);
    }
}

// Add an access point to the list. If out of memory, return None.
unsafe fn add_point(index: &mut deflate_index, r#in: z_off64_t, out: z_off64_t, beg: z_off64_t, window: *const c_uchar) -> Option<()> {
    index.list.try_reserve(1).ok()?;

    // Fill in the access point and increment how many we have.
    let dict: c_uint = if (out - beg) as u64 > WINSIZE as u64 { WINSIZE } else { (out - beg) as c_uint };
    let mut next = point_t { out, r#in, bits: index.strm.data_type & 7, dict, window: malloc(dict as usize)? };
    if dict != 0 {
        let recent: c_uint = WINSIZE - index.strm.avail_out;
        let mut copy: c_uint = if recent > dict { dict } else { recent };
        copy_nonoverlapping(window.add((recent - copy) as usize), next.window.as_mut_ptr().add((dict - copy) as usize), copy as usize);
        copy = dict - copy;
        copy_nonoverlapping(window.add((WINSIZE - copy) as usize), next.window.as_mut_ptr(), copy as usize);
    }
    index.list.push(next);
    Some(())
}

// Decompression modes. These are the inflateInit2() windowBits parameter.
const RAW: c_int = -15;
const ZLIB: c_int = 15;
const GZIP: c_int = 31;

// Make one pass through a zlib, gzip, or raw deflate compressed stream and
// build an index, with access points about every span bytes of uncompressed
// output. gzip files with multiple members are fully indexed. span should be
// chosen to balance the speed of random access against the memory requirements
// of the list, which is about 32K bytes per access point. The return value is
// the number of access points on success (>= 1), Z_MEM_ERROR for out of
// memory, Z_BUF_ERROR for a premature end of input, Z_DATA_ERROR for a format
// or verification error in the input file, or Z_ERRNO for a file read error.
// On success, *built holds the resulting index, otherwise it's None.
unsafe fn deflate_index_build(r#in: &mut BufReader<File>, span: z_off64_t, built: &mut Option<Box<deflate_index>>) -> c_int {
    // If this returns with an error, any attempt to use the index will cleanly
    // return an error.
    *built = None;

    // Create and initialize the index list.
    let mut index = Box::new(deflate_index {
        mode: 0,
        length: 0,
        list: Vec::new(),
        strm: zeroed(), // so inflateEnd() can work
    });

    // Set up the inflation state.
    let mut totin: z_off64_t = 0;  // total bytes read from input
    let mut totout: z_off64_t = 0; // total bytes uncompressed
    let mut beg: z_off64_t = 0;    // starting offset of last history reset
    let mut mode: c_int = 0;       // mode: RAW, ZLIB, or GZIP (0 => not set yet)

    // input buffer
    let Some(mut buf) = malloc(CHUNK) else {
        deflate_index_free(Some(index));
        return Z_MEM_ERROR;
    };

    // output sliding window
    let Some(mut win) = malloc(WINSIZE as usize) else {
        deflate_index_free(Some(index));
        return Z_MEM_ERROR;
    };
    let win: *mut c_uchar = win.as_mut_ptr();

    // Decompress from in, generating access points along the way.
    let mut ret: c_int = 0;      // the return value from zlib, or Z_ERRNO
    let mut last: z_off64_t = 0; // last access point uncompressed offset
    loop {
        // Assure available input, at least until reaching EOF.
        if index.strm.avail_in == 0 {
            match fread(&mut buf, r#in) {
                Ok(len) => index.strm.avail_in = len as u32,
                Err(_) => {
                    ret = Z_ERRNO;
                    break;
                }
            }
            totin += index.strm.avail_in as z_off64_t;
            index.strm.next_in = buf.as_ptr();

            if mode == 0 {
                // At the start of the input -- determine the type. Assume raw
                // if it is neither zlib nor gzip. This could in theory result
                // in a false positive for zlib, but in practice the fill bits
                // after a stored block are always zeros, so a raw stream won't
                // start with an 8 in the low nybble.
                mode = if index.strm.avail_in == 0 {
                    RAW // will fail
                } else if (buf[0] & 0xf) == 8 {
                    ZLIB
                } else if buf[0] == 0x1f {
                    GZIP
                } else {
                    RAW
                };
                ret = inflateInit2(&mut index.strm, mode);
                if ret != Z_OK {
                    break;
                }
            }
        }

        // Assure available output. This rotates the output through, for use as
        // a sliding window on the uncompressed data.
        if index.strm.avail_out == 0 {
            index.strm.avail_out = WINSIZE;
            index.strm.next_out = win;
        }

        if mode == RAW && index.list.is_empty() {
            // We skip the inflate() call at the start of raw deflate data in
            // order generate an access point there. Set data_type to imitate
            // the end of a header.
            index.strm.data_type = 0x80;
        } else {
            // Inflate and update the number of uncompressed bytes.
            let before: u32 = index.strm.avail_out;
            ret = inflate(&mut index.strm, Z_BLOCK);
            totout += (before - index.strm.avail_out) as z_off64_t;
        }

        if (index.strm.data_type & 0xc0) == 0x80 &&
            (index.list.is_empty() || totout - last >= span) {
            // We are at the end of a header or a non-last deflate block, so we
            // can add an access point here. Furthermore, we are either at the
            // very start for the first access point, or there has been span or
            // more uncompressed bytes since the last access point, so we want
            // to add an access point here.
            let r#in: z_off64_t = totin - index.strm.avail_in as z_off64_t;
            if add_point(&mut index, r#in, totout, beg, win).is_none() {
                ret = Z_MEM_ERROR;
                break;
            }
            last = totout;
        }

        if ret == Z_STREAM_END && mode == GZIP {
            if index.strm.avail_in != 0 || r#in.fill_buf().is_ok_and(|buf| !buf.is_empty()) {
                // There is more input after the end of a gzip member. Reset the
                // inflate state to read another gzip member. On success, this will
                // set ret to Z_OK to continue decompressing.
                ret = inflateReset2(&mut index.strm, GZIP);
                beg = totout;           // reset history
            } else if r#in.fill_buf().is_err() {
                ret = Z_ERRNO;
            }
        }

        // Keep going until Z_STREAM_END or error. If the compressed data ends
        // prematurely without a file read error, Z_BUF_ERROR is returned.
        if ret != Z_OK {
            break;
        }
    }

    if ret != Z_STREAM_END {
        // An error was encountered. Discard the index and return a negative
        // error code.
        deflate_index_free(Some(index));
        return if ret == Z_NEED_DICT { Z_DATA_ERROR } else { ret };
    }

    // Return the index.
    index.mode = mode;
    index.length = totout;
    let have: c_int = index.list.len() as c_int;
    *built = Some(index);
    have
}

// Use the index to read len bytes from offset into buf. Return the number of
// bytes read or a negative error code. If data is requested past the end of
// the uncompressed data, then deflate_index_extract() will return a value less
// than len, indicating how much was actually read into buf. If given a valid
// index, this function should not return an error unless the file was modified
// somehow since the index was generated, given that deflate_index_build() had
// validated all of the input. If nevertheless there is a failure, Z_BUF_ERROR
// is returned if the compressed data ends prematurely, Z_DATA_ERROR if the
// deflate compressed data is not valid, Z_MEM_ERROR if out of memory,
// Z_STREAM_ERROR if the index is not valid, or Z_ERRNO if there is an error
// reading or seeking on the input file.
unsafe fn deflate_index_extract(r#in: &mut BufReader<File>, index: Option<&mut deflate_index>,
    mut offset: z_off64_t, buf: *mut c_uchar, len: usize) -> isize {
    // Do a quick sanity check on the index.
    let Some(index) = index else {
        return Z_STREAM_ERROR as isize;
    };
    if index.list.is_empty() || index.list[0].out != 0 || index.strm.state.is_null() {
        return Z_STREAM_ERROR as isize;
    }

    // If nothing to extract, return zero bytes extracted.
    if len == 0 || offset < 0 || offset >= index.length {
        return 0;
    }

    // Find the access point closest to but not after offset.
    let (mut lo, mut hi): (c_int, c_int) = (-1, index.list.len() as c_int);
    while hi - lo > 1 {
        let mid: c_int = (lo + hi) >> 1;
        if offset < index.list[mid as usize].out {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let point: &point_t = &index.list[lo as usize];
    let strm: &mut z_stream = &mut index.strm;

    // Initialize the input file and prime the inflate engine to start there.
    if r#in.seek(SeekFrom::Start((point.r#in - if point.bits != 0 { 1 } else { 0 }) as u64)).is_err() {
        return Z_ERRNO as isize;
    }
    let mut ch: c_int = 0;
    if point.bits != 0 {
        ch = match getc(r#in) {
            Ok(Some(ch)) => ch as c_int,
            Ok(None) => return Z_BUF_ERROR as isize,
            Err(_) => return Z_ERRNO as isize,
        };
    }
    strm.avail_in = 0;
    let mut ret: c_int = inflateReset2(strm, RAW);
    if ret != Z_OK {
        return ret as isize;
    }
    if point.bits != 0 {
        inflatePrime(strm, point.bits, ch >> (8 - point.bits));
    }
    if point.dict != 0 {
        inflateSetDictionary(strm, point.window.as_ptr(), point.dict);
    }

    // Skip uncompressed bytes until offset reached, then satisfy request.
    let Some(mut input) = malloc(CHUNK) else {
        return Z_MEM_ERROR as isize;
    };

    let Some(mut discard) = malloc(WINSIZE as usize) else {
        return Z_MEM_ERROR as isize;
    };

    offset -= point.out;       // number of bytes to skip to get to offset
    let mut left: usize = len; // number of bytes left to read after offset
    loop {
        if offset != 0 {
            // Discard up to offset uncompressed bytes.
            strm.avail_out = if (offset as u64) < WINSIZE as u64 { offset as c_uint } else { WINSIZE };
            strm.next_out = discard.as_mut_ptr();
        } else {
            // Uncompress up to left bytes into buf.
            strm.avail_out = if left < c_uint::MAX as usize { left as c_uint } else { c_uint::MAX };
            strm.next_out = buf.add(len - left);
        }

        // Uncompress, setting got to the number of bytes uncompressed.
        if strm.avail_in == 0 {
            // Assure available input.
            match fread(&mut input, r#in) {
                Ok(len) => strm.avail_in = len as u32,
                Err(_) => {
                    ret = Z_ERRNO;
                    break;
                }
            }
            strm.next_in = input.as_ptr();
        }
        let mut got: c_uint = strm.avail_out;
        ret = inflate(strm, Z_NO_FLUSH);
        got -= strm.avail_out;

        // Update the appropriate count.
        if offset != 0 {
            offset -= got as z_off64_t;
        } else {
            left -= got as usize;
            if left == 0 {
                // Request satisfied.
                break;
            }
        }

        // If we're at the end of a gzip member and there's more to read,
        // continue to the next gzip member.
        if ret == Z_STREAM_END && index.mode == GZIP {
            // Discard the gzip trailer.
            let mut drop: c_uint = 8; // length of gzip trailer
            if strm.avail_in >= drop {
                strm.avail_in -= drop;
                strm.next_in = strm.next_in.add(drop as usize);
            } else {
                // Read and discard the remainder of the gzip trailer.
                drop -= strm.avail_in;
                strm.avail_in = 0;
                loop {
                    match getc(r#in) {
                        Ok(Some(_)) => {}
                        // The input does not have a complete trailer.
                        Ok(None) => return Z_BUF_ERROR as isize,
                        Err(_) => return Z_ERRNO as isize,
                    }
                    drop -= 1;
                    if drop == 0 {
                        break;
                    }
                }
            }

            if strm.avail_in != 0 || r#in.fill_buf().is_ok_and(|buf| !buf.is_empty()) {
                // There's more after the gzip trailer. Use inflate to skip the
                // gzip header and resume the raw inflate there.
                inflateReset2(strm, GZIP);
                loop {
                    if strm.avail_in == 0 {
                        match fread(&mut input, r#in) {
                            Ok(len) => strm.avail_in = len as u32,
                            Err(_) => {
                                ret = Z_ERRNO;
                                break;
                            }
                        }
                        strm.next_in = input.as_ptr();
                    }
                    strm.avail_out = WINSIZE;
                    strm.next_out = discard.as_mut_ptr();
                    ret = inflate(strm, Z_BLOCK); // stop after header
                    if ret != Z_OK || (strm.data_type & 0x80) != 0 {
                        break;
                    }
                }
                if ret != Z_OK {
                    break;
                }
                inflateReset2(strm, RAW);
            } else if r#in.fill_buf().is_err() {
                ret = Z_ERRNO;
                break;
            }
        }

        // Continue until we have the requested data, the deflate data has
        // ended, or an error is encountered.
        if ret != Z_OK {
            break;
        }
    }

    // Return the number of uncompressed bytes read into buf, or the error.
    if ret == Z_OK || ret == Z_STREAM_END { (len - left) as isize } else { ret as isize }
}

const SPAN: z_off64_t = 1048576; // desired distance between access points

// Demonstrate the use of deflate_index_build() and deflate_index_extract() by
// indexing the file given on the command line, then extracting `length`
// uncompressed bytes starting at `offset` and writing them to stdout.
unsafe fn zran(argv: &[OsString]) -> c_int {
    // Open the input file.
    if argv.len() != 4 {
        eprintln!("usage: zran file.raw offset length");
        return 1;
    }
    let Ok(archive) = canonicalize(&argv[1]) else {
        eprintln!("zran: invalid path");
        return 1;
    };
    set_binary_mode(1);
    let argv: Vec<_> = argv.iter().map(|arg| arg.to_string_lossy()).collect();
    let Ok(r#in) = File::open(archive) else {
        eprintln!("zran: could not open {} for reading", argv[1]);
        return 1;
    };
    let mut r#in = BufReader::new(r#in);

    // Get offset.
    let offset: z_off64_t = match argv[2].parse() {
        Ok(offset) if offset >= 0 => offset,
        _ => {
            eprintln!("zran: {} is not a valid offset", argv[2]);
            return 1;
        }
    };

    // Get length
    let mut length: usize = match argv[3].parse() {
        Ok(length) if length > 0 => length,
        _ => {
            eprintln!("zran: {} is not a valid length", argv[3]);
            return 1;
        }
    };

    // Build index.
    let mut index: Option<Box<deflate_index>> = None;
    let len: c_int = deflate_index_build(&mut r#in, SPAN, &mut index);
    if len < 0 {
        match len {
            Z_MEM_ERROR => eprintln!("zran: out of memory"),
            Z_BUF_ERROR => eprintln!("zran: {} ended prematurely", argv[1]),
            Z_DATA_ERROR => eprintln!("zran: compressed data error in {}", argv[1]),
            Z_ERRNO => eprintln!("zran: read error on {}", argv[1]),
            _ => eprintln!("zran: error {} while building index", len),
        }
        return 1;
    }
    eprintln!("zran: built index with {} access points", len);

    // Use index by reading requested bytes from specified offset.
    let total: z_off64_t = index.as_ref().map_or(0, |index| index.length);
    if offset >= total {
        eprintln!("zran: {} is not a valid offset", offset);
        deflate_index_free(index);
        return 1;
    }
    let requested: usize = length;
    if ((total - offset) as u64) < length as u64 {
        length = (total - offset) as usize;
    }
    let Some(mut buf) = malloc(length) else {
        eprintln!("zran: out of memory");
        deflate_index_free(index);
        return 1;
    };
    let got: isize = deflate_index_extract(&mut r#in, index.as_deref_mut(), offset, buf.as_mut_ptr(), length);
    let mut status: c_int = 0;
    if got < 0 {
        eprintln!("zran: extraction failed: {} error", match got as c_int {
            Z_MEM_ERROR => "out of memory",
            Z_ERRNO => "read",
            Z_DATA_ERROR | Z_BUF_ERROR => "input corrupted",
            _ => "internal",
        });
        status = 1;
    } else {
        let mut out = stdout().lock();
        if out.write_all(&buf[..got as usize]).is_ok() && out.flush().is_ok() {
            eprintln!("zran: extracted {} of {} bytes at {}", got, requested, offset);
            if got as usize != requested {
                status = 1;
            }
        } else {
            eprintln!("zran: write error");
            status = 1;
        }
    }

    // Clean up and exit.
    deflate_index_free(index);
    status
}

fn main() {
    let argv: Vec<OsString> = args_os().collect();
    exit(unsafe { zran(&argv) });
}
