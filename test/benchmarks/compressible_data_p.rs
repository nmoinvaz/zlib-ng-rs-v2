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

/* Copies the string with its zero byte and returns its length without it. */
unsafe fn sprintf(dest: *mut u8, src: &[u8]) -> usize {
    copy_nonoverlapping(src.as_ptr(), dest, src.len());
    src.len() - 1
}

// Alloc and initialize buffer with highly compressible data,
// interspersed with small amounts of random data and 3-byte matches.
pub unsafe fn gen_compressible_data(bufsize: c_int) -> *mut u8 {
    let teststr1 = b"Hello hello World broken Test tast mello.\0";
    let teststr2 = b"llollollollollo He Te me orld\0";
    let teststr3 = b"bro\0";
    let mut loops = 0;

    let buffer = malloc(bufsize as usize + 96) as *mut u8; // Need extra space for init loop overrun
    if buffer.is_null() {
        return null_mut();
    }

    let mut pos = 0;
    while pos < bufsize as usize {
        pos += sprintf(buffer.add(pos), teststr1);
        *buffer.add(pos) = (rand() & 0xFF) as u8;
        pos += 1;
        // Every so often, add a few other little bits to break the pattern
        if loops % 13 == 0 {
            pos += sprintf(buffer.add(pos), teststr3);
            *buffer.add(pos) = (rand() & 0xFF) as u8;
            pos += 1;
        }
        if loops % 300 == 0 { // Only found once or twice per window
            pos += sprintf(buffer.add(pos), teststr2);
        }
        loops += 1;
    }
    buffer
}
