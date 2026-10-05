/* gzread.rs -- zlib functions for reading gzip files
 * Copyright (C) 2004-2026 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::gzguts::*;
use crate::zutil_p::*;
use core::ffi::{c_char, c_int, c_uchar, c_uint, c_void};
use core::ptr::{copy_nonoverlapping, null, null_mut};

unsafe fn gz_read_init(state: *mut gz_state) -> c_int {
    /* Allocate gz buffers */
    if gz_buffer_alloc(state) != 0 {
        gz_error(state, Z_MEM_ERROR, c"out of memory".as_ptr());
        return -1;
    }

    /* Initialize inflate state */
    let ret: c_int = inflateInit2(&raw mut (*state).strm, MAX_WBITS + 16);
    if ret != Z_OK {
        gz_buffer_free(state);
        if ret == Z_MEM_ERROR {
            gz_error(state, Z_MEM_ERROR, c"out of memory".as_ptr());
        } else {
            gz_error(state, Z_STREAM_ERROR, c"invalid compression parameters".as_ptr());
        }
        return -1;
    }
    0
}

/* Use read() to load a buffer -- return -1 on error, otherwise 0.  Read from
   state->fd, and update state->eof, state->err, and state->msg as appropriate.
   This function needs to loop on read(), since read() is not guaranteed to
   read the number of bytes requested, depending on the type of descriptor. If
   the descriptor is non-blocking and read() returns with no data in order to
   avoid blocking, then gz_load() will return 0 if some data has been read, or
   -1 if no data has been read. Either way, state->again is set true to
   indicate a non-blocking event. If errno is non-zero on return, then there
   was an error signaled from read().  *have is set to the number of bytes
   read. */
unsafe fn gz_load(state: *mut gz_state, buf: *mut c_uchar, len: c_uint, have: *mut c_uint) -> c_int {
    let mut ret: isize;

    (*state).again = 0;
    *errno() = 0;
    *have = 0;
    loop {
        ret = read((*state).fd, buf.add(*have as usize) as *mut c_void, (len - *have) as usize);
        if ret <= 0 {
            break;
        }
        *have += ret as c_uint;
        if *have >= len {
            break;
        }
    }
    if ret < 0 {
        if BLOCKED!(*errno()) {
            (*state).again = 1;
            if *have != 0 {
                return 0;
            }
        }
        gz_error(state, Z_ERRNO, zstrerror());
        return -1;
    }
    if ret == 0 {
        (*state).eof = 1;
    }
    0
}

/* Load up input buffer and set eof flag if last data loaded -- return -1 on
   error, 0 otherwise.  Note that the eof flag is set when the end of the input
   file is reached, even though there may be unused data in the buffer.  Once
   that data has been used, no more attempts will be made to read the file.
   If strm->avail_in != 0, then the current data is moved to the beginning of
   the input buffer, and then the remainder of the buffer is loaded with the
   available data from the input file. */
unsafe fn gz_avail(state: *mut gz_state) -> c_int {
    let mut got: c_uint = 0;
    let strm: *mut z_stream = &raw mut (*state).strm;

    if (*state).err != Z_OK && (*state).err != Z_BUF_ERROR {
        return -1;
    }
    if (*state).eof == 0 {
        if (*strm).avail_in != 0 {      /* copy what's there to the start */
            let mut p: *mut c_uchar = (*state).r#in;
            let mut q: *const c_uchar = (*strm).next_in;

            if q != p {
                let mut n: c_uint = (*strm).avail_in;

                loop {
                    *p = *q;
                    p = p.add(1);
                    q = q.add(1);
                    n -= 1;
                    if n == 0 {
                        break;
                    }
                }
            }
        }
        if gz_load(state, (*state).r#in.add((*strm).avail_in as usize),
                   (*state).size - (*strm).avail_in, &mut got) == -1 {
            return -1;
        }
        (*strm).avail_in += got;
        (*strm).next_in = (*state).r#in;
    }
    0
}

