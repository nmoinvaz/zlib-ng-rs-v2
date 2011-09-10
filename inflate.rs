/* inflate.rs -- zlib interface to inflate modules
 * Copyright (C) 1995-1998 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::adler32::adler32;
use crate::infblock::*;
use crate::zutil::*;
use core::ffi::{c_char, c_int};
use inflate_mode::*;

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
enum inflate_mode {
    METHOD, /* waiting for method byte */
    FLAG,   /* waiting for flag byte */
    DICT4,  /* four dictionary check bytes to go */
    DICT3,  /* three dictionary check bytes to go */
    DICT2,  /* two dictionary check bytes to go */
    DICT1,  /* one dictionary check byte to go */
    DICT0,  /* waiting for inflateSetDictionary */
    BLOCKS, /* decompressing blocks */
    CHECK4, /* four check bytes to go */
    CHECK3, /* three check bytes to go */
    CHECK2, /* two check bytes to go */
    CHECK1, /* one check byte to go */
    DONE,   /* finished check, done */
    BAD,    /* got an error--stay here */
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
    blocks: *mut inflate_blocks_statef, /* current inflate_blocks state */
}

#[repr(C)]
union inflate_sub {
    method: uInt,         /* if FLAGS, method byte */
    check: inflate_check, /* if CHECK, check values to compare */
    marker: uInt,         /* if BAD, inflateSync's marker bytes count */
}

#[repr(C)]
#[derive(Clone, Copy)]
struct inflate_check {
    was: uLong,  /* computed check value */
    need: uLong, /* stream check value */
}


#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflateReset(z: z_streamp) -> c_int {
    if z.is_null() || (*z).state.is_null() {
        return Z_STREAM_ERROR;
    }
    let state = (*z).state as *mut inflate_state;
    (*z).total_out = 0;
    (*z).total_in = 0;
    (*z).msg = core::ptr::null_mut();
    (*state).mode = if (*state).nowrap != 0 { BLOCKS } else { METHOD };
    inflate_blocks_reset((*state).blocks, z, core::ptr::null_mut());
    Tracev!("inflate: reset\n");
    Z_OK
}


#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflateEnd(z: z_streamp) -> c_int {
    if z.is_null() || (*z).state.is_null() || (*z).zfree.is_none() {
        return Z_STREAM_ERROR;
    }
    let state = (*z).state as *mut inflate_state;
    if !(*state).blocks.is_null() {
        inflate_blocks_free((*state).blocks, z);
    }
    ZFREE!(z, state);
    (*z).state = core::ptr::null_mut();
    Tracev!("inflate: end\n");
    Z_OK
}


#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflateInit2_(
    z: z_streamp,
    mut w: c_int,
    version: *const c_char,
    stream_size: c_int,
) -> c_int {
    if version.is_null() || *version != *ZLIB_VERSION.as_ptr() ||
        stream_size != size_of::<z_stream>() as c_int {
        return Z_VERSION_ERROR;
    }

    /* initialize state */
    if z.is_null() {
        return Z_STREAM_ERROR;
    }
    (*z).msg = core::ptr::null_mut();
    if (*z).zalloc.is_none() {
        (*z).zalloc = Some(zcalloc);
        (*z).opaque = core::ptr::null_mut();
    }
    if (*z).zfree.is_none() {
        (*z).zfree = Some(zcfree);
    }
    (*z).state = ZALLOC!(z, 1, size_of::<inflate_state>()) as *mut internal_state;
    if (*z).state.is_null() {
        return Z_MEM_ERROR;
    }
    let state = (*z).state as *mut inflate_state;
    (*state).blocks = core::ptr::null_mut();

    /* handle undocumented nowrap option (no zlib header or check) */
    (*state).nowrap = 0;
    if w < 0 {
        w = -w;
        (*state).nowrap = 1;
    }

    /* set window size */
    if w < 8 || w > 15 {
        inflateEnd(z);
        return Z_STREAM_ERROR;
    }
    (*state).wbits = w as uInt;

    /* create inflate_blocks state */
    (*state).blocks = inflate_blocks_new(z, if (*state).nowrap != 0 { None } else { Some(adler32) }, 1 << w);
    if (*state).blocks.is_null() {
        inflateEnd(z);
        return Z_MEM_ERROR;
    }
    Tracev!("inflate: allocated\n");

    /* reset state */
    inflateReset(z);
    Z_OK
}


