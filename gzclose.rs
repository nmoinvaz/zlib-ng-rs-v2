/* gzclose.rs -- zlib gzclose() function
 * Copyright (C) 2004, 2010 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::gzguts::*;
use core::ffi::c_int;

/* gzclose() is in a separate file so that it is linked in only if it is used.
   That way the other gzclose functions can be used instead to avoid linking in
   unneeded compression or decompression routines. */
#[cfg_attr(feature = "zlib_compat", unsafe(no_mangle))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = "zng_gzclose"))]
pub unsafe extern "C" fn gzclose(file: gzFile) -> c_int {
    #[cfg(not(feature = "no_gzcompress"))]
    {
        let state: *mut gz_state;

        if file.is_null() {
            return Z_STREAM_ERROR;
        }
        state = file as *mut gz_state;

        if (*state).mode == GZ_READ { gzclose_r(file) } else { gzclose_w(file) }
    }
    #[cfg(feature = "no_gzcompress")]
    {
        gzclose_r(file)
    }
}
