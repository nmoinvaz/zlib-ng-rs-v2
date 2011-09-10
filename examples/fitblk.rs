/* fitblk.rs: example of fitting compressed output to a specified size
   Not copyrighted -- provided to the public domain
   Version 1.1  25 November 2004  Mark Adler */

/* Version history:
   1.0  24 Nov 2004  First version
   1.1  25 Nov 2004  Change deflateInit2() to deflateInit()
                     Use fixed-size, stack-allocated raw buffers
                     Simplify code moving compression to subroutines
                     Use assert() for internal errors
                     Add detailed description of approach
 */

/* Approach to just fitting a requested compressed size:

   fitblk performs three compression passes on a portion of the input
   data in order to determine how much of that input will compress to
   nearly the requested output block size.  The first pass generates
   enough deflate blocks to produce output to fill the requested
   output size plus a specfied excess amount (see the EXCESS define
   below).  The last deflate block may go quite a bit past that, but
   is discarded.  The second pass decompresses and recompresses just
   the compressed data that fit in the requested plus excess sized
   buffer.  The deflate process is terminated after that amount of
   input, which is less than the amount consumed on the first pass.
   The last deflate block of the result will be of a comparable size
   to the final product, so that the header for that deflate block and
   the compression ratio for that block will be about the same as in
   the final product.  The third compression pass decompresses the
   result of the second step, but only the compressed data up to the
   requested size minus an amount to allow the compressed stream to
   complete (see the MARGIN define below).  That will result in a
   final compressed stream whose length is less than or equal to the
   requested size.  Assuming sufficient input and a requested size
   greater than a few hundred bytes, the shortfall will typically be
   less than ten bytes.

   If the input is short enough that the first compression completes
   before filling the requested output size, then that compressed
   stream is return with no recompression.

   EXCESS is chosen to be just greater than the shortfall seen in a
   two pass approach similar to the above.  That shortfall is due to
   the last deflate block compressing more efficiently with a smaller
   header on the second pass.  EXCESS is set to be large enough so
   that there is enough uncompressed data for the second pass to fill
   out the requested size, and small enough so that the final deflate
   block of the second pass will be close in size to the final deflate
   block of the third and final pass.  MARGIN is chosen to be just
   large enough to assure that the final compression has enough room
   to complete in all cases.
 */

use std::ffi::{c_int, c_long, c_uint};
use std::io::{ErrorKind, Read, Write, stdin, stdout};
use std::process::exit;
use z::zlib::*;

/* print nastygram and leave */
fn quit(why: &str) -> ! {
    eprintln!("fitblk abort: {why}");
    exit(1);
}

const RAWLEN: usize = 4096; /* intermediate uncompressed buffer size */