/* Look for gzip header, set up for inflate or copy.  state->x.have must be 0.
   If this is the first time in, allocate required memory.  state->how will be
   left unchanged if there is no more input data available, will be set to COPY
   if there is no gzip header and direct copying will be performed, or it will
   be set to GZIP for decompression.  If direct copying, then leftover input
   data from the input buffer will be copied to the output buffer.  In that
   case, all further file reads will be directly to either the output buffer or
   a user buffer.  If decompressing, the inflate state will be initialized.
   gz_look() will return 0 on success or -1 on failure. */
unsafe fn gz_look(state: *mut gz_state) -> c_int {
    let strm: *mut z_stream = &raw mut (*state).strm;

    /* allocate memory if this is the first time through */
    if (*state).size == 0 && gz_read_init(state) == -1 {
        return -1;
    }

    /* if transparent reading is disabled, which would only be at the start, or
       if we're looking for a gzip member after the first one, which is not at
       the start, then proceed directly to look for a gzip member next */
    if (*state).direct == -1 || (*state).junk == 0 {
        /* wait for input before committing to another gzip member */
        if (*state).junk == 0 && (*strm).avail_in == 0 {
            if gz_avail(state) == -1 {
                return -1;
            }
            if (*strm).avail_in == 0 {
                return 0;
            }
        }
        inflateReset(strm);
        (*state).how = GZIP;
        (*state).junk = ((*state).junk != -1) as c_int;
        (*state).direct = 0;
        return 0;
    }

    /* otherwise we're at the start with auto-detect -- we check to see if the
       first four bytes could be gzip header in order to decide whether or not
       this will be a transparent read */

    /* load any header bytes into the input buffer -- if the input is empty,
       then it's not an error as this is a transparent read of zero bytes */
    if gz_avail(state) == -1 {
        return -1;
    }
    if (*strm).avail_in == 0 || ((*state).again != 0 && (*strm).avail_in < 4) {
        /* if non-blocking input stalled before getting four bytes, then
           return and wait until a later call has accumulated enough */
        return 0;
    }

    /* see if this is (likely) gzip input -- if the first four bytes are
       consistent with a gzip header, then go look for the first gzip member,
       otherwise proceed to copy the input transparently */
    if (*strm).avail_in > 3 &&
        *(*strm).next_in == 31 && *(*strm).next_in.add(1) == 139 &&
        *(*strm).next_in.add(2) == 8 && *(*strm).next_in.add(3) < 32 {
        inflateReset(strm);
        (*state).how = GZIP;
        (*state).junk = 0;
        (*state).direct = 0;
        return 0;
    }

    /* doing raw i/o: copy any leftover input to output -- this assumes that
       the output buffer is larger than the input buffer, which also assures
       space for gzungetc() */
    (*state).x.next = (*state).out;
    copy_nonoverlapping((*strm).next_in, (*state).x.next, (*strm).avail_in as usize);
    (*state).x.have = (*strm).avail_in;
    (*strm).avail_in = 0;
    (*state).how = COPY;
    0
}

/* Decompress from input to the provided next_out and avail_out in the state.
   On return, state->x.have and state->x.next point to the just decompressed
   data. If the gzip stream completes, state->how is reset to LOOK to look for
   the next gzip stream or raw data, once state->x.have is depleted. Returns 0
   on success, -1 on failure. If EOF is reached when looking for more input to
   complete the gzip member, then an unexpected end of file error is raised.
   If there is no more input, but state->again is true, then EOF has not been
   reached, and no error is raised. */
