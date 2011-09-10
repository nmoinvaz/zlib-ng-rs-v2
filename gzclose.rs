/* gzclose.rs -- zlib gzclose() function
 * Copyright (C) 2004, 2010 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#![cfg(not(feature = "old_gzio"))]

use crate::gzguts::*;
use core::ffi::c_int;

/* gzclose() is in a separate file so that it is linked in only if it is used.
   That way the other gzclose functions can be used instead to avoid linking in
   unneeded compression or decompression routines. */
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gzclose(file: gzFile) -> c_int {
    #[cfg(not(feature = "no_gzcompress"))]
    {
        let state: gz_statep;

        if file.is_null() {
            return Z_STREAM_ERROR;
        }
        state = file as gz_statep;

        if (*state).mode == GZ_READ { gzclose_r(file) } else { gzclose_w(file) }
    }
    #[cfg(feature = "no_gzcompress")]
    {
        gzclose_r(file)
    }
}
