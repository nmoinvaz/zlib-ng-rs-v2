/* compress.rs -- compress a memory buffer
 * Copyright (C) 1995-2005, 2014 Jean-loup Gailly, Mark Adler.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* @(#) $Id$ */

use crate::zlib::*;
use core::ffi::{c_int, c_uchar, c_uint, c_ulong};

/* ===========================================================================
     Compresses the source buffer into the destination buffer. The level
   parameter has the same meaning as in deflateInit.  sourceLen is the byte
   length of the source buffer. Upon entry, destLen is the total size of the
   destination buffer, which must be at least 0.1% larger than sourceLen plus
   12 bytes. Upon exit, destLen is the actual size of the compressed buffer.

     compress2 returns Z_OK if success, Z_MEM_ERROR if there was not enough
   memory, Z_BUF_ERROR if there was not enough room in the output buffer,
   Z_STREAM_ERROR if the level parameter is invalid.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn compress2(
    dest: *mut c_uchar,
    destLen: *mut c_ulong,
    source: *const c_uchar,
    mut sourceLen: c_ulong,
    level: c_int,
) -> c_int {
    let mut stream: z_stream = core::mem::zeroed();
    let mut err: c_int;
    let max: c_uint = c_uint::MAX;
    let mut left: c_ulong;

    left = *destLen;
    *destLen = 0;

    stream.zalloc = None;
    stream.zfree = None;
    stream.opaque = core::ptr::null_mut();

    err = deflateInit(&mut stream, level);
    if err != Z_OK {
        return err;
    }

    stream.next_out = dest;
    stream.avail_out = 0;
    stream.next_in = source;
    stream.avail_in = 0;

    loop {
        if stream.avail_out == 0 {
            stream.avail_out = if left > max as c_ulong { max } else { left as c_uint };
            left -= stream.avail_out as c_ulong;
        }
        if stream.avail_in == 0 {
            stream.avail_in = if sourceLen > max as c_ulong { max } else { sourceLen as c_uint };
            sourceLen -= stream.avail_in as c_ulong;
        }
        err = deflate(&mut stream, if sourceLen != 0 { Z_NO_FLUSH } else { Z_FINISH });
        if err != Z_OK {
            break;
        }
    }

    *destLen = stream.total_out as c_ulong;
    deflateEnd(&mut stream);
    if err == Z_STREAM_END { Z_OK } else { err }
}

/* ===========================================================================
 */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn compress(dest: *mut c_uchar, destLen: *mut c_ulong, source: *const c_uchar, sourceLen: c_ulong) -> c_int {
    compress2(dest, destLen, source, sourceLen, Z_DEFAULT_COMPRESSION)
}

/* ===========================================================================
   If the default memLevel or windowBits for deflateInit() is changed, then
   this function needs to be updated.
 */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn compressBound(sourceLen: c_ulong) -> c_ulong {
    sourceLen.wrapping_add(sourceLen >> 12).wrapping_add(sourceLen >> 14)
        .wrapping_add(sourceLen >> 25).wrapping_add(13)
}