unsafe fn gz_decomp(state: *mut gz_state) -> c_int {
    let mut ret: c_int = Z_OK;
    let had: c_uint;
    let strm: *mut z_stream = &raw mut (*state).strm;

    /* fill output buffer up to end of deflate stream */
    had = (*strm).avail_out;
    loop {
        /* get more input for inflate() */
        if (*strm).avail_in == 0 && gz_avail(state) == -1 {
            ret = (*state).err;
            break;
        }
        if (*strm).avail_in == 0 {
            if (*state).again == 0 {
                gz_error(state, Z_BUF_ERROR, c"unexpected end of file".as_ptr());
            }
            break;
        }

        /* decompress and handle errors */
        ret = inflate(strm, Z_NO_FLUSH);
        if (*strm).avail_out < had {
            /* any decompressed data marks this as a real gzip stream */
            (*state).junk = 0;
        }
        if ret == Z_STREAM_ERROR || ret == Z_NEED_DICT {
            gz_error(state, Z_STREAM_ERROR,
                     c"internal error: inflate stream corrupt".as_ptr());
            break;
        }
        if ret == Z_MEM_ERROR {
            gz_error(state, Z_MEM_ERROR, c"out of memory".as_ptr());
            break;
        }
        if ret == Z_DATA_ERROR { /* deflate stream invalid */
            if (*state).junk == 1 { /* trailing garbage is ok */
                (*strm).avail_in = 0;
                (*state).eof = 1;
                (*state).how = LOOK;
                ret = Z_OK;
                break;
            }
            gz_error(state, Z_DATA_ERROR,
                     if (*strm).msg.is_null() { c"compressed data error".as_ptr() } else { (*strm).msg });
            break;
        }
        if !((*strm).avail_out != 0 && ret != Z_STREAM_END) {
            break;
        }
    }

    /* update available output */
    (*state).x.have = had - (*strm).avail_out;
    (*state).x.next = (*strm).next_out.sub((*state).x.have as usize);

    /* if the gzip stream completed successfully, look for another */
    if ret == Z_STREAM_END {
        (*state).junk = 0;
        (*state).how = LOOK;
        return 0;
    }

    /* return decompression status */
    if ret != Z_OK { -1 } else { 0 }
}

/* Fetch data and put it in the output buffer.  Assumes state->x.have is 0.
   Data is either copied from the input file or decompressed from the input
   file depending on state->how.  If state->how is LOOK, then a gzip header is
   looked for to determine whether to copy or decompress.  Returns -1 on error,
   otherwise 0.  gz_fetch() will leave state->how as COPY or GZIP unless the
   end of the input file has been reached and all data has been processed.  */
unsafe fn gz_fetch(state: *mut gz_state) -> c_int {
    let strm: *mut z_stream = &raw mut (*state).strm;
    Assert!((*state).x.have == 0, c"Invalid state->x.have");

    /* after a serious error, only what is already in the output buffer is
       delivered -- don't try to decompress any more */
    if (*state).err != Z_OK && (*state).err != Z_BUF_ERROR && (*state).again == 0 {
        return -1;
    }

    loop {
        match (*state).how {
            LOOK => {   /* -> LOOK, COPY (only if never GZIP), or GZIP */
                if gz_look(state) == -1 {
                    return -1;
                }
                if (*state).how == LOOK {
                    return 0;
                }
            }
            COPY => {   /* -> COPY */
                if gz_load(state, (*state).out, (*state).size << 1, &raw mut (*state).x.have) == -1 {
                    return -1;
                }
                (*state).x.next = (*state).out;
                return 0;
            }
            GZIP => {   /* -> GZIP or LOOK (if end of gzip stream) */
                (*strm).avail_out = (*state).size << 1;
                (*strm).next_out = (*state).out;
                if gz_decomp(state) == -1 {
                    return -1;
                }
            }
            _ => Z_UNREACHABLE!(), // Can't happen
        }
        if (*state).x.have != 0 || ((*state).eof != 0 && (*strm).avail_in == 0) {
            break;
        }
    }
    0
}

/* Apply as much of a pending skip request as the output already available in
   state->x allows. */
unsafe fn gz_skip_have(state: *mut gz_state) {
    let n: c_uint;

    n = if GT_OFF!((*state).x.have) ||
        (*state).x.have as z_off64_t > (*state).skip { (*state).skip as c_uint } else { (*state).x.have };
    (*state).x.have -= n;
    (*state).x.next = (*state).x.next.wrapping_add(n as usize);
    (*state).x.pos += n as z_off64_t;
    (*state).skip -= n as z_off64_t;
}

