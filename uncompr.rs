/* uncompr.rs -- decompress a memory buffer
 * Copyright (C) 1995-1996 Jean-loup Gailly.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* $Id: uncompr.c,v 1.5 1995/05/03 17:27:12 jloup Exp $ */

use crate::zlib::*;
use core::ffi::c_int;

/* ===========================================================================
     Decompresses the source buffer into the destination buffer.  sourceLen is
   the byte length of the source buffer. Upon entry, destLen is the total
   size of the destination buffer, which must be large enough to hold the
   entire uncompressed data. (The size of the uncompressed data must have
   been saved previously by the compressor and transmitted to the decompressor
   by some mechanism outside the scope of this compression library.)
   Upon exit, destLen is the actual size of the compressed buffer.
     This function can be used to decompress a whole file at once if the
   input file is mmap'ed.

     uncompress returns Z_OK if success, Z_MEM_ERROR if there was not
   enough memory, Z_BUF_ERROR if there was not enough room in the output
   buffer, or Z_DATA_ERROR if the input data was corrupted.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uncompress(dest: *mut Bytef, destLen: *mut uLongf, source: *const Bytef, sourceLen: uLong) -> c_int {
    let mut stream: z_stream = core::mem::zeroed();
    let mut err: c_int;

    stream.next_in = source.cast_mut();
    stream.avail_in = sourceLen as uInt;
    /* Check for source > 64K on 16-bit machine: */
    if stream.avail_in as uLong != sourceLen {
        return Z_BUF_ERROR;
    }

    stream.next_out = dest;
    stream.avail_out = *destLen as uInt;
    if stream.avail_out as uLong != *destLen {
        return Z_BUF_ERROR;
    }

    stream.zalloc = None;
    stream.zfree = None;

    err = inflateInit(&mut stream);
    if err != Z_OK {
        return err;
    }

    err = inflate(&mut stream, Z_FINISH);
    if err != Z_STREAM_END {
        inflateEnd(&mut stream);
        return err;
    }
    *destLen = stream.total_out;

    err = inflateEnd(&mut stream);
    err
}
