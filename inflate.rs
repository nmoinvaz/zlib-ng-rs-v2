/* inflate.rs -- zlib interface to inflate modules
 * Copyright (C) 1995 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32::adler32;
use crate::infblock::*;
use crate::infutil::inflate_blocks_state;
use crate::zutil::*;
use core::ffi::c_int;
use inflate_mode::*;

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
enum inflate_mode {
    METHOD, /* waiting for method byte */
    FLAG,   /* waiting for flag byte */
    START,  /* make new blocks state */
    BLOCKS, /* decompressing blocks */
    CHECK4, /* four check bytes to go */
    CHECK3, /* three check bytes to go */
    CHECK2, /* two check bytes to go */
    CHECK1, /* one check byte to go */
    DONE,   /* finished check, done */
    ERROR,  /* got an error--stay here */
}

/* inflate private state */
#[repr(C)]
struct inflate_state {

    /* mode */
    mode: inflate_mode, /* current inflate mode */

    /* mode dependent information */
    sub: inflate_sub, /* submode */

    /* mode independent information */
    nowrap: c_int, /* flag for no wrapper */
    wbits: uInt,   /* log2(window size)  (8..15, defaults to 15) */
}

#[repr(C)]
union inflate_sub {
    method: uInt,                      /* if FLAGS, method byte */
    blocks: *mut inflate_blocks_state, /* if BLOCKS, current state */
    check: inflate_check,              /* if CHECK, check values to compare */
}

#[repr(C)]
#[derive(Clone, Copy)]
struct inflate_check {
    was: uLong,  /* computed check value */
    need: uLong, /* stream check value */
}


#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflateInit(z: *mut z_stream) -> c_int {
    inflateInit2(z, WBITS)
}


#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflateInit2(z: *mut z_stream, mut w: c_int) -> c_int {
    /* initialize state */
    if z.is_null() {
        return Z_STREAM_ERROR;
    }
    if (*z).zalloc.is_none() {
        (*z).zalloc = Some(zcalloc);
    }
    if (*z).zfree.is_none() {
        (*z).zfree = Some(zcfree);
    }
    (*z).total_out = 0;
    (*z).total_in = 0;
    (*z).msg = core::ptr::null_mut();
    (*z).state = ZALLOC!(z, 1, size_of::<inflate_state>()) as *mut internal_state;
    if (*z).state.is_null() {
        return Z_MEM_ERROR;
    }
    let state = (*z).state as *mut inflate_state;
    (*state).mode = METHOD;

    /* handle undocumented nowrap option (no zlib header or check) */
    (*state).nowrap = 0;
    if w < 0 {
        w = -w;
        (*state).nowrap = 1;
        (*state).mode = START;
    }

    /* set window size */
    if w < 8 || w > 15 {
        inflateEnd(z);
        return Z_STREAM_ERROR;
    }
    (*state).wbits = w as uInt;
    Z_OK
}