#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflateInit_(z: z_streamp, version: *const c_char, stream_size: c_int) -> c_int {
    inflateInit2_(z, DEF_WBITS, version, stream_size)
}


#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflate(z: z_streamp, f: c_int) -> c_int {
    let mut r: c_int;
    let mut b: uInt;

    macro_rules! NEEDBYTE {
        () => {
            if (*z).avail_in == 0 {
                return r;
            }
            if f != Z_FINISH {
                r = Z_OK;
            }
        };
    }
    macro_rules! NEXTBYTE {
        () => {{
            (*z).avail_in -= 1;
            (*z).total_in += 1;
            (*z).next_in = (*z).next_in.add(1);
            *(*z).next_in.sub(1)
        }};
    }

    if z.is_null() || (*z).state.is_null() || (*z).next_in.is_null() || f < 0 {
        return Z_STREAM_ERROR;
    }
    let state = (*z).state as *mut inflate_state;
    r = Z_BUF_ERROR;
    loop {
        match (*state).mode {
            METHOD => {
                NEEDBYTE!();
                (*state).sub.method = NEXTBYTE!() as uInt;
                if (*state).sub.method & 0xf != Z_DEFLATED as uInt {
                    (*state).mode = BAD;
                    (*z).msg = c"unknown compression method".as_ptr().cast_mut();
                    (*state).sub.marker = 5; /* can't try inflateSync */
                    continue;
                }
                if ((*state).sub.method >> 4) + 8 > (*state).wbits {
                    (*state).mode = BAD;
                    (*z).msg = c"invalid window size".as_ptr().cast_mut();
                    (*state).sub.marker = 5; /* can't try inflateSync */
                    continue;
                }
                (*state).mode = FLAG;
            }
            FLAG => {
                NEEDBYTE!();
                b = NEXTBYTE!() as uInt;
                if (((*state).sub.method << 8) + b) % 31 != 0 {
                    (*state).mode = BAD;
                    (*z).msg = c"incorrect header check".as_ptr().cast_mut();
                    (*state).sub.marker = 5; /* can't try inflateSync */
                    continue;
                }
                Tracev!("inflate: zlib header ok\n");
                if b & PRESET_DICT == 0 {
                    (*state).mode = BLOCKS;
                    continue;
                }
                (*state).mode = DICT4;
            }
            DICT4 => {
                NEEDBYTE!();
                (*state).sub.check.need = (NEXTBYTE!() as uLong) << 24;
                (*state).mode = DICT3;
            }
            DICT3 => {
                NEEDBYTE!();
                (*state).sub.check.need += (NEXTBYTE!() as uLong) << 16;
                (*state).mode = DICT2;
            }
            DICT2 => {
                NEEDBYTE!();
                (*state).sub.check.need += (NEXTBYTE!() as uLong) << 8;
                (*state).mode = DICT1;
            }
            DICT1 => {
                NEEDBYTE!();
                (*state).sub.check.need += NEXTBYTE!() as uLong;
                (*z).adler = (*state).sub.check.need;
                (*state).mode = DICT0;
                return Z_NEED_DICT;
            }
            DICT0 => {
                (*state).mode = BAD;
                (*z).msg = c"need dictionary".as_ptr().cast_mut();
                (*state).sub.marker = 0; /* can try inflateSync */
                return Z_STREAM_ERROR;
            }
            BLOCKS => {
                r = inflate_blocks((*state).blocks, z, r);
                if r == Z_DATA_ERROR {
                    (*state).mode = BAD;
                    (*state).sub.marker = 0; /* can try inflateSync */
                    continue;
                }
                if r != Z_STREAM_END {
                    return if f == Z_FINISH && r == Z_OK { Z_BUF_ERROR } else { r };
                }
                r = Z_OK;
                inflate_blocks_reset((*state).blocks, z, &raw mut (*state).sub.check.was);
                if (*state).nowrap != 0 {
                    (*state).mode = DONE;
                    continue;
                }
                (*state).mode = CHECK4;
                if f == Z_FINISH {
                    r = Z_BUF_ERROR;
                }
            }
            CHECK4 => {
                NEEDBYTE!();
                (*state).sub.check.need = (NEXTBYTE!() as uLong) << 24;
                (*state).mode = CHECK3;
            }
            CHECK3 => {
                NEEDBYTE!();
                (*state).sub.check.need += (NEXTBYTE!() as uLong) << 16;
                (*state).mode = CHECK2;
            }
            CHECK2 => {
                NEEDBYTE!();
                (*state).sub.check.need += (NEXTBYTE!() as uLong) << 8;
                (*state).mode = CHECK1;
            }
            CHECK1 => {
                NEEDBYTE!();
                (*state).sub.check.need += NEXTBYTE!() as uLong;

                if (*state).sub.check.was != (*state).sub.check.need {
                    (*state).mode = BAD;
                    (*z).msg = c"incorrect data check".as_ptr().cast_mut();
                    (*state).sub.marker = 5; /* can't try inflateSync */
                    continue;
                }
                Tracev!("inflate: zlib check ok\n");
                (*state).mode = DONE;
            }
            DONE => return Z_STREAM_END,
            BAD => return Z_DATA_ERROR,
        }
    }
}


