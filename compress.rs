/* compress.rs -- compress a memory buffer
 * Copyright (C) 1995-2005 Jean-loup Gailly.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* @(#) $Id$ */

use crate::zlib::*;
use core::ffi::c_int;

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
    dest: *mut Bytef,
    destLen: *mut uLongf,
    source: *const Bytef,
    sourceLen: uLong,
    level: c_int,
) -> c_int {
    let mut stream: z_stream = core::mem::zeroed();
    let mut err: c_int;

    stream.next_in = source.cast_mut();
    stream.avail_in = sourceLen as uInt;
    #[cfg(feature = "maxseg_64k")]
    {
        /* Check for source > 64K on 16-bit machine: */
        if stream.avail_in as uLong != sourceLen {
            return Z_BUF_ERROR;
        }
    }
    stream.next_out = dest;
    stream.avail_out = *destLen as uInt;
    if stream.avail_out as uLong != *destLen {
        return Z_BUF_ERROR;
    }

    stream.zalloc = None;
    stream.zfree = None;
    stream.opaque = core::ptr::null_mut();

    err = deflateInit(&mut stream, level);
    if err != Z_OK {
        return err;
    }

    err = deflate(&mut stream, Z_FINISH);
    if err != Z_STREAM_END {
        deflateEnd(&mut stream);
        return if err == Z_OK { Z_BUF_ERROR } else { err };
    }
    *destLen = stream.total_out;

    err = deflateEnd(&mut stream);
    err
}

/* ===========================================================================
 */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn compress(dest: *mut Bytef, destLen: *mut uLongf, source: *const Bytef, sourceLen: uLong) -> c_int {
    compress2(dest, destLen, source, sourceLen, Z_DEFAULT_COMPRESSION)
}

/* ===========================================================================
     If the default memLevel or windowBits for deflateInit() is changed, then
   this function needs to be updated.
 */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn compressBound(sourceLen: uLong) -> uLong {
    sourceLen.wrapping_add(sourceLen >> 12).wrapping_add(sourceLen >> 14)
        .wrapping_add(sourceLen >> 25).wrapping_add(13)
}
