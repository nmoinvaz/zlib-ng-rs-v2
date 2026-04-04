/* compress.rs -- compress a memory buffer
 * Copyright (C) 1995-2005, 2014, 2016 Jean-loup Gailly, Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint};
#[cfg(feature = "zlib_compat")]
use core::ffi::c_ulong;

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
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("compress2_z")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_compress2")))]
pub unsafe extern "C" fn compress2_z(
    dest: *mut c_uchar,
    destLen: *mut z_size_t,
    source: *const c_uchar,
    mut sourceLen: z_size_t,
    level: c_int,
) -> c_int {
    let mut stream: z_stream = core::mem::zeroed();
    let mut err: c_int;
    let mut left: z_size_t;

    if (sourceLen > 0 && source.is_null()) ||
        destLen.is_null() || (*destLen > 0 && dest.is_null()) {
        return Z_STREAM_ERROR;
    }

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
            stream.avail_out = MIN!(c_uint::MAX as z_size_t, left) as c_uint;
            left -= stream.avail_out as z_size_t;
        }
        if stream.avail_in == 0 {
            stream.avail_in = MIN!(c_uint::MAX as z_size_t, sourceLen) as c_uint;
            sourceLen -= stream.avail_in as z_size_t;
        }
        err = deflate(&mut stream, if sourceLen != 0 { Z_NO_FLUSH } else { Z_FINISH });
        if err != Z_OK {
            break;
        }
    }

    *destLen = stream.total_out as z_size_t;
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
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("compressBound_z")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_compressBound")))]
pub unsafe extern "C" fn compressBound_z(sourceLen: z_size_t) -> z_size_t {
    let complen: z_size_t = DEFLATE_BOUND_COMPLEN!(sourceLen);
    let bound: z_size_t;

    if complen > 0 {
        /* Architecture-specific code provided an upper bound. */
        bound = complen.wrapping_add(ZLIB_WRAPLEN as z_size_t);
        return if bound < sourceLen { z_size_t::MAX } else { bound };
    }

    #[cfg(not(feature = "no_quick_strategy"))]
    {
        bound = sourceLen                                     /* The source size itself */
            .wrapping_add((sourceLen == 0) as z_size_t)       /* Always at least one byte for any input */
            .wrapping_add((sourceLen < 9) as z_size_t)        /* One extra byte for lengths less than 9 */
            .wrapping_add(DEFLATE_QUICK_OVERHEAD!(sourceLen)) /* Source encoding overhead, padded to next full byte */
            .wrapping_add(DEFLATE_BLOCK_OVERHEAD as z_size_t) /* Deflate block overhead bytes */
            .wrapping_add(ZLIB_WRAPLEN as z_size_t);          /* zlib wrapper */
    }
    #[cfg(feature = "no_quick_strategy")]
    {
        bound = sourceLen.wrapping_add(sourceLen >> 4).wrapping_add(7).wrapping_add(ZLIB_WRAPLEN as z_size_t);
    }
    if bound < sourceLen { z_size_t::MAX } else { bound }
}

#[cfg(not(feature = "zlib_compat"))]
pub use self::{compress2_z as compress2, compressBound_z as compressBound};

#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("compressBound"))]
pub unsafe extern "C" fn compressBound(sourceLen: c_ulong) -> c_ulong {
    let bound: z_size_t = compressBound_z(sourceLen as z_size_t);
    MIN!(c_ulong::MAX as z_size_t, bound) as c_ulong
}

#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("compress2"))]
pub unsafe extern "C" fn compress2(
    dest: *mut c_uchar,
    destLen: *mut c_ulong,
    source: *const c_uchar,
    sourceLen: c_ulong,
    level: c_int,
) -> c_int {
    let mut got: z_size_t = if !destLen.is_null() { *destLen as z_size_t } else { 0 };
    let ret: c_int = compress2_z(dest, &mut got, source, sourceLen as z_size_t, level);
    if !destLen.is_null() {
        *destLen = got as c_ulong;
    }
    ret
}

#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("compress_z"))]
pub unsafe extern "C" fn compress_z(
    dest: *mut c_uchar,
    destLen: *mut z_size_t,
    source: *const c_uchar,
    sourceLen: z_size_t,
) -> c_int {
    compress2_z(dest, destLen, source, sourceLen, Z_DEFAULT_COMPRESSION)
}
