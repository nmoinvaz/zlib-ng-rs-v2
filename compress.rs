/* compress.rs -- compress a memory buffer
 * Copyright (C) 1995-1996 Jean-loup Gailly.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* $Id: compress.c,v 1.10 1996/05/23 16:51:12 me Exp $ */

use crate::zlib::*;
use core::ffi::c_int;

/* ===========================================================================
     Compresses the source buffer into the destination buffer.  sourceLen is
   the byte length of the source buffer. Upon entry, destLen is the total
   size of the destination buffer, which must be at least 0.1% larger than
   sourceLen plus 8 bytes. Upon exit, destLen is the actual size of the
   compressed buffer.
     This function can be used to compress a whole file at once if the
   input file is mmap'ed.
     compress returns Z_OK if success, Z_MEM_ERROR if there was not
   enough memory, Z_BUF_ERROR if there was not enough room in the output
   buffer.
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn compress(dest: *mut Bytef, destLen: *mut uLongf, source: *const Bytef, sourceLen: uLong) -> c_int {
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

    err = deflateInit(&mut stream, Z_DEFAULT_COMPRESSION);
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
