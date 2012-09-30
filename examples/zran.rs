/* zran.rs -- example of zlib/gzip stream indexing and random access
 * Copyright (C) 2005, 2012 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
   Version 1.1  29 Sep 2012  Mark Adler */

/* Version History:
 1.0  29 May 2005  First version
 1.1  29 Sep 2012  Fix memory reallocation error
 */

/* Illustrate the use of Z_BLOCK, inflatePrime(), and inflateSetDictionary()
   for random access of a compressed file.  A file containing a zlib or gzip
   stream is provided on the command line.  The compressed stream is decoded in
   its entirety, and an index built with access points about every SPAN bytes
   in the uncompressed output.  The compressed file is left open, and can then
   be read randomly, having to decompress on the average SPAN/2 uncompressed
   bytes before getting to the desired block of data.

   An access point can be created at the start of any deflate block, by saving
   the starting file offset and bit of that block, and the 32K bytes of
   uncompressed data that precede that block.  Also the uncompressed offset of
   that block is saved to provide a referece for locating a desired starting
   point in the uncompressed stream.  build_index() works by decompressing the
   input zlib or gzip stream a block at a time, and at the end of each block
   deciding if enough uncompressed data has gone by to justify the creation of
   a new access point.  If so, that point is saved in a data structure that
   grows as needed to accommodate the points.

   To use the index, an offset in the uncompressed data is provided, for which
   the latest accees point at or preceding that offset is located in the index.
   The input file is positioned to the specified location in the index, and if
   necessary the first few bits of the compressed data is read from the file.
   inflate is initialized with those bits and the 32K of uncompressed data, and
   the decompression then proceeds until the desired offset in the file is
   reached.  Then the decompression continues to read the desired uncompressed
   data from the file.

   Another approach would be to generate the index on demand.  In that case,
   requests for random access reads from the compressed data would try to use
   the index, but if a read far enough past the end of the index is required,
   then further index entries would be generated and added.

   There is some fair bit of overhead to starting inflation for the random
   access, mainly copying the 32K byte dictionary.  So if small pieces of the
   file are being accessed, it would make sense to implement a cache to hold
   some lookahead and avoid many calls to extract() for small lengths.

   Another way to build an index would be to use inflateCopy().  That would
   not be constrained to have access points at block boundaries, but requires
   more memory per access point, and also cannot be saved to file due to the
   use of pointers in the state.  The approach here allows for storage of the
   index in a file.
 */

use std::ffi::{c_int, c_uint};
use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write, stdout};
use std::process::exit;
use std::ptr::null_mut;
use z::zlib::*;

const SPAN: i64 = 1048576;  /* desired distance between access points */
const WINSIZE: usize = 32768; /* sliding window size */
const CHUNK: usize = 16384; /* file input buffer size */

/* access point entry */
struct point {
    out: i64,    /* corresponding offset in uncompressed data */
    r#in: i64,   /* offset in input file of first full byte */
    bits: c_int, /* number of bits (1-7) from byte at in - 1, or 0 */
    window: [u8; WINSIZE], /* preceding 32K of uncompressed data */
}

/* access point list */
type access = Vec<point>;

/* Add an entry to the access point list.  If out of memory, deallocate the
   existing list and return NULL. */
