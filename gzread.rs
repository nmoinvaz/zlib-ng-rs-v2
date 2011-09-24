/* gzread.rs -- zlib functions for reading gzip files
 * Copyright (C) 2004, 2005, 2010 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::gzguts::*;
use core::ffi::{c_char, c_int, c_uchar, c_uint};
use core::ptr::{copy_nonoverlapping, null, null_mut};

/* Use read() to load a buffer -- return -1 on error, otherwise 0.  Read from
   state->fd, and update state->eof, state->err, and state->msg as appropriate.
   This function needs to loop on read(), since read() is not guaranteed to
   read the number of bytes requested, depending on the type of descriptor. */
unsafe fn gz_load(state: gz_statep, buf: *mut c_uchar, len: c_uint, have: *mut c_uint) -> c_int {
    let mut ret: c_int;

    *have = 0;
    loop {
        ret = read((*state).fd, buf.add(*have as usize) as voidp, (len - *have) as usize) as c_int;
        if ret <= 0 {
            break;
        }
        *have += ret as c_uint;
        if *have >= len {
            break;
        }
    }
    if ret < 0 {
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
   gz_avail() assumes that strm->avail_in == 0. */
unsafe fn gz_avail(state: gz_statep) -> c_int {
    let strm: z_streamp = &raw mut (*state).strm;

    if (*state).err != Z_OK {
        return -1;
    }
    if (*state).eof == 0 {
        if gz_load(state, (*state).r#in, (*state).size, &raw mut (*strm).avail_in) == -1 {
            return -1;
        }
        (*strm).next_in = (*state).r#in;
    }
    0
}

/* Get next byte from input, or -1 if end or error. */
macro_rules! NEXT {
    ($state:expr, $strm:expr) => {
        if (*$strm).avail_in == 0 && gz_avail($state) == -1 {
            -1
        } else if (*$strm).avail_in == 0 {
            -1
        } else {
            (*$strm).avail_in -= 1;
            (*$strm).next_in = (*$strm).next_in.add(1);
            *(*$strm).next_in.sub(1) as c_int
        }
    };
}

/* Get a four-byte little-endian integer and return 0 on success and the value
   in *ret.  Otherwise -1 is returned and *ret is not modified. */
unsafe fn gz_next4(state: gz_statep, ret: *mut uLong) -> c_int {
    let ch: c_int;
    let mut val: uLong;
    let strm: z_streamp = &raw mut (*state).strm;

    val = NEXT!(state, strm) as uLong;
    val = val.wrapping_add(((NEXT!(state, strm) as c_uint) << 8) as uLong);
    val = val.wrapping_add((NEXT!(state, strm) as uLong) << 16);
    ch = NEXT!(state, strm);
    if ch == -1 {
        return -1;
    }
    val = val.wrapping_add((ch as uLong) << 24);
    *ret = val;
    0
}

/* Look for gzip header, set up for inflate or copy.  state->have must be zero.
   If this is the first time in, allocate required memory.  state->how will be
   left unchanged if there is no more input data available, will be set to COPY
   if there is no gzip header and direct copying will be performed, or it will
   be set to GZIP for decompression, and the gzip header will be skipped so
   that the next available input data is the raw deflate stream.  If direct
   copying, then leftover input data from the input buffer will be copied to
   the output buffer.  In that case, all further file reads will be directly to
   either the output buffer or a user buffer.  If decompressing, the inflate
   state and the check value will be initialized.  gz_head() will return 0 on
   success or -1 on failure.  Failures may include read errors or gzip header
   errors.  */
unsafe fn gz_head(state: gz_statep) -> c_int {
    let strm: z_streamp = &raw mut (*state).strm;
    let flags: c_int;
    let mut len: c_uint;

    /* allocate read buffers and inflate memory */
    if (*state).size == 0 {
        /* allocate buffers */
        (*state).r#in = malloc((*state).want as usize) as *mut c_uchar;
        (*state).out = malloc(((*state).want << 1) as usize) as *mut c_uchar;
        if (*state).r#in.is_null() || (*state).out.is_null() {
            if !(*state).out.is_null() {
                free((*state).out as voidp);
            }
            if !(*state).r#in.is_null() {
                free((*state).r#in as voidp);
            }
            gz_error(state, Z_MEM_ERROR, c"out of memory".as_ptr());
            return -1;
        }
        (*state).size = (*state).want;

        /* allocate inflate memory */
        (*state).strm.zalloc = None;
        (*state).strm.zfree = None;
        (*state).strm.opaque = null_mut();
        (*state).strm.avail_in = 0;
        (*state).strm.next_in = null_mut();
        if inflateInit2(&raw mut (*state).strm, -15) != Z_OK { /* raw inflate */
            free((*state).out as voidp);
            free((*state).r#in as voidp);
            (*state).size = 0;
            gz_error(state, Z_MEM_ERROR, c"out of memory".as_ptr());
            return -1;
        }
    }

    /* get some data in the input buffer */
    if (*strm).avail_in == 0 {
        if gz_avail(state) == -1 {
            return -1;
        }
        if (*strm).avail_in == 0 {
            return 0;
        }
    }

    /* look for the gzip magic header bytes 31 and 139 */
    if *(*strm).next_in == 31 {
        (*strm).avail_in -= 1;
        (*strm).next_in = (*strm).next_in.add(1);
        if (*strm).avail_in == 0 && gz_avail(state) == -1 {
            return -1;
        }
        if (*strm).avail_in != 0 && *(*strm).next_in == 139 {
            /* we have a gzip header, woo hoo! */
            (*strm).avail_in -= 1;
            (*strm).next_in = (*strm).next_in.add(1);

            /* skip rest of header */
            if NEXT!(state, strm) != 8 { /* compression method */
                gz_error(state, Z_DATA_ERROR, c"unknown compression method".as_ptr());
                return -1;
            }
            flags = NEXT!(state, strm);
            if flags & 0xe0 != 0 { /* reserved flag bits */
                gz_error(state, Z_DATA_ERROR, c"unknown header flags set".as_ptr());
                return -1;
            }
            NEXT!(state, strm);                 /* modification time */
            NEXT!(state, strm);
            NEXT!(state, strm);
            NEXT!(state, strm);
            NEXT!(state, strm);                 /* extra flags */
            NEXT!(state, strm);                 /* operating system */
            if flags & 4 != 0 {                 /* extra field */
                len = NEXT!(state, strm) as c_uint;
                len = len.wrapping_add((NEXT!(state, strm) as c_uint) << 8);
                while len != 0 {
                    len -= 1;
                    if NEXT!(state, strm) < 0 {
                        break;
                    }
                }
            }
            if flags & 8 != 0 {                 /* file name */
                while NEXT!(state, strm) > 0 {}
            }
            if flags & 16 != 0 {                /* comment */
                while NEXT!(state, strm) > 0 {}
            }
            if flags & 2 != 0 {                 /* header crc */
                NEXT!(state, strm);
                NEXT!(state, strm);
            }
            /* an unexpected end of file is not checked for here -- it will be
               noticed on the first request for uncompressed data */

            /* set up for decompression */
            inflateReset(strm);
            (*strm).adler = crc32(0, null_mut(), 0);
            (*state).how = GZIP;
            (*state).direct = 0;
            return 0;
        } else {
            /* not a gzip file -- save first byte (31) and fall to raw i/o */
            *(*state).out = 31;
            (*state).have = 1;
        }
    }

    /* no gzip header -- if we were decoding gzip before, then this is trailing
       garbage.  Ignore the trailing garbage and finish. */
    if (*state).direct == 0 {
        (*strm).avail_in = 0;
        (*state).eof = 1;
        (*state).have = 0;
        return 0;
    }

    /* doing raw i/o, save start of raw data for seeking, copy any leftover
       input to output -- this assumes that the output buffer is larger than
       the input buffer, which also assures space for gzungetc() */
    (*state).raw = (*state).pos;
    (*state).next = (*state).out;
    if (*strm).avail_in != 0 {
        copy_nonoverlapping((*strm).next_in, (*state).next.add((*state).have as usize), (*strm).avail_in as usize);
        (*state).have += (*strm).avail_in;
        (*strm).avail_in = 0;
    }
    (*state).how = COPY;
    (*state).direct = 1;
    0
}

/* Decompress from input to the provided next_out and avail_out in the state.
   If the end of the compressed data is reached, then verify the gzip trailer
   check value and length (modulo 2^32).  state->have and state->next are set
   to point to the just decompressed data, and the crc is updated.  If the
   trailer is verified, state->how is reset to LOOK to look for the next gzip
   stream or raw data, once state->have is depleted.  Returns 0 on success, -1
   on failure.  Failures may include invalid compressed data or a failed gzip
   trailer verification. */
unsafe fn gz_decomp(state: gz_statep) -> c_int {
    let mut ret: c_int;
    let had: c_uint;
    let mut crc: uLong = 0;
    let mut len: uLong = 0;
    let strm: z_streamp = &raw mut (*state).strm;

    /* fill output buffer up to end of deflate stream */
    had = (*strm).avail_out;
    loop {
        /* get more input for inflate() */
        if (*strm).avail_in == 0 && gz_avail(state) == -1 {
            return -1;
        }
        if (*strm).avail_in == 0 {
            gz_error(state, Z_DATA_ERROR, c"unexpected end of file".as_ptr());
            return -1;
        }

        /* decompress and handle errors */
        ret = inflate(strm, Z_NO_FLUSH);
        if ret == Z_STREAM_ERROR || ret == Z_NEED_DICT {
            gz_error(state, Z_STREAM_ERROR,
                     c"internal error: inflate stream corrupt".as_ptr());
            return -1;
        }
        if ret == Z_MEM_ERROR {
            gz_error(state, Z_MEM_ERROR, c"out of memory".as_ptr());
            return -1;
        }
        if ret == Z_DATA_ERROR { /* deflate stream invalid */
            gz_error(state, Z_DATA_ERROR,
                     if (*strm).msg.is_null() { c"compressed data error".as_ptr() } else { (*strm).msg });
            return -1;
        }
        if !((*strm).avail_out != 0 && ret != Z_STREAM_END) {
            break;
        }
    }

    /* update available output and crc check value */
    (*state).have = had - (*strm).avail_out;
    (*state).next = (*strm).next_out.sub((*state).have as usize);
    (*strm).adler = crc32((*strm).adler, (*state).next, (*state).have);

    /* check gzip trailer if at end of deflate stream */
    if ret == Z_STREAM_END {
        if gz_next4(state, &mut crc) == -1 || gz_next4(state, &mut len) == -1 {
            gz_error(state, Z_DATA_ERROR, c"unexpected end of file".as_ptr());
            return -1;
        }
        if crc != (*strm).adler {
            gz_error(state, Z_DATA_ERROR, c"incorrect data check".as_ptr());
            return -1;
        }
        if len != ((*strm).total_out & 0xffffffff) {
            gz_error(state, Z_DATA_ERROR, c"incorrect length check".as_ptr());
            return -1;
        }
        (*state).how = LOOK;    /* ready for next stream, once have is 0 (leave
                                   state->direct unchanged to remember how) */
    }

    /* good decompression */
    0
}

/* Make data and put in the output buffer.  Assumes that state->have == 0.
   Data is either copied from the input file or decompressed from the input
   file depending on state->how.  If state->how is LOOK, then a gzip header is
   looked for (and skipped if found) to discern whether to copy or decompress.
   Returns -1 on error, otherwise 0.  gz_make() will leave state->how as COPY
   or GZIP unless the end of the input file has been reached and all data has
   been processed.  */
unsafe fn gz_make(state: gz_statep) -> c_int {
    let strm: z_streamp = &raw mut (*state).strm;

    if (*state).how == LOOK {           /* look for gzip header */
        if gz_head(state) == -1 {
            return -1;
        }
        if (*state).have != 0 {         /* got some data from gz_head() */
            return 0;
        }
    }
    if (*state).how == COPY {           /* straight copy */
        if gz_load(state, (*state).out, (*state).size << 1, &raw mut (*state).have) == -1 {
            return -1;
        }
        (*state).next = (*state).out;
    } else if (*state).how == GZIP {    /* decompress */
        (*strm).avail_out = (*state).size << 1;
        (*strm).next_out = (*state).out;
        if gz_decomp(state) == -1 {
            return -1;
        }
    }
    0
}

/* Skip len uncompressed bytes of output.  Return -1 on error, 0 on success. */
unsafe fn gz_skip(state: gz_statep, mut len: z_off64_t) -> c_int {
    let mut n: c_uint;

    /* skip over len bytes or reach end-of-file, whichever comes first */
    while len != 0 {
        /* skip over whatever is in output buffer */
        if (*state).have != 0 {
            n = if GT_OFF!((*state).have) || (*state).have as z_off64_t > len { len as c_uint } else { (*state).have };
            (*state).have -= n;
            (*state).next = (*state).next.add(n as usize);
            (*state).pos += n as z_off64_t;
            len -= n as z_off64_t;
        }

        /* output buffer empty -- return if we're at the end of the input */
        else if (*state).eof != 0 && (*state).strm.avail_in == 0 {
            break;
        }

        /* need more data to skip -- load up output buffer */
        else {
            /* get more output, looking for header if required */
            if gz_make(state) == -1 {
                return -1;
            }
        }
    }
    0
}

/* -- see zlib.rs -- */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzread(file: gzFile, mut buf: voidp, mut len: c_uint) -> c_int {
    let mut got: c_uint;
    let mut n: c_uint = 0;
    let state: gz_statep;
    let strm: z_streamp;

    /* get internal structure */
    if file.is_null() {
        return -1;
    }
    state = file as gz_statep;
    strm = &raw mut (*state).strm;

    /* check that we're reading and that there's no error */
    if (*state).mode != GZ_READ || (*state).err != Z_OK {
        return -1;
    }

    /* since an int is returned, make sure len fits in one, otherwise return
       with an error (this avoids the flaw in the interface) */
    if (len as c_int) < 0 {
        gz_error(state, Z_BUF_ERROR, c"requested length does not fit in int".as_ptr());
        return -1;
    }

    /* if len is zero, avoid unnecessary operations */
    if len == 0 {
        return 0;
    }

    /* process a skip request */
    if (*state).seek != 0 {
        (*state).seek = 0;
        if gz_skip(state, (*state).skip) == -1 {
            return -1;
        }
    }

    /* get len bytes to buf, or less than len if at the end */
    got = 0;
    loop {
        /* first just try copying data from the output buffer */
        if (*state).have != 0 {
            n = if (*state).have > len { len } else { (*state).have };
            copy_nonoverlapping((*state).next, buf as *mut c_uchar, n as usize);
            (*state).next = (*state).next.add(n as usize);
            (*state).have -= n;
        }

        /* output buffer empty -- return if we're at the end of the input */
        else if (*state).eof != 0 && (*strm).avail_in == 0 {
            break;
        }

        /* need output data -- for small len or new stream load up our output
           buffer */
        else if (*state).how == LOOK || len < ((*state).size << 1) {
            /* get more output, looking for header if required */
            if gz_make(state) == -1 {
                return -1;
            }
            continue;       /* no progress yet -- go back to memcpy() above */
            /* the copy above assures that we will leave with space in the
               output buffer, allowing at least one gzungetc() to succeed */
        }

        /* large len -- read directly into user buffer */
        else if (*state).how == COPY {      /* read directly */
            if gz_load(state, buf as *mut c_uchar, len, &mut n) == -1 {
                return -1;
            }
        }

        /* large len -- decompress directly into user buffer */
        else {  /* state->how == GZIP */
            (*strm).avail_out = len;
            (*strm).next_out = buf as *mut Bytef;
            if gz_decomp(state) == -1 {
                return -1;
            }
            n = (*state).have;
            (*state).have = 0;
        }

        /* update progress */
        len -= n;
        buf = buf.add(n as usize);
        got += n;
        (*state).pos += n as z_off64_t;
        if len == 0 {
            break;
        }
    }

    /* return number of bytes read into user buffer (will fit in int) */
    got as c_int
}

/* -- see zlib.rs -- */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzgetc(file: gzFile) -> c_int {
    let ret: c_int;
    let mut buf: [c_uchar; 1] = [0];
    let state: gz_statep;

    /* get internal structure */
    if file.is_null() {
        return -1;
    }
    state = file as gz_statep;

    /* check that we're reading and that there's no error */
    if (*state).mode != GZ_READ || (*state).err != Z_OK {
        return -1;
    }

    /* try output buffer (no need to check for skip request) */
    if (*state).have != 0 {
        (*state).have -= 1;
        (*state).pos += 1;
        (*state).next = (*state).next.add(1);
        return *(*state).next.sub(1) as c_int;
    }

    /* nothing there -- try gzread() */
    ret = gzread(file, buf.as_mut_ptr() as voidp, 1);
    if ret < 1 { -1 } else { buf[0] as c_int }
}

/* -- see zlib.rs -- */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzungetc(c: c_int, file: gzFile) -> c_int {
    let state: gz_statep;

    /* get internal structure */
    if file.is_null() {
        return -1;
    }
    state = file as gz_statep;

    /* check that we're reading and that there's no error */
    if (*state).mode != GZ_READ || (*state).err != Z_OK {
        return -1;
    }

    /* process a skip request */
    if (*state).seek != 0 {
        (*state).seek = 0;
        if gz_skip(state, (*state).skip) == -1 {
            return -1;
        }
    }

    /* can't push EOF */
    if c < 0 {
        return -1;
    }

    /* if output buffer empty, put byte at end (allows more pushing) */
    if (*state).have == 0 {
        (*state).have = 1;
        (*state).next = (*state).out.wrapping_add(((*state).size << 1) as usize).wrapping_sub(1);
        *(*state).next = c as c_uchar;
        (*state).pos -= 1;
        return c;
    }

    /* if no room, give up (must have already done a gzungetc()) */
    if (*state).have == ((*state).size << 1) {
        gz_error(state, Z_BUF_ERROR, c"out of room to push characters".as_ptr());
        return -1;
    }

    /* slide output data if needed and insert byte before existing data */
    if (*state).next == (*state).out {
        let mut src: *mut c_uchar = (*state).out.add((*state).have as usize);
        let mut dest: *mut c_uchar = (*state).out.add(((*state).size << 1) as usize);
        while src > (*state).out {
            dest = dest.sub(1);
            src = src.sub(1);
            *dest = *src;
        }
        (*state).next = dest;
    }
    (*state).have += 1;
    (*state).next = (*state).next.sub(1);
    *(*state).next = c as c_uchar;
    (*state).pos -= 1;
    c
}

/* -- see zlib.rs -- */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzgets(file: gzFile, mut buf: *mut c_char, len: c_int) -> *mut c_char {
    let mut left: c_uint;
    let mut n: c_uint;
    let str: *mut c_char;
    let mut eol: *mut c_uchar;
    let state: gz_statep;

    /* check parameters and get internal structure */
    if file.is_null() || buf.is_null() || len < 1 {
        return null_mut();
    }
    state = file as gz_statep;

    /* check that we're reading and that there's no error */
    if (*state).mode != GZ_READ || (*state).err != Z_OK {
        return null_mut();
    }

    /* process a skip request */
    if (*state).seek != 0 {
        (*state).seek = 0;
        if gz_skip(state, (*state).skip) == -1 {
            return null_mut();
        }
    }

    /* copy output bytes up to new line or len - 1, whichever comes first --
       append a terminating zero to the string (we don't check for a zero in
       the contents, let the user worry about that) */
    str = buf;
    left = len as c_uint - 1;
    while left != 0 {
        /* assure that something is in the output buffer */
        while (*state).have == 0 && ((*state).strm.avail_in != 0 || (*state).eof == 0) {
            if gz_make(state) == -1 {
                return null_mut();      /* error */
            }
        }
        if (*state).have == 0 {         /* end of file */
            if buf == str {             /* got bupkus */
                return null_mut();
            }
            break;                      /* got something -- return it */
        }

        /* look for end-of-line in current output buffer */
        n = if (*state).have > left { left } else { (*state).have };
        eol = memchr((*state).next as voidpc, b'\n' as c_int, n as usize) as *mut c_uchar;
        if !eol.is_null() {
            n = eol.offset_from((*state).next) as c_uint + 1;
        }

        /* copy through end-of-line, or remainder if not found */
        copy_nonoverlapping((*state).next, buf as *mut c_uchar, n as usize);
        (*state).have -= n;
        (*state).next = (*state).next.add(n as usize);
        (*state).pos += n as z_off64_t;
        left -= n;
        buf = buf.add(n as usize);
        if !eol.is_null() {
            break;
        }
    }

    /* found end-of-line or out of space -- terminate string and return it */
    *buf = 0;
    str
}

/* -- see zlib.rs -- */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzdirect(file: gzFile) -> c_int {
    let state: gz_statep;

    /* get internal structure */
    if file.is_null() {
        return 0;
    }
    state = file as gz_statep;

    /* check that we're reading */
    if (*state).mode != GZ_READ {
        return 0;
    }

    /* if the state is not known, but we can find out, then do so (this is
       mainly for right after a gzopen() or gzdopen()) */
    if (*state).how == LOOK && (*state).have == 0 {
        gz_head(state);
    }

    /* return 1 if reading direct, 0 if decompressing a gzip stream */
    (*state).direct
}

/* -- see zlib.rs -- */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzclose_r(file: gzFile) -> c_int {
    let ret: c_int;
    let state: gz_statep;

    /* get internal structure */
    if file.is_null() {
        return Z_STREAM_ERROR;
    }
    state = file as gz_statep;

    /* check that we're reading */
    if (*state).mode != GZ_READ {
        return Z_STREAM_ERROR;
    }

    /* free memory and close file */
    if (*state).size != 0 {
        inflateEnd(&raw mut (*state).strm);
        free((*state).out as voidp);
        free((*state).r#in as voidp);
    }
    gz_error(state, Z_OK, null());
    free((*state).path as voidp);
    ret = close((*state).fd);
    free(state as voidp);
    if ret != 0 { Z_ERRNO } else { Z_OK }
}