#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflateSetDictionary(
    z: z_streamp,
    mut dictionary: *const Bytef,
    dictLength: uInt,
) -> c_int {
    let mut length: uInt = dictLength;

    if z.is_null() || (*z).state.is_null() || (*((*z).state as *mut inflate_state)).mode != DICT0 {
        return Z_STREAM_ERROR;
    }
    let state = (*z).state as *mut inflate_state;
    if adler32(1, dictionary, dictLength) != (*z).adler {
        return Z_DATA_ERROR;
    }
    (*z).adler = 1;

    if length >= 1 << (*state).wbits {
        length = (1 << (*state).wbits) - 1;
        dictionary = dictionary.add((dictLength - length) as usize);
    }
    inflate_set_dictionary((*state).blocks, dictionary, length);
    (*state).mode = BLOCKS;
    Z_OK
}


#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflateSync(z: z_streamp) -> c_int {
    let mut n: uInt;           /* number of bytes to look at */
    let mut p: *mut Bytef;     /* pointer to bytes */
    let mut m: uInt;           /* number of marker bytes found in a row */
    let (r, w): (uLong, uLong); /* temporaries to save total_in and total_out */

    /* set up */
    if z.is_null() || (*z).state.is_null() {
        return Z_STREAM_ERROR;
    }
    let state = (*z).state as *mut inflate_state;
    if (*state).mode != BAD {
        (*state).mode = BAD;
        (*state).sub.marker = 0;
    }
    n = (*z).avail_in;
    if n == 0 {
        return Z_BUF_ERROR;
    }
    p = (*z).next_in;
    m = (*state).sub.marker;

    /* search */
    while n != 0 && m < 4 {
        static mark: [Byte; 4] = [0, 0, 0xff, 0xff];
        if *p == mark[m as usize] {
            m += 1;
        } else if *p != 0 {
            m = 0;
        } else {
            m = 4 - m;
        }
        p = p.add(1);
        n -= 1;
    }

    /* restore */
    (*z).total_in += p.offset_from((*z).next_in) as uLong;
    (*z).next_in = p;
    (*z).avail_in = n;
    (*state).sub.marker = m;

    /* return no joy or set up to restart on a new block */
    if m != 4 {
        return Z_DATA_ERROR;
    }
    r = (*z).total_in;
    w = (*z).total_out;
    inflateReset(z);
    (*z).total_in = r;
    (*z).total_out = w;
    (*state).mode = BLOCKS;
    Z_OK
}


/* Returns true if inflate is currently at the end of a block generated
 * by Z_SYNC_FLUSH or Z_FULL_FLUSH. This function is used by one PPP
 * implementation to provide an additional safety check. PPP uses Z_SYNC_FLUSH
 * but removes the length bytes of the resulting empty stored block. When
 * decompressing, PPP checks that at the end of input packet, inflate is
 * waiting for these length bytes.
 */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn inflateSyncPoint(z: z_streamp) -> c_int {
    if z.is_null() || (*z).state.is_null() || (*((*z).state as *mut inflate_state)).blocks.is_null() {
        return Z_STREAM_ERROR;
    }
    inflate_blocks_sync_point((*((*z).state as *mut inflate_state)).blocks)
}