fn addpoint(index: &mut access, bits: c_int,
            r#in: i64, out: i64, left: c_uint, window: &[u8; WINSIZE]) {
    let left = left as usize;
    let mut next = point { out, r#in, bits, window: [0; WINSIZE] };

    /* fill in entry and increment how many we have */
    next.window[..left].copy_from_slice(&window[WINSIZE - left..]);
    next.window[left..].copy_from_slice(&window[..WINSIZE - left]);
    index.push(next);
}

/* fill the buffer like fread() */
fn fread(buf: &mut [u8], r#in: &mut File) -> Option<usize> {
    let mut len = 0;
    while len < buf.len() {
        match r#in.read(&mut buf[len..]) {
            Ok(0) => break,
            Ok(n) => len += n,
            Err(err) if err.kind() == ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
    Some(len)
}

/* Make one entire pass through the compressed stream and build an index, with
   access points about every span bytes of uncompressed output -- span is
   chosen to balance the speed of random access against the memory requirements
   of the list, about 32K bytes per access point.  Note that data after the end
   of the first zlib or gzip stream in the file is ignored.  build_index()
   returns the number of access points on success (>= 1), Z_MEM_ERROR for out
   of memory, Z_DATA_ERROR for an error in the input file, or Z_ERRNO for a
   file read error.  On success, *built points to the resulting index. */
unsafe fn build_index(r#in: &mut File, span: i64, built: &mut access) -> c_int {
    let mut ret: c_int;
    let (mut totin, mut totout): (i64, i64); /* our own total counters to avoid 4GB limit */
    let mut last: i64;                       /* totout value of last access point */
    let mut index: access;                   /* access points being generated */
    let mut strm: z_stream = std::mem::zeroed();
    let mut input = [0u8; CHUNK];
    let mut window = [0u8; WINSIZE];

    /* initialize inflate */
    strm.zalloc = None;
    strm.zfree = None;
    strm.opaque = null_mut();
    strm.avail_in = 0;
    strm.next_in = null_mut();
    ret = inflateInit2(&mut strm, 47); /* automatic zlib or gzip decoding */
    if ret != Z_OK {
        return ret;
    }

    /* inflate the input, maintain a sliding window, and build an index -- this
       also validates the integrity of the compressed data using the check
       information at the end of the gzip or zlib stream */
    totin = 0;
    totout = 0;
    last = 0;
    index = access::new();
    strm.avail_out = 0;
    'build_index_error: {
        loop {
            /* get some compressed data from input file */
            strm.avail_in = match fread(&mut input, r#in) {
                Some(len) => len as c_uint,
                None => {
                    ret = Z_ERRNO;
                    break 'build_index_error;
                }
            };
            if strm.avail_in == 0 {
                ret = Z_DATA_ERROR;
                break 'build_index_error;
            }
            strm.next_in = input.as_mut_ptr();

            /* process all of that, or until end of stream */
            loop {
                /* reset sliding window if necessary */
                if strm.avail_out == 0 {
                    strm.avail_out = WINSIZE as c_uint;
                    strm.next_out = window.as_mut_ptr();
                }

                /* inflate until out of input, output, or at end of block --
                   update the total input and output counters */
                totin += strm.avail_in as i64;
                totout += strm.avail_out as i64;
                ret = inflate(&mut strm, Z_BLOCK); /* return at end of block */
                totin -= strm.avail_in as i64;
                totout -= strm.avail_out as i64;
                if ret == Z_NEED_DICT {
                    ret = Z_DATA_ERROR;
                }
                if ret == Z_MEM_ERROR || ret == Z_DATA_ERROR {
                    break 'build_index_error;
                }
                if ret == Z_STREAM_END {
                    break;
                }

                /* if at end of block, consider adding an index entry (note that if
                               data_type indicates an end-of-block, then all of the
                               uncompressed data from that block has been delivered, and none
                               of the compressed data after that block has been consumed,
                               except for up to seven bits) -- the totout == 0 provides an
                               entry point after the zlib or gzip header, and assures that the
                               index always has at least one access point; we avoid creating an
                               access point after the last block by checking bit 6 of data_type
                             */
                if (strm.data_type & 128) != 0 && (strm.data_type & 64) == 0 &&
                    (totout == 0 || totout - last > span) {
                    addpoint(&mut index, strm.data_type & 7, totin,
                             totout, strm.avail_out, &window);
                    last = totout;
                }
                if strm.avail_in == 0 {
                    break;
                }
            }
            if ret == Z_STREAM_END {
                break;
            }
        }

        /* clean up and return index (release unused entries in list) */
        let _ = inflateEnd(&mut strm);
        index.shrink_to_fit();
        *built = index;
        return built.len() as c_int;
    }

    /* return error */
    let _ = inflateEnd(&mut strm);
    ret
}

/* Use the index to read len bytes from offset into buf, return bytes read or
   negative for error (Z_DATA_ERROR or Z_MEM_ERROR).  If data is requested past
   the end of the uncompressed data, then extract() will return a value less
   than len, indicating how much as actually read into buf.  This function
   should not return a data error unless the file was modified since the index
   was generated.  extract() may also return Z_ERRNO if there is an error on
   reading or seeking the input file. */
unsafe fn extract(r#in: &mut File, index: &access, mut offset: i64,
                  buf: &mut [u8]) -> c_int {
    let mut ret: c_int;
    let mut skip: bool;
    let mut strm: z_stream = std::mem::zeroed();
    let mut input = [0u8; CHUNK];
    let mut discard = [0u8; WINSIZE];

    /* find where in stream to start */
    let here = &index[index[1..].iter().take_while(|point| point.out <= offset).count()];

    /* initialize file and inflate state to start there */
    strm.zalloc = None;
    strm.zfree = None;
    strm.opaque = null_mut();
    strm.avail_in = 0;
    strm.next_in = null_mut();
    ret = inflateInit2(&mut strm, -15); /* raw inflate */
    if ret != Z_OK {
        return ret;
    }
    'extract_ret: {
        if r#in.seek(SeekFrom::Start((here.r#in - (here.bits != 0) as i64) as u64)).is_err() {
            ret = -1;
            break 'extract_ret;
        }
        if here.bits != 0 {
            ret = match fread(&mut input[..1], r#in) {
                Some(1) => input[0] as c_int,
                Some(_) => {
                    ret = Z_DATA_ERROR;
                    break 'extract_ret;
                }
                None => {
                    ret = Z_ERRNO;
                    break 'extract_ret;
                }
            };
            let _ = inflatePrime(&mut strm, here.bits, ret >> (8 - here.bits));
        }
        let _ = inflateSetDictionary(&mut strm, here.window.as_ptr(), WINSIZE as c_uint);

        /* skip uncompressed bytes until offset reached, then satisfy request */
        offset -= here.out;
        strm.avail_in = 0;
        skip = true; /* while skipping to offset */
        loop {
            /* define where to put uncompressed data, and how much */
            if offset == 0 && skip { /* at offset now */
                strm.avail_out = buf.len() as c_uint;
                strm.next_out = buf.as_mut_ptr();
                skip = false; /* only do this once */
            }
            if offset > WINSIZE as i64 { /* skip WINSIZE bytes */
                strm.avail_out = WINSIZE as c_uint;
                strm.next_out = discard.as_mut_ptr();
                offset -= WINSIZE as i64;
            } else if offset != 0 { /* last skip */
                strm.avail_out = offset as c_uint;
                strm.next_out = discard.as_mut_ptr();
                offset = 0;
            }

            /* uncompress until avail_out filled, or end of stream */
            loop {
                if strm.avail_in == 0 {
                    strm.avail_in = match fread(&mut input, r#in) {
                        Some(len) => len as c_uint,
                        None => {
                            ret = Z_ERRNO;
                            break 'extract_ret;
                        }
                    };
                    if strm.avail_in == 0 {
                        ret = Z_DATA_ERROR;
                        break 'extract_ret;
                    }
                    strm.next_in = input.as_mut_ptr();
                }
                ret = inflate(&mut strm, Z_NO_FLUSH); /* normal inflate */
                if ret == Z_NEED_DICT {
                    ret = Z_DATA_ERROR;
                }
                if ret == Z_MEM_ERROR || ret == Z_DATA_ERROR {
                    break 'extract_ret;
                }
                if ret == Z_STREAM_END {
                    break;
                }
                if strm.avail_out == 0 {
                    break;
                }
            }

            /* if reach end of stream, then don't keep trying to get more */
            if ret == Z_STREAM_END {
                break;
            }

            /* do until offset reached and requested data read, or stream ends */
            if !skip {
                break;
            }
        }

        /* compute number of uncompressed bytes read after offset */
        ret = if skip { 0 } else { buf.len() as c_int - strm.avail_out as c_int };
    }

    /* clean up and return bytes read or error */
    let _ = inflateEnd(&mut strm);
    ret
}