#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflate(z: *mut z_stream, f: c_int) -> c_int {
    let mut r: c_int;
    let mut b: uInt;
    let mut c: uLong = 0;

    macro_rules! NEXTBYTE {
        () => {{
            (*z).avail_in -= 1;
            (*z).total_in += 1;
            (*z).next_in = (*z).next_in.add(1);
            *(*z).next_in.sub(1)
        }};
    }

    if z.is_null() || (*z).next_in.is_null() {
        return Z_STREAM_ERROR;
    }
    let state = (*z).state as *mut inflate_state;
    r = Z_BUF_ERROR;
    loop {
        match (*state).mode {
            METHOD => {
                if (*z).avail_in == 0 {
                    return r;
                }
                r = Z_OK;
                (*state).sub.method = NEXTBYTE!() as uInt;
                if (*state).sub.method & (0xf != DEFLATED) as uInt != 0 {
                    (*state).mode = ERROR;
                    (*z).msg = c"unknown compression method".as_ptr().cast_mut();
                    return Z_DATA_ERROR;
                }
                if ((*state).sub.method >> 4) + 8 > (*state).wbits {
                    (*state).mode = ERROR;
                    (*z).msg = c"invalid window size".as_ptr().cast_mut();
                    return Z_DATA_ERROR;
                }
                (*state).mode = FLAG;
            }
            FLAG => {
                if (*z).avail_in == 0 {
                    return r;
                }
                r = Z_OK;
                b = NEXTBYTE!() as uInt;
                if b & 0x20 != 0 {
                    (*state).mode = ERROR;
                    (*z).msg = c"invalid reserved bit".as_ptr().cast_mut();
                    return Z_DATA_ERROR;
                }
                if (((*state).sub.method << 8) + b) % 31 != 0 {
                    (*state).mode = ERROR;
                    (*z).msg = c"incorrect header check".as_ptr().cast_mut();
                    return Z_DATA_ERROR;
                }
                (*state).mode = START;
            }
            START => {
                (*state).sub.blocks = inflate_blocks_new(
                    z,
                    if (*state).nowrap != 0 { None } else { Some(adler32) },
                    1 << (*state).wbits,
                );
                if (*state).sub.blocks.is_null() {
                    return Z_MEM_ERROR;
                }
                (*state).mode = BLOCKS;
            }
            BLOCKS => {
                r = inflate_blocks((*state).sub.blocks, z, r);
                if r != Z_STREAM_END {
                    return r;
                }
                inflate_blocks_free((*state).sub.blocks, z, &mut c, &mut r);
                if (*state).nowrap != 0 {
                    if r != -1 {
                        (*z).msg = c"inflate bug--took one too many bytes".as_ptr().cast_mut();
                    }
                    (*state).mode = if r == -1 { DONE } else { ERROR };
                    continue;
                }
                (*state).sub.check.was = c;
                if r != -1 {
                    (*state).sub.check.need = (r as uLong) << 24;
                    (*state).mode = CHECK3;
                    r = Z_OK;
                    continue;
                }
                r = Z_OK;
                (*state).mode = CHECK4;
            }
            CHECK4 => {
                if (*z).avail_in == 0 {
                    return r;
                }
                r = Z_OK;
                (*state).sub.check.need = (NEXTBYTE!() as uLong) << 24;
                (*state).mode = CHECK3;
            }
            CHECK3 => {
                if (*z).avail_in == 0 {
                    return r;
                }
                r = Z_OK;
                (*state).sub.check.need += (NEXTBYTE!() as uLong) << 16;
                (*state).mode = CHECK2;
            }
            CHECK2 => {
                if (*z).avail_in == 0 {
                    return r;
                }
                r = Z_OK;
                (*state).sub.check.need += (NEXTBYTE!() as uLong) << 8;
                (*state).mode = CHECK1;
            }
            CHECK1 => {
                if (*z).avail_in == 0 {
                    return r;
                }
                r = Z_OK;
                (*state).sub.check.need += NEXTBYTE!() as uLong;
                if (*state).sub.check.was != (*state).sub.check.need {
                    (*state).mode = ERROR;
                    (*z).msg = c"incorrect data check".as_ptr().cast_mut();
                    return Z_DATA_ERROR;
                }
                (*state).mode = DONE;
            }
            DONE => return Z_STREAM_END,
            ERROR => return Z_DATA_ERROR,
        }
    }
}


#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflateEnd(z: *mut z_stream) -> c_int {
    let mut c: uLong = 0;
    let mut e: c_int = 0;

    if z.is_null() || (*z).state.is_null() || (*z).zfree.is_none() {
        return Z_STREAM_ERROR;
    }
    let state = (*z).state as *mut inflate_state;
    if (*state).mode == BLOCKS {
        inflate_blocks_free((*state).sub.blocks, z, &mut c, &mut e);
    }
    ZFREE!(z, state);
    (*z).state = core::ptr::null_mut();
    Z_OK
}


/* inflateSync not implemented yet--this just consumes input */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflateSync(z: *mut z_stream) -> c_int {
    if z.is_null() {
        return Z_STREAM_ERROR;
    }
    if (*z).avail_in == 0 {
        return Z_BUF_ERROR;
    }
    loop {
        (*z).total_in += 1;
        (*z).avail_in -= 1;
        if (*z).avail_in == 0 {
            break;
        }
    }
    Z_DATA_ERROR
}


/* inflateReset not fully implemented yet--this frees and reallocates */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflateReset(z: *mut z_stream) -> c_int {
    let r: c_int = inflateEnd(z);

    if r != Z_OK {
        return r;
    }
    inflateInit(z)
}