/* fill the buffer like fread(), return the length and whether the file ended */
fn fread(buf: &mut [u8], r#in: &mut impl Read) -> Option<(usize, bool)> {
    let mut len = 0;
    while len < buf.len() {
        match r#in.read(&mut buf[len..]) {
            Ok(0) => return Some((len, true)),
            Ok(n) => len += n,
            Err(err) if err.kind() == ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
    Some((len, false))
}

/* compress from file to def until provided buffer is full or end of
   input reached; return last deflate() return value, or Z_ERRNO if
   there was read error on the file */
unsafe fn partcompress(r#in: &mut impl Read, def: z_streamp) -> c_int {
    let mut ret: c_int;
    let mut flush: c_int;
    let mut raw = [0u8; RAWLEN];

    flush = Z_NO_FLUSH;
    loop {
        let Some((len, eof)) = fread(&mut raw, r#in) else {
            return Z_ERRNO;
        };
        (*def).avail_in = len as c_uint;
        (*def).next_in = raw.as_mut_ptr();
        if eof {
            flush = Z_FINISH;
        }
        ret = deflate(def, flush);
        assert!(ret != Z_STREAM_ERROR);
        if !((*def).avail_out != 0 && flush == Z_NO_FLUSH) {
            break;
        }
    }
    ret
}

/* recompress from inf's input to def's output; the input for inf and
   the output for def are set in those structures before calling;
   return last deflate() return value, or Z_MEM_ERROR if inflate()
   was not able to allocate enough memory when it needed to */
unsafe fn recompress(inf: z_streamp, def: z_streamp) -> c_int {
    let mut ret: c_int;
    let mut flush: c_int;
    let mut raw = [0u8; RAWLEN];

    flush = Z_NO_FLUSH;
    loop {
        /* decompress */
        (*inf).avail_out = RAWLEN as c_uint;
        (*inf).next_out = raw.as_mut_ptr();
        ret = inflate(inf, Z_NO_FLUSH);
        assert!(ret != Z_STREAM_ERROR && ret != Z_DATA_ERROR &&
                ret != Z_NEED_DICT);
        if ret == Z_MEM_ERROR {
            return ret;
        }

        /* compress what was decompresed until done or no room */
        (*def).avail_in = RAWLEN as c_uint - (*inf).avail_out;
        (*def).next_in = raw.as_mut_ptr();
        if (*inf).avail_out != 0 {
            flush = Z_FINISH;
        }
        ret = deflate(def, flush);
        assert!(ret != Z_STREAM_ERROR);
        if !(ret != Z_STREAM_END && (*def).avail_out != 0) {
            break;
        }
    }
    ret
}

const EXCESS: c_uint = 256; /* empirically determined stream overage */
const MARGIN: c_uint = 8;   /* amount to back off for completion */

/* compress from stdin to fixed-size block on stdout */
fn main() {
    let mut ret: c_int;    /* return code */
    let size: c_uint;      /* requested fixed output block size */
    let have: c_uint;      /* bytes written by deflate() call */
    let mut blk: Vec<u8>;  /* intermediate and final stream */
    let mut tmp: Vec<u8>;  /* close to desired size stream */
    let argv: Vec<String> = std::env::args().collect();

    /* get requested output size */
    if argv.len() != 2 {
        quit("need one argument: size of output block");
    }
    ret = match argv[1].as_str() {
        "" => 0,
        s => match s.trim_start().parse::<i128>() {
            Ok(n) => n.clamp(c_long::MIN as i128, c_long::MAX as i128) as c_int,
            Err(_) => quit("argument must be a number"),
        },
    };
    if ret < 8 { /* 8 is minimum zlib stream size */
        quit("need positive size of 8 or greater");
    }
    size = ret as c_uint;

    unsafe {
        /* zlib deflate and inflate states */
        let mut def: z_stream = std::mem::zeroed();
        let mut inf: z_stream = std::mem::zeroed();

        /* allocate memory for buffers and compression engine */
        blk = vec![0; (size + EXCESS) as usize];
        def.zalloc = None;
        def.zfree = None;
        def.opaque = std::ptr::null_mut();
        ret = deflateInit(&mut def, Z_DEFAULT_COMPRESSION);
        if ret != Z_OK {
            quit("out of memory");
        }

        /* compress from stdin until output full, or no more input */
        def.avail_out = size + EXCESS;
        def.next_out = blk.as_mut_ptr();
        ret = partcompress(&mut stdin().lock(), &mut def);
        if ret == Z_ERRNO {
            quit("error reading input");
        }

        /* if it all fit, then size was undersubscribed -- done! */
        if ret == Z_STREAM_END && def.avail_out >= EXCESS {
            /* write block to stdout */
            have = size + EXCESS - def.avail_out;
            if stdout().write_all(&blk[..have as usize]).is_err() || stdout().flush().is_err() {
                quit("error writing output");
            }

            /* clean up and print results to stderr */
            ret = deflateEnd(&mut def);
            assert!(ret != Z_STREAM_ERROR);
            eprintln!("{} bytes unused out of {} requested (all input)",
                      size - have, size);
            return;
        }

        /* it didn't all fit -- set up for recompression */
        inf.zalloc = None;
        inf.zfree = None;
        inf.opaque = std::ptr::null_mut();
        inf.avail_in = 0;
        inf.next_in = std::ptr::null_mut();
        ret = inflateInit(&mut inf);
        tmp = vec![0; (size + EXCESS) as usize];
        if ret != Z_OK {
            quit("out of memory");
        }
        ret = deflateReset(&mut def);
        assert!(ret != Z_STREAM_ERROR);

        /* do first recompression close to the right amount */
        inf.avail_in = size + EXCESS;
        inf.next_in = blk.as_mut_ptr();
        def.avail_out = size + EXCESS;
        def.next_out = tmp.as_mut_ptr();
        ret = recompress(&mut inf, &mut def);
        if ret == Z_MEM_ERROR {
            quit("out of memory");
        }

        /* set up for next reocmpression */
        ret = inflateReset(&mut inf);
        assert!(ret != Z_STREAM_ERROR);
        ret = deflateReset(&mut def);
        assert!(ret != Z_STREAM_ERROR);

        /* do second and final recompression (third compression) */
        inf.avail_in = size - MARGIN; /* assure stream will complete */
        inf.next_in = tmp.as_mut_ptr();
        def.avail_out = size;
        def.next_out = blk.as_mut_ptr();
        ret = recompress(&mut inf, &mut def);
        if ret == Z_MEM_ERROR {
            quit("out of memory");
        }
        assert!(ret == Z_STREAM_END); /* otherwise MARGIN too small */

        /* done -- write block to stdout */
        have = size - def.avail_out;
        if stdout().write_all(&blk[..have as usize]).is_err() || stdout().flush().is_err() {
            quit("error writing output");
        }

        /* clean up and print results to stderr */
        ret = inflateEnd(&mut inf);
        assert!(ret != Z_STREAM_ERROR);
        ret = deflateEnd(&mut def);
        assert!(ret != Z_STREAM_ERROR);
        eprintln!("{} bytes unused out of {} requested ({} input)",
                  size - have, size, def.total_in);
    }
}
