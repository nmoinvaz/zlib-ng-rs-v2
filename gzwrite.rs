/* gzwrite.rs -- zlib functions for writing gzip files
 * Copyright (C) 2004-2019 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::gzguts::*;
use crate::zutil_p::*;
use core::ffi::{c_char, c_int, c_uchar, c_uint, c_void};
use core::ptr::{copy, copy_nonoverlapping, null, null_mut, write_bytes};

/* Initialize state for writing a gzip file.  Mark initialization by setting
   state->size to non-zero.  Return -1 on a memory allocation failure, or 0 on
   success. */
unsafe fn gz_init(state: *mut gz_state) -> c_int {
    let ret: c_int;
    let strm: *mut z_stream = &raw mut (*state).strm;

    /* allocate input buffer (double size for gzprintf) */
    (*state).r#in = zng_alloc(((*state).want << 1) as usize) as *mut c_uchar;
    if (*state).r#in.is_null() {
        gz_error(state, Z_MEM_ERROR, c"out of memory".as_ptr());
        return -1;
    }
    write_bytes((*state).r#in, 0, ((*state).want << 1) as usize);

    /* only need output buffer and deflate state if compressing */
    if (*state).direct == 0 {
        /* allocate output buffer */
        (*state).out = zng_alloc((*state).want as usize) as *mut c_uchar;
        if (*state).out.is_null() {
            zng_free((*state).r#in as voidp);
            gz_error(state, Z_MEM_ERROR, c"out of memory".as_ptr());
            return -1;
        }

        /* allocate deflate memory, set up for gzip compression */
        (*strm).zalloc = None;
        (*strm).zfree = None;
        (*strm).opaque = null_mut();
        ret = deflateInit2(strm, (*state).level, Z_DEFLATED,
                           MAX_WBITS + 16, DEF_MEM_LEVEL, (*state).strategy);
        if ret != Z_OK {
            zng_free((*state).out as voidp);
            zng_free((*state).r#in as voidp);
            gz_error(state, Z_MEM_ERROR, c"out of memory".as_ptr());
            return -1;
        }
        (*strm).next_in = null();
    }

    /* mark state as initialized */
    (*state).size = (*state).want;

    /* initialize write buffer if compressing */
    if (*state).direct == 0 {
        (*strm).avail_out = (*state).size;
        (*strm).next_out = (*state).out;
        (*state).x.next = (*strm).next_out;
    }
    0
}

/* Compress whatever is at avail_in and next_in and write to the output file.
   Return -1 if there is an error writing to the output file or if gz_init()
   fails to allocate memory, otherwise 0.  flush is assumed to be a valid
   deflate() flush value.  If flush is Z_FINISH, then the deflate() state is
   reset to start a new gzip stream.  If gz->direct is true, then simply write
   to the output file without compressing, and ignore flush. */
unsafe fn gz_comp(state: *mut gz_state, flush: c_int) -> c_int {
    let mut ret: c_int;
    let mut got: isize;
    let mut have: c_uint;
    let strm: *mut z_stream = &raw mut (*state).strm;

    /* allocate memory if this is the first time through */
    if (*state).size == 0 && gz_init(state) == -1 {
        return -1;
    }

    /* write directly if requested */
    if (*state).direct != 0 {
        got = write((*state).fd, (*strm).next_in as *const c_void, (*strm).avail_in as usize);
        if got < 0 || got as c_uint != (*strm).avail_in {
            gz_error(state, Z_ERRNO, zstrerror());
            return -1;
        }
        (*strm).avail_in = 0;
        return 0;
    }

    /* check for a pending reset */
    if (*state).reset != 0 {
        /* don't start a new gzip member unless there is data to write */
        if (*strm).avail_in == 0 {
            return 0;
        }
        deflateReset(strm);
        (*state).reset = 0;
    }

    /* run deflate() on provided input until it produces no more output */
    ret = Z_OK;
    loop {
        /* write out current buffer contents if full, or if flushing, but if
           doing Z_FINISH then don't write until we get to Z_STREAM_END */
        if (*strm).avail_out == 0 || (flush != Z_NO_FLUSH &&
            (flush != Z_FINISH || ret == Z_STREAM_END)) {
            have = (*strm).next_out.offset_from((*state).x.next) as c_uint;
            if have != 0 {
                got = write((*state).fd, (*state).x.next as *const c_void, have as usize);
                if got < 0 || got as c_uint != have {
                    gz_error(state, Z_ERRNO, zstrerror());
                    return -1;
                }
            }
            if (*strm).avail_out == 0 {
                (*strm).avail_out = (*state).size;
                (*strm).next_out = (*state).out;
                (*state).x.next = (*state).out;
            }
            (*state).x.next = (*strm).next_out;
        }

        /* compress */
        have = (*strm).avail_out;
        ret = deflate(strm, flush);
        if ret == Z_STREAM_ERROR {
            gz_error(state, Z_STREAM_ERROR,
                     c"internal error: deflate stream corrupt".as_ptr());
            return -1;
        }
        have -= (*strm).avail_out;
        if have == 0 {
            break;
        }
    }

    /* if that completed a deflate stream, allow another to start */
    if flush == Z_FINISH {
        (*state).reset = 1;
    }
    /* all done, no errors */
    0
}

/* Compress len zeros to output.  Return -1 on a write error or memory
   allocation failure by gz_comp(), or 0 on success. */
unsafe fn gz_zero(state: *mut gz_state, mut len: z_off64_t) -> c_int {
    let mut first: c_int;
    let mut n: c_uint;
    let strm: *mut z_stream = &raw mut (*state).strm;

    /* consume whatever's left in the input buffer */
    if (*strm).avail_in != 0 && gz_comp(state, Z_NO_FLUSH) == -1 {
        return -1;
    }

    /* compress len zeros (len guaranteed > 0) */
    first = 1;
    while len != 0 {
        n = if GT_OFF!((*state).size) || (*state).size as z_off64_t > len { len as c_uint } else { (*state).size };
        if first != 0 {
            write_bytes((*state).r#in, 0, n as usize);
            first = 0;
        }
        (*strm).avail_in = n;
        (*strm).next_in = (*state).r#in;
        (*state).x.pos += n as z_off64_t;
        if gz_comp(state, Z_NO_FLUSH) == -1 {
            return -1;
        }
        len -= n as z_off64_t;
    }
    0
}

/* Write len bytes from buf to file.  Return the number of bytes written.  If
   the returned value is less than len, then there was an error. */
unsafe fn gz_write(state: *mut gz_state, mut buf: *const c_void, mut len: usize) -> usize {
    let put: usize = len;

    /* if len is zero, avoid unnecessary operations */
    if len == 0 {
        return 0;
    }

    /* allocate memory if this is the first time through */
    if (*state).size == 0 && gz_init(state) == -1 {
        return 0;
    }

    /* check for seek request */
    if (*state).seek != 0 {
        (*state).seek = 0;
        if gz_zero(state, (*state).skip) == -1 {
            return 0;
        }
    }

    /* for small len, copy to input buffer, otherwise compress directly */
    if len < (*state).size as usize {
        /* copy to input buffer, compress when full */
        loop {
            let have: c_uint;
            let mut copy: c_uint;

            if (*state).strm.avail_in == 0 {
                (*state).strm.next_in = (*state).r#in;
            }
            have = (*state).strm.next_in.add((*state).strm.avail_in as usize).offset_from((*state).r#in) as c_uint;
            copy = (*state).size - have;
            if copy as usize > len {
                copy = len as c_uint;
            }
            copy_nonoverlapping(buf as *const c_uchar, (*state).r#in.add(have as usize), copy as usize);
            (*state).strm.avail_in += copy;
            (*state).x.pos += copy as z_off64_t;
            buf = buf.add(copy as usize);
            len -= copy as usize;
            if len == 0 {
                break;
            }
            if gz_comp(state, Z_NO_FLUSH) == -1 {
                return 0;
            }
        }
    } else {
        /* consume whatever's left in the input buffer */
        if (*state).strm.avail_in != 0 && gz_comp(state, Z_NO_FLUSH) == -1 {
            return 0;
        }

        /* directly compress user buffer to file */
        (*state).strm.next_in = buf as *const c_uchar;
        loop {
            let mut n: c_uint = c_uint::MAX;
            if n as usize > len {
                n = len as c_uint;
            }
            (*state).strm.avail_in = n;
            (*state).x.pos += n as z_off64_t;
            if gz_comp(state, Z_NO_FLUSH) == -1 {
                return 0;
            }
            len -= n as usize;
            if len == 0 {
                break;
            }
        }
    }

    /* input was all buffered or compressed */
    put
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzwrite")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzwrite")))]
pub unsafe extern "C" fn gzwrite(file: gzFile, buf: *const c_void, len: c_uint) -> c_int {
    let state: *mut gz_state;

    /* get internal structure */
    if file.is_null() {
        return 0;
    }
    state = file as *mut gz_state;

    /* check that we're writing and that there's no error */
    if (*state).mode != GZ_WRITE || (*state).err != Z_OK {
        return 0;
    }

    /* since an int is returned, make sure len fits in one, otherwise return
       with an error (this avoids a flaw in the interface) */
    if (len as c_int) < 0 {
        gz_error(state, Z_DATA_ERROR, c"requested length does not fit in int".as_ptr());
        return 0;
    }

    /* write len bytes from buf (the return value will fit in an int) */
    gz_write(state, buf, len as usize) as c_int
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzfwrite")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzfwrite")))]
pub unsafe extern "C" fn gzfwrite(buf: *const c_void, size: usize, nitems: usize, file: gzFile) -> usize {
    let len: usize;
    let state: *mut gz_state;

    /* Exit early if size is zero, also prevents potential division by zero */
    if size == 0 {
        return 0;
    }

    /* get internal structure */
    if file.is_null() {
        return 0;
    }
    state = file as *mut gz_state;

    /* check that we're writing and that there's no error */
    if (*state).mode != GZ_WRITE || (*state).err != Z_OK {
        return 0;
    }

    /* compute bytes to read -- error on overflow */
    len = nitems.wrapping_mul(size);
    if len / size != nitems {
        gz_error(state, Z_STREAM_ERROR, c"request does not fit in a size_t".as_ptr());
        return 0;
    }

    /* write len bytes to buf, return the number of full items written */
    if len != 0 { gz_write(state, buf, len) / size } else { 0 }
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzputc")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzputc")))]
pub unsafe extern "C" fn gzputc(file: gzFile, c: c_int) -> c_int {
    let have: c_uint;
    let mut buf: [c_uchar; 1] = [0];
    let state: *mut gz_state;
    let strm: *mut z_stream;

    /* get internal structure */
    if file.is_null() {
        return -1;
    }
    state = file as *mut gz_state;
    strm = &raw mut (*state).strm;

    /* check that we're writing and that there's no error */
    if (*state).mode != GZ_WRITE || (*state).err != Z_OK {
        return -1;
    }

    /* check for seek request */
    if (*state).seek != 0 {
        (*state).seek = 0;
        if gz_zero(state, (*state).skip) == -1 {
            return -1;
        }
    }

    /* try writing to input buffer for speed (state->size == 0 if buffer not
       initialized) */
    if (*state).size != 0 {
        if (*strm).avail_in == 0 {
            (*strm).next_in = (*state).r#in;
        }
        have = (*strm).next_in.add((*strm).avail_in as usize).offset_from((*state).r#in) as c_uint;
        if have < (*state).size {
            *(*state).r#in.add(have as usize) = c as c_uchar;
            (*strm).avail_in += 1;
            (*state).x.pos += 1;
            return c & 0xff;
        }
    }

    /* no room in buffer or not initialized, use gz_write() */
    buf[0] = c as c_uchar;
    if gz_write(state, buf.as_ptr() as *const c_void, 1) != 1 {
        return -1;
    }
    c & 0xff
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzputs")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzputs")))]
pub unsafe extern "C" fn gzputs(file: gzFile, s: *const c_char) -> c_int {
    let len: usize;
    let put: usize;
    let state: *mut gz_state;

    /* get internal structure */
    if file.is_null() {
        return -1;
    }
    state = file as *mut gz_state;

    /* check that we're writing and that there's no error */
    if (*state).mode != GZ_WRITE || (*state).err != Z_OK {
        return -1;
    }

    /* write string */
    len = strlen(s) as usize;
    if (len as c_int) < 0 || len as c_uint as usize != len {
        gz_error(state, Z_STREAM_ERROR, c"string length does not fit in int".as_ptr());
        return -1;
    }
    put = gz_write(state, s as *const c_void, len);
    if put < len { -1 } else { len as c_int }
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzvprintf")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzvprintf")))]
pub unsafe extern "C" fn gzvprintf(file: gzFile, format: *const c_char, va: VaList) -> c_int {
    let len: c_int;
    let left: c_uint;
    let next: *mut c_char;
    let state: *mut gz_state;
    let strm: *mut z_stream;

    /* get internal structure */
    if file.is_null() {
        return Z_STREAM_ERROR;
    }
    state = file as *mut gz_state;
    strm = &raw mut (*state).strm;

    /* check that we're writing and that there's no error */
    if (*state).mode != GZ_WRITE || (*state).err != Z_OK {
        return Z_STREAM_ERROR;
    }

    /* make sure we have some buffer space */
    if (*state).size == 0 && gz_init(state) == -1 {
        return (*state).err;
    }

    /* check for seek request */
    if (*state).seek != 0 {
        (*state).seek = 0;
        if gz_zero(state, (*state).skip) == -1 {
            return (*state).err;
        }
    }

    /* do the printf() into the input buffer, put length in len -- the input
       buffer is double-sized just for this function, so there is guaranteed to
       be state->size bytes available after the current contents */
    if (*strm).avail_in == 0 {
        (*strm).next_in = (*state).r#in;
    }
    next = (*state).r#in.offset((*strm).next_in.offset_from((*state).r#in)).add((*strm).avail_in as usize) as *mut c_char;
    *next.add((*state).size as usize - 1) = 0;
    len = vsnprintf(next, (*state).size as usize, format, va);

    /* check that printf() results fit in buffer */
    if len == 0 || len as c_uint >= (*state).size || *next.add((*state).size as usize - 1) != 0 {
        return 0;
    }

    /* update buffer and position, compress first half if past that */
    (*strm).avail_in += len as c_uint;
    (*state).x.pos += len as z_off64_t;
    if (*strm).avail_in >= (*state).size {
        left = (*strm).avail_in - (*state).size;
        (*strm).avail_in = (*state).size;
        if gz_comp(state, Z_NO_FLUSH) == -1 {
            return (*state).err;
        }
        copy((*state).r#in.add((*state).size as usize), (*state).r#in, left as usize);
        (*strm).next_in = (*state).r#in;
        (*strm).avail_in = left;
    }
    len
}

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzprintf")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzprintf")))]
pub unsafe extern "C" fn gzprintf(file: gzFile, format: *const c_char, va: ...) -> c_int {
    #[cfg(target_os = "cygwin")]
    let va = *(&raw const va as *const VaList);
    gzvprintf(file, format, va)
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzflush")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzflush")))]
pub unsafe extern "C" fn gzflush(file: gzFile, flush: c_int) -> c_int {
    let state: *mut gz_state;

    /* get internal structure */
    if file.is_null() {
        return Z_STREAM_ERROR;
    }
    state = file as *mut gz_state;

    /* check that we're writing and that there's no error */
    if (*state).mode != GZ_WRITE || (*state).err != Z_OK {
        return Z_STREAM_ERROR;
    }

    /* check flush parameter */
    if flush < 0 || flush > Z_FINISH {
        return Z_STREAM_ERROR;
    }

    /* check for seek request */
    if (*state).seek != 0 {
        (*state).seek = 0;
        if gz_zero(state, (*state).skip) == -1 {
            return (*state).err;
        }
    }

    /* compress remaining data with requested flush */
    let _ = gz_comp(state, flush);
    (*state).err
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzsetparams")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzsetparams")))]
pub unsafe extern "C" fn gzsetparams(file: gzFile, level: c_int, strategy: c_int) -> c_int {
    let state: *mut gz_state;
    let strm: *mut z_stream;

    /* get internal structure */
    if file.is_null() {
        return Z_STREAM_ERROR;
    }
    state = file as *mut gz_state;
    strm = &raw mut (*state).strm;

    /* check that we're writing and that there's no error */
    if (*state).mode != GZ_WRITE || (*state).err != Z_OK || (*state).direct != 0 {
        return Z_STREAM_ERROR;
    }

    /* if no change is requested, then do nothing */
    if level == (*state).level && strategy == (*state).strategy {
        return Z_OK;
    }

    /* check for seek request */
    if (*state).seek != 0 {
        (*state).seek = 0;
        if gz_zero(state, (*state).skip) == -1 {
            return (*state).err;
        }
    }

    /* change compression parameters for subsequent input */
    if (*state).size != 0 {
        /* flush previous input with previous parameters before changing */
        if (*strm).avail_in != 0 && gz_comp(state, Z_BLOCK) == -1 {
            return (*state).err;
        }
        deflateParams(strm, level, strategy);
    }
    (*state).level = level;
    (*state).strategy = strategy;
    Z_OK
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzclose_w")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzclose_w")))]
pub unsafe extern "C" fn gzclose_w(file: gzFile) -> c_int {
    let mut ret: c_int = Z_OK;
    let state: *mut gz_state;

    /* get internal structure */
    if file.is_null() {
        return Z_STREAM_ERROR;
    }
    state = file as *mut gz_state;

    /* check that we're writing */
    if (*state).mode != GZ_WRITE {
        return Z_STREAM_ERROR;
    }

    /* check for seek request */
    if (*state).seek != 0 {
        (*state).seek = 0;
        if gz_zero(state, (*state).skip) == -1 {
            ret = (*state).err;
        }
    }

    /* flush, free memory, and close file */
    if gz_comp(state, Z_FINISH) == -1 {
        ret = (*state).err;
    }
    if (*state).size != 0 {
        if (*state).direct == 0 {
            deflateEnd(&raw mut (*state).strm);
            zng_free((*state).out as voidp);
        }
        zng_free((*state).r#in as voidp);
    }
    gz_error(state, Z_OK, null());
    free((*state).path as voidp);
    if close((*state).fd) == -1 {
        ret = Z_ERRNO;
    }
    zng_free(state as voidp);
    ret
}
