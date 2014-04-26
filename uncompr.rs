/* uncompr.rs -- decompress a memory buffer
 * Copyright (C) 1995-2003, 2010, 2014 Jean-loup Gailly, Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* @(#) $Id$ */

use crate::zlib::*;
use core::ffi::{c_int, c_uchar};

/* ===========================================================================
     Decompresses the source buffer into the destination buffer.  sourceLen is
   the byte length of the source buffer. Upon entry, destLen is the total
   size of the destination buffer, which must be large enough to hold the
   entire uncompressed data. (The size of the uncompressed data must have
   been saved previously by the compressor and transmitted to the decompressor
   by some mechanism outside the scope of this compression library.)
   Upon exit, destLen is the actual size of the compressed buffer.

     uncompress returns Z_OK if success, Z_MEM_ERROR if there was not
   enough memory, Z_BUF_ERROR if there was not enough room in the output
   buffer, or Z_DATA_ERROR if the input data was corrupted, including if the
   input data is an incomplete zlib stream.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uncompress(mut dest: *mut c_uchar, destLen: *mut uLong, source: *const c_uchar, mut sourceLen: uLong) -> c_int {
    let mut stream: z_stream = core::mem::zeroed();
    let mut err: c_int;
    let max: uInt = uInt::MAX;
    let mut left: uLong;
    let mut buf: [Byte; 1] = [0]; /* for detection of incomplete stream when *destLen == 0 */

    if *destLen != 0 {
        left = *destLen;
        *destLen = 0;
    } else {
        left = 1;
        dest = buf.as_mut_ptr();
    }

    stream.next_in = source;
    stream.avail_in = 0;
    stream.zalloc = None;
    stream.zfree = None;
    stream.opaque = core::ptr::null_mut();

    err = inflateInit(&mut stream);
    if err != Z_OK {
        return err;
    }

    stream.next_out = dest;
    stream.avail_out = 0;

    loop {
        if stream.avail_out == 0 {
            stream.avail_out = if left > max as uLong { max } else { left as uInt };
            left -= stream.avail_out as uLong;
        }
        if stream.avail_in == 0 {
            stream.avail_in = if sourceLen > max as uLong { max } else { sourceLen as uInt };
            sourceLen -= stream.avail_in as uLong;
        }
        err = inflate(&mut stream, Z_NO_FLUSH);
        if err != Z_OK {
            break;
        }
    }

    if dest != buf.as_mut_ptr() {
        *destLen = stream.total_out;
    } else if stream.total_out != 0 && err == Z_BUF_ERROR {
        left = 1;
    }

    inflateEnd(&mut stream);
    if err == Z_STREAM_END {
        Z_OK
    } else if err == Z_NEED_DICT {
        Z_DATA_ERROR
    } else if err == Z_BUF_ERROR && left + stream.avail_out as uLong != 0 {
        Z_DATA_ERROR
    } else {
        err
    }
}