/* Skip len uncompressed bytes of output.  Return -1 on error, 0 on success. */
/* Skip state->skip (> 0) uncompressed bytes of output.  Return -1 on error, 0
   on success. */
unsafe fn gz_skip(state: *mut gz_state) -> c_int {
    /* skip over state->skip bytes or reach end-of-file, whichever comes first */
    loop {
        /* skip over whatever is in output buffer */
        if (*state).x.have != 0 {
            gz_skip_have(state);
        } else if (*state).eof != 0 && (*state).strm.avail_in == 0 {
            /* output buffer empty -- return if we're at the end of the input */
            if (*state).how == GZIP && (*state).err == Z_OK {
                gz_error(state, Z_BUF_ERROR, c"unexpected end of file".as_ptr());
            }
            (*state).skip = 0;
            (*state).past = 1;
            break;
        } else {
            /* need more data to skip -- load up output buffer */
            /* get more output, looking for header if required. If the fetch
               stalled but provided some output, consume it before returning
               so that x.have > 0 always implies the data is at the current
               logical position (x.pos), as assumed by the gzgetc() fast path
               in zlib.rs and gzread.rs */
            if gz_fetch(state) == -1 && (*state).x.have == 0 {
                return -1;
            }
        }
        if (*state).skip == 0 {
            break;
        }
    }
    0
}

/* Read len bytes into buf from file, or less than len up to the end of the
   input. Return the number of bytes read. If zero is returned, either the end
   of file was reached, or there was an error. state->err must be consulted in
   that case to determine which. If there was an error, but some uncompressed
   bytes were read before the error, then that count is returned. The error is
   still recorded, and so is deferred until the next call. */
