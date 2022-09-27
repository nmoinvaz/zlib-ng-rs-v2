use std::ffi::{c_char, c_int};

/* Test definitions that can be used in the original zlib build environment. */

/* "hello world" would be more standard, but the repeated "hello"
 * stresses the compression code better, sorry...
 */
pub const hello: *const c_char = c"hello, hello!".as_ptr();
pub const hello_len: c_int = size_of_val(b"hello, hello!\0") as c_int;