/* Demonstrate the use of build_index() and extract() by processing the file
   provided on the command line, and the extracting 16K from about 2/3rds of
   the way through the uncompressed output, and writing that to stdout. */
fn main() {
    let mut len: c_int;
    let offset: i64;
    let mut index = access::new();
    let mut buf = [0u8; CHUNK];
    let argv: Vec<_> = std::env::args_os().collect();

    /* open input file */
    if argv.len() != 2 {
        eprintln!("usage: zran file.gz");
        exit(1);
    }
    let name = argv[1].to_string_lossy();
    let Ok(mut r#in) = File::open(&argv[1]) else {
        eprintln!("zran: could not open {name} for reading");
        exit(1);
    };

    unsafe {
        /* build index */
        len = build_index(&mut r#in, SPAN, &mut index);
        if len < 0 {
            match len {
                Z_MEM_ERROR => eprintln!("zran: out of memory"),
                Z_DATA_ERROR => eprintln!("zran: compressed data error in {name}"),
                Z_ERRNO => eprintln!("zran: read error on {name}"),
                _ => eprintln!("zran: error {len} while building index"),
            }
            exit(1);
        }
        eprintln!("zran: built index with {len} access points");

        /* use index by reading some bytes from an arbitrary offset */
        offset = (index[index.len() - 1].out << 1) / 3;
        len = extract(&mut r#in, &index, offset, &mut buf);
    }
    if len < 0 {
        eprintln!("zran: extraction failed: {} error",
                  if len == Z_MEM_ERROR { "out of memory" } else { "input corrupted" });
    } else {
        let _ = stdout().write_all(&buf[..len as usize]);
        eprintln!("zran: extracted {len} bytes at {offset}");
    }
}