unsafe fn gz_read(state: *mut gz_state, mut buf: *mut c_void, mut len: usize) -> usize {
    let mut got: usize;
    let mut n: c_uint;
    let mut err: c_int;

    /* if len is zero, avoid unnecessary operations */
    if len == 0 {
        return 0;
    }

    /* process a skip request */
    if (*state).skip != 0 && gz_skip(state) == -1 {
        return 0;
    }

    /* get len bytes to buf, or less than len if at the end */
    got = 0;
    err = 0;
    loop {
        /* set n to the maximum amount of len that fits in an unsigned int */
        n = c_uint::MAX;
        if n as usize > len {
            n = len as c_uint;
        }

        /* first just try copying data from the output buffer */
        if (*state).x.have != 0 {
            if (*state).x.have < n {
                n = (*state).x.have;
            }
            copy_nonoverlapping((*state).x.next, buf as *mut c_uchar, n as usize);
            (*state).x.next = (*state).x.next.add(n as usize);
            (*state).x.have -= n;
            if (*state).err != Z_OK {
                /* caught deferred error from gz_fetch() */
                err = -1;
            }
        }

        /* output buffer empty -- return if we're at the end of the input */
        else if (*state).eof != 0 && (*state).strm.avail_in == 0 {
            if (*state).how == GZIP && (*state).err == Z_OK {
                gz_error(state, Z_BUF_ERROR, c"unexpected end of file".as_ptr());
            }
            break;
        }

        /* need output data -- for small len or new stream load up our output
           buffer, so that gzgetc() can be fast */
        else if (*state).how == LOOK || n < ((*state).size << 1) {
            /* get more output, looking for header if required */
            if gz_fetch(state) == -1 && (*state).x.have == 0 {
                /* if state->x.have != 0, error will be caught after copy */
                break;
            }
            continue;       /* no progress yet -- go back to copy above */
            /* the copy above assures that we will leave with space in the
               output buffer, allowing at least one gzungetc() to succeed */
        }

        /* large len -- read directly into user buffer */
        else if (*state).how == COPY {      /* read directly */
            err = gz_load(state, buf as *mut c_uchar, n, &mut n);
        }

        /* large len -- decompress directly into user buffer */
        else {  /* state->how == GZIP */
            (*state).strm.avail_out = n;
            (*state).strm.next_out = buf as *mut c_uchar;
            err = gz_decomp(state);
            n = (*state).x.have;
            (*state).x.have = 0;
        }

        /* update progress */
        len -= n as usize;
        buf = buf.add(n as usize);
        got += n as usize;
        (*state).x.pos += n as z_off64_t;
        if len == 0 || err != 0 {
            break;
        }
    }

    /* note read past eof */
    if len != 0 && (*state).eof != 0 {
        (*state).past = 1;
    }

    /* return number of bytes read into user buffer */
    got
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzread")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzread")))]
pub unsafe extern "C" fn gzread(file: gzFile, buf: *mut c_void, mut len: c_uint) -> c_int {
    let state: *mut gz_state;

    /* get internal structure and check that it's for reading */
    if file.is_null() {
        return -1;
    }
    /* reject a NULL buffer with nonzero length before it is written to */
    if buf.is_null() && len != 0 {
        return -1;
    }
    state = file as *mut gz_state;
    if (*state).mode != GZ_READ {
        return -1;
    }

    /* check that there was no (serious) error -- if there was, deliver any
       data read before the error until it is exhausted, and only then return
       the error */
    if (*state).err != Z_OK && (*state).err != Z_BUF_ERROR && (*state).again == 0 &&
        (*state).x.have == 0 {
        return -1;
    }
    if (*state).again != 0 {
        gz_error(state, Z_OK, null());
    }

    /* since an int is returned, make sure len fits in one, otherwise return
       with an error (this avoids a flaw in the interface) -- keep a pending
       serious error, which is the one the caller needs to see */
    if (len as c_int) < 0 {
        if (*state).err == Z_OK || (*state).err == Z_BUF_ERROR {
            gz_error(state, Z_STREAM_ERROR, c"request does not fit in an int".as_ptr());
        }
        return -1;
    }

    /* read len or fewer bytes to buf */
    len = gz_read(state, buf, len as usize) as c_uint;

    /* check for an error */
    if len == 0 {
        if (*state).err != Z_OK && (*state).err != Z_BUF_ERROR {
            return -1;
        }
        if (*state).again != 0 {
            /* non-blocking input stalled after some input was read, but no
               uncompressed bytes were produced -- let the application know
               this isn't EOF */
            gz_error(state, Z_ERRNO, zstrerror());
            return -1;
        }
    }

    /* return the number of bytes read */
    len as c_int
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzfread")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzfread")))]
pub unsafe extern "C" fn gzfread(buf: *mut c_void, size: usize, nitems: usize, file: gzFile) -> usize {
    let len: usize;
    let state: *mut gz_state;

    /* Exit early if size is zero, also prevents potential division by zero */
    if size == 0 {
        return 0;
    }

    /* get internal structure and check that it's for reading */
    if file.is_null() {
        return 0;
    }
    state = file as *mut gz_state;
    if (*state).mode != GZ_READ {
        return 0;
    }

    /* check that there was no (serious) error -- if there was, deliver any
       data read before the error until it is exhausted, and only then return
       the error */
    if (*state).err != Z_OK && (*state).err != Z_BUF_ERROR && (*state).again == 0 &&
        (*state).x.have == 0 {
        return 0;
    }
    if (*state).again != 0 {
        gz_error(state, Z_OK, null());
    }

    /* compute bytes to read -- error on overflow, keeping a pending serious
       error, which is the one the caller needs to see */
    if size != 0 && usize::MAX / size < nitems {
        if (*state).err == Z_OK || (*state).err == Z_BUF_ERROR {
            gz_error(state, Z_STREAM_ERROR, c"request does not fit in a size_t".as_ptr());
        }
        return 0;
    }
    len = nitems * size;

    /* read len or fewer bytes to buf, return the number of full items read */
    if len != 0 { gz_read(state, buf, len) / size } else { 0 }
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzgetc")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzgetc")))]
pub unsafe extern "C" fn gzgetc(file: gzFile) -> c_int {
    let mut buf: [c_uchar; 1] = [0];
    let state: *mut gz_state;

    /* get internal structure and check that it's for reading */
    if file.is_null() {
        return -1;
    }
    state = file as *mut gz_state;
    if (*state).mode != GZ_READ {
        return -1;
    }

    /* check that there was no (serious) error -- if there was, deliver any
       data read before the error until it is exhausted, and only then return
       the error, as the gzgetc() macro does */
    if (*state).err != Z_OK && (*state).err != Z_BUF_ERROR && (*state).again == 0 &&
        (*state).x.have == 0 {
        return -1;
    }
    if (*state).again != 0 {
        gz_error(state, Z_OK, null());
    }

    /* try output buffer (no need to check for skip request) */
    if (*state).x.have != 0 {
        (*state).x.have -= 1;
        (*state).x.pos += 1;
        (*state).x.next = (*state).x.next.add(1);
        return *(*state).x.next.sub(1) as c_int;
    }

    /* nothing there -- try gz_read() */
    if gz_read(state, buf.as_mut_ptr() as *mut c_void, 1) < 1 { -1 } else { buf[0] as c_int }
}

