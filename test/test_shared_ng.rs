pub use crate::test_shared::*;
use std::ffi::c_int;
use z::zlib::*;

/* Test definitions that can only be used in the zlib-ng build environment. */

#[inline]
pub unsafe fn deflate_prime_32(stream: *mut z_stream, value: u32) -> c_int {
    #[allow(unused_mut)]
    let mut err: c_int;

    #[cfg(feature = "zlibng_enable_tests")]
    {
        err = deflatePrime(stream, 32, value as c_int);
    }
    #[cfg(not(feature = "zlibng_enable_tests"))]
    {
        /* zlib's deflatePrime() takes at most 16 bits */
        err = deflatePrime(stream, 16, (value & 0xffff) as c_int);
        if err != Z_OK {
            return err;
        }
        err = deflatePrime(stream, 16, (value >> 16) as c_int);
    }

    err
}
