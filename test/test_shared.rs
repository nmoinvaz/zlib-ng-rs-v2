use std::ffi::{c_char, c_int};

pub const hello: *const c_char = c"hello, hello!".as_ptr();
pub const hello_len: c_int = size_of_val(b"hello, hello!\0") as c_int;
