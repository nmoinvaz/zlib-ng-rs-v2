/* uncompr.rs -- decompress a memory buffer
 * Copyright (C) 1995-2003, 2010, 2014, 2016 Jean-loup Gailly, Mark Adler.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::zutil::*;
use core::ffi::{c_int, c_uchar, c_uint};
#[cfg(feature = "zlib_compat")]
use core::ffi::c_ulong;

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
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("uncompress2_z")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_uncompress2")))]
pub unsafe extern "C" fn uncompress2_z(mut dest: *mut c_uchar, destLen: *mut z_size_t, source: *const c_uchar, sourceLen: *mut z_size_t) -> c_int {
    let mut stream: z_stream = core::mem::zeroed();
    let mut err: c_int;
    let max: c_uint = c_uint::MAX;
    let mut len: z_size_t;
    let mut left: z_size_t;
    let mut buf: [c_uchar; 1] = [0]; /* for detection of incomplete stream when *destLen == 0 */

    if sourceLen.is_null() || (*sourceLen > 0 && source.is_null()) ||
        destLen.is_null() || (*destLen > 0 && dest.is_null()) {
        return Z_STREAM_ERROR;
    }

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
            stream.avail_out = if left > max as z_size_t { max } else { left as c_uint };
            left -= stream.avail_out as z_size_t;
        }
        if stream.avail_in == 0 {
            stream.avail_in = if len > max as z_size_t { max } else { len as c_uint };
            len -= stream.avail_in as z_size_t;
        }
        err = inflate(&mut stream, Z_NO_FLUSH);
        if err != Z_OK {
            break;
        }
    }

    *sourceLen -= len + stream.avail_in as z_size_t;
    if dest != buf.as_mut_ptr() {
        *destLen = stream.total_out as z_size_t;
    } else if stream.total_out != 0 && err == Z_BUF_ERROR {
        left = 1;
    }

    inflateEnd(&mut stream);
    if err == Z_STREAM_END {
        Z_OK
    } else if err == Z_NEED_DICT {
        Z_DATA_ERROR
    } else if err == Z_BUF_ERROR && left + stream.avail_out as z_size_t != 0 {
        Z_DATA_ERROR
    } else {
        err
    }
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("uncompress")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_uncompress")))]
pub unsafe extern "C" fn uncompress(dest: *mut c_uchar, destLen: *mut z_uintmax_t, source: *const c_uchar, mut sourceLen: z_uintmax_t) -> c_int {
    uncompress2(dest, destLen, source, &mut sourceLen)
}

#[cfg(not(feature = "zlib_compat"))]
pub use self::uncompress2_z as uncompress2;

#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("uncompress2"))]
pub unsafe extern "C" fn uncompress2(dest: *mut c_uchar, destLen: *mut c_ulong, source: *const c_uchar, sourceLen: *mut c_ulong) -> c_int {
    let mut got: z_size_t = if !destLen.is_null() { *destLen as z_size_t } else { 0 };
    let mut used: z_size_t = if !sourceLen.is_null() { *sourceLen as z_size_t } else { 0 };
    let ret: c_int = uncompress2_z(dest, &mut got, source, &mut used);
    if !sourceLen.is_null() {
        *sourceLen = used as c_ulong;
    }
    if !destLen.is_null() {
        *destLen = got as c_ulong;
    }
    ret
}

#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("uncompress_z"))]
pub unsafe extern "C" fn uncompress_z(dest: *mut c_uchar, destLen: *mut z_size_t, source: *const c_uchar, mut sourceLen: z_size_t) -> c_int {
    uncompress2_z(dest, destLen, source, &mut sourceLen)
}
