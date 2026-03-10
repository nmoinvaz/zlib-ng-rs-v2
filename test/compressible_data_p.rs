/* compressible_data_p.rs -- generate compressible data
 * Copyright (C) 2025 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use std::ffi::{c_int, c_void};
use std::ptr::{copy_nonoverlapping, null_mut};

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn rand() -> c_int;
}

#[inline]
unsafe fn append_raw(dest: *mut u8, size: usize, src: *const u8, mut len: usize) -> usize {
    if len > size {
        len = size;
    }
    if len == 0 {
        return 0;
    }
    copy_nonoverlapping(src, dest, len);
    len
}
#[inline]
unsafe fn append_str(dest: *mut u8, size: usize, src: &[u8]) -> usize {
    append_raw(dest, size, src.as_ptr(), src.len())
}
#[inline]
unsafe fn append_uint8_t(dest: *mut u8, size: usize, src: u8) -> usize {
    append_raw(dest, size, &src, 1)
}

// Alloc and initialize buffer with highly compressible data,
// interspersed with small amounts of random data and 3-byte matches.
pub unsafe fn gen_compressible_data(bufsize: usize) -> *mut u8 {
    let teststr1 = b"Hello hello World broken Test tast mello.";
    let teststr2 = b"llollollollollo He Te me orld";
    let teststr3 = b"bro";
    let mut loops = 0;

    let buffer = malloc(bufsize) as *mut u8;
    if buffer.is_null() {
        return null_mut();
    }

    let mut pos = 0;
    while pos < bufsize {
        pos += append_str(buffer.add(pos), bufsize - pos, teststr1);
        pos += append_uint8_t(buffer.add(pos), bufsize - pos, (rand() & 0xFF) as u8);
        // Every so often, add a few other little bits to break the pattern
        if loops % 13 == 0 {
            pos += append_str(buffer.add(pos), bufsize - pos, teststr3);
            pos += append_uint8_t(buffer.add(pos), bufsize - pos, (rand() & 0xFF) as u8);
        }
        if loops % 300 == 0 { // Only found once or twice per window
            pos += append_str(buffer.add(pos), bufsize - pos, teststr2);
        }
        loops += 1;
    }
    if bufsize > 0 {
        *buffer.add(bufsize - 1) = 0;
    }
    buffer
}
