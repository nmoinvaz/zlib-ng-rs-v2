/* compress.rs -- compress a memory buffer
 * Copyright (C) 1995-2005, 2014, 2016 Jean-loup Gailly, Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint};

/* ===========================================================================
 *  Architecture-specific hooks.
 */
#[cfg(feature = "s390_dfltcc_deflate")]
use crate::dfltcc_common::*;
/* Returns the upper bound on compressed data length based on uncompressed data length, assuming default settings.
 * Zero means that arch-specific deflation code behaves identically to the regular zlib-ng algorithms. */
#[cfg(not(feature = "s390_dfltcc_deflate"))]
macro_rules! DEFLATE_BOUND_COMPLEN {
    ($source_len:expr) => { 0 };
}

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
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("compress2")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_compress2")))]
pub unsafe extern "C" fn compress2(
    dest: *mut c_uchar,
    destLen: *mut z_uintmax_t,
    source: *const c_uchar,
    mut sourceLen: z_uintmax_t,
    level: c_int,
) -> c_int {
    let mut stream: z_stream = core::mem::zeroed();
    let mut err: c_int;
    let max: c_uint = c_uint::MAX;
    let mut left: z_size_t;

    left = *destLen as z_size_t;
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
            stream.avail_out = if left > max as z_size_t { max } else { left as c_uint };
            left -= stream.avail_out as z_size_t;
        }
        if stream.avail_in == 0 {
            stream.avail_in = if sourceLen > max as z_uintmax_t { max } else { sourceLen as c_uint };
            sourceLen -= stream.avail_in as z_uintmax_t;
        }
        err = deflate(&mut stream, if sourceLen != 0 { Z_NO_FLUSH } else { Z_FINISH });
        if err != Z_OK {
            break;
        }
    }

    *destLen = stream.total_out;
    deflateEnd(&mut stream);
    if err == Z_STREAM_END { Z_OK } else { err }
}

/* ===========================================================================
 */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("compress")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_compress")))]
pub unsafe extern "C" fn compress(dest: *mut c_uchar, destLen: *mut z_uintmax_t, source: *const c_uchar, sourceLen: z_uintmax_t) -> c_int {
    compress2(dest, destLen, source, sourceLen, Z_DEFAULT_COMPRESSION)
}

/* ===========================================================================
   If the default memLevel or windowBits for deflateInit() is changed, then
   this function needs to be updated.
 */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("compressBound")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_compressBound")))]
pub unsafe extern "C" fn compressBound(sourceLen: z_uintmax_t) -> z_uintmax_t {
    let complen: z_uintmax_t = DEFLATE_BOUND_COMPLEN!(sourceLen);

    if complen > 0 {
        /* Architecture-specific code provided an upper bound. */
        return complen.wrapping_add(ZLIB_WRAPLEN as z_uintmax_t);
    }

    #[cfg(not(feature = "no_quick_strategy"))]
    return sourceLen                                         /* The source size itself */
        .wrapping_add((sourceLen == 0) as z_uintmax_t)       /* Always at least one byte for any input */
        .wrapping_add((sourceLen < 9) as z_uintmax_t)        /* One extra byte for lengths less than 9 */
        .wrapping_add(DEFLATE_QUICK_OVERHEAD!(sourceLen))    /* Source encoding overhead, padded to next full byte */
        .wrapping_add(DEFLATE_BLOCK_OVERHEAD as z_uintmax_t) /* Deflate block overhead bytes */
        .wrapping_add(ZLIB_WRAPLEN as z_uintmax_t);           /* zlib wrapper */
    #[cfg(feature = "no_quick_strategy")]
    return sourceLen.wrapping_add(sourceLen >> 4).wrapping_add(7).wrapping_add(ZLIB_WRAPLEN as z_uintmax_t);
}
