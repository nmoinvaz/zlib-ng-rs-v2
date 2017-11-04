/* uncompr.rs -- decompress a memory buffer
 * Copyright (C) 1995-2003, 2010, 2014, 2016 Jean-loup Gailly, Mark Adler.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* @(#) $Id$ */

use crate::zlib::*;
use core::ffi::{c_int, c_uchar, c_uint};

/* ===========================================================================
     Decompresses the source buffer into the destination buffer.  *sourceLen is
   the byte length of the source buffer. Upon entry, *destLen is the total size
   of the destination buffer, which must be large enough to hold the entire
   uncompressed data. (The size of the uncompressed data must have been saved
   previously by the compressor and transmitted to the decompressor by some
   mechanism outside the scope of this compression library.) Upon exit,
   *destLen is the size of the decompressed data and *sourceLen is the number
   of source bytes consumed. Upon return, source + *sourceLen points to the
   first unused input byte.

     uncompress returns Z_OK if success, Z_MEM_ERROR if there was not enough
   memory, Z_BUF_ERROR if there was not enough room in the output buffer, or
   Z_DATA_ERROR if the input data was corrupted, including if the input data is
   an incomplete zlib stream.
*/
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_uncompress2"))]
pub unsafe extern "C" fn uncompress2(mut dest: *mut c_uchar, destLen: *mut usize, source: *const c_uchar, sourceLen: *mut usize) -> c_int {
    let mut stream: z_stream = core::mem::zeroed();
    let mut err: c_int;
    let max: c_uint = c_uint::MAX;
    let mut len: usize;
    let mut left: usize;
    let mut buf: [c_uchar; 1] = [0]; /* for detection of incomplete stream when *destLen == 0 */

    len = *sourceLen;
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
            stream.avail_out = if left > max as usize { max } else { left as c_uint };
            left -= stream.avail_out as usize;
        }
        if stream.avail_in == 0 {
            stream.avail_in = if len > max as usize { max } else { len as c_uint };
            len -= stream.avail_in as usize;
        }
        err = inflate(&mut stream, Z_NO_FLUSH);
        if err != Z_OK {
            break;
        }
    }

    *sourceLen -= len + stream.avail_in as usize;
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
    } else if err == Z_BUF_ERROR && left + stream.avail_out as usize != 0 {
        Z_DATA_ERROR
    } else {
        err
    }
}

#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_uncompress"))]
pub unsafe extern "C" fn uncompress(dest: *mut c_uchar, destLen: *mut usize, source: *const c_uchar, mut sourceLen: usize) -> c_int {
    uncompress2(dest, destLen, source, &mut sourceLen)
}