#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("gzgetc_"))]
pub unsafe extern "C" fn gzgetc_(file: gzFile) -> c_int {
    gzgetc(file)
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzungetc")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzungetc")))]
pub unsafe extern "C" fn gzungetc(c: c_int, file: gzFile) -> c_int {
    let state: *mut gz_state;

    /* get internal structure and check that it's for reading */
    if file.is_null() {
        return -1;
    }
    state = file as *mut gz_state;
    if (*state).mode != GZ_READ {
        return -1;
    }

    /* in case this was just opened, set up the input buffer */
    if (*state).how == LOOK && (*state).x.have == 0 {
        let _ = gz_look(state);
    }

    /* check that there was no (serious) error -- a character can still be
       pushed back after one, since it is data that was read before the
       error, and it will be returned before the error is signaled -- but only
       if there is an output buffer to put it in */
    if (*state).err != Z_OK && (*state).err != Z_BUF_ERROR && (*state).again == 0 &&
        (*state).size == 0 {
        return -1;
    }
    if (*state).again != 0 {
        gz_error(state, Z_OK, null());
    }

    /* process a skip request */
    if (*state).skip != 0 && gz_skip(state) == -1 {
        return -1;
    }

    /* can't push EOF */
    if c < 0 {
        return -1;
    }

    /* if output buffer empty, put byte at end (allows more pushing) */
    if (*state).x.have == 0 {
        (*state).x.have = 1;
        (*state).x.next = (*state).out.wrapping_add(((*state).size << 1) as usize).wrapping_sub(1);
        *(*state).x.next = c as c_uchar;
        (*state).x.pos -= 1;
        (*state).past = 0;
        return c;
    }

    /* if no room, give up (must have already done a gzungetc()) */
    if (*state).x.have == ((*state).size << 1) {
        if (*state).err == Z_OK || (*state).err == Z_BUF_ERROR {
            gz_error(state, Z_DATA_ERROR, c"out of room to push characters".as_ptr());
        }
        return -1;
    }

    /* slide output data if needed and insert byte before existing data */
    if (*state).x.next == (*state).out {
        let mut src: *mut c_uchar = (*state).out.add((*state).x.have as usize);
        let mut dest: *mut c_uchar = (*state).out.add(((*state).size << 1) as usize);

        while src > (*state).out {
            dest = dest.sub(1);
            src = src.sub(1);
            *dest = *src;
        }
        (*state).x.next = dest;
    }
    (*state).x.have += 1;
    (*state).x.next = (*state).x.next.sub(1);
    *(*state).x.next = c as c_uchar;
    (*state).x.pos -= 1;
    (*state).past = 0;
    c
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzgets")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzgets")))]
pub unsafe extern "C" fn gzgets(file: gzFile, mut buf: *mut c_char, len: c_int) -> *mut c_char {
    let mut left: c_uint;
    let mut n: c_uint;
    let str: *mut c_char;
    let mut eol: *mut c_uchar;
    let state: *mut gz_state;

    /* check parameters, get internal structure, and check that it's for
       reading */
    if file.is_null() || buf.is_null() || len < 1 {
        return null_mut();
    }
    state = file as *mut gz_state;
    if (*state).mode != GZ_READ {
        return null_mut();
    }

    /* check that there was no (serious) error -- if there was, deliver any
       data read before the error until it is exhausted, and only then return
       the error */
    if (*state).err != Z_OK && (*state).err != Z_BUF_ERROR && (*state).again == 0 &&
        (*state).x.have == 0 {
        return null_mut();
    }
    if (*state).again != 0 {
        gz_error(state, Z_OK, null());
    }

    /* process a skip request */
    if (*state).skip != 0 && gz_skip(state) == -1 {
        return null_mut();
    }

    /* copy output up to a new line, len-1 bytes, or there is no more output,
       whichever comes first */
    str = buf;
    left = len as c_uint - 1;
    while left != 0 {
        /* assure that something is in the output buffer */
        if (*state).x.have == 0 && gz_fetch(state) == -1 &&
            (*state).x.have == 0 {
            break;                      /* error, and nothing left to return */
        }
        if (*state).x.have == 0 {         /* end of file */
            (*state).past = 1;          /* read past end */
            break;                      /* return what we have */
        }

        /* look for end-of-line in current output buffer */
        n = MIN!((*state).x.have, left);
        eol = memchr((*state).x.next as *const c_void, b'\n' as c_int, n as usize) as *mut c_uchar;
        if !eol.is_null() {
            n = eol.offset_from((*state).x.next) as c_uint + 1;
        }

        /* copy through end-of-line, or remainder if not found */
        copy_nonoverlapping((*state).x.next, buf as *mut c_uchar, n as usize);
        (*state).x.have -= n;
        (*state).x.next = (*state).x.next.add(n as usize);
        (*state).x.pos += n as z_off64_t;
        left -= n;
        buf = buf.add(n as usize);
        if !eol.is_null() {
            break;
        }
    }

    /* append a terminating zero to the string (we don't check for a zero in
       the contents, let the user worry about that) -- return the terminated
       string, or if nothing was read, NULL */
    if buf == str && len > 1 {
        return null_mut();
    }
    *buf = 0;
    str
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzdirect")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzdirect")))]
pub unsafe extern "C" fn gzdirect(file: gzFile) -> c_int {
    let state: *mut gz_state;

    /* get internal structure */
    if file.is_null() {
        return 0;
    }
    state = file as *mut gz_state;

    /* if the state is not known, but we can find out, then do so (this is
       mainly for right after a gzopen() or gzdopen()) */
    if (*state).mode == GZ_READ && (*state).how == LOOK && (*state).x.have == 0 {
        gz_look(state);
        gz_skip_have(state);        /* apply skip to current buffer */
    }

    /* return 1 if transparent, 0 if processing a gzip stream */
    ((*state).direct == 1) as c_int
}

/* -- see zlib.rs -- */
#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("gzclose_r")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_gzclose_r")))]
pub unsafe extern "C" fn gzclose_r(file: gzFile) -> c_int {
    let ret: c_int;
    let err: c_int;
    let state: *mut gz_state;

    /* get internal structure and check that it's for reading */
    if file.is_null() {
        return Z_STREAM_ERROR;
    }
    state = file as *mut gz_state;
    if (*state).mode != GZ_READ {
        return Z_STREAM_ERROR;
    }

    /* free memory and close file */
    if (*state).size != 0 {
        inflateEnd(&raw mut (*state).strm);
        gz_buffer_free(state);
    }
    err = if (*state).err == Z_BUF_ERROR { Z_BUF_ERROR } else { Z_OK };
    gz_error(state, Z_OK, null());
    free((*state).path as *mut c_void);
    ret = close((*state).fd);
    zng_free(state as *mut c_void);
    if ret != 0 { Z_ERRNO } else { err }
}
