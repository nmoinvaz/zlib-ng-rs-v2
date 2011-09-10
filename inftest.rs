use gz::zutil::*;
use std::ffi::{CStr, c_int};
use std::io::{Read, Write, stdin, stdout};

/* This test is in honor of Ed Hamrick who suggested that the interface
   to inflate be a byte at a time--this implements that, and is, of course,
   monumentally slow.  It has the virtue though of stressing the push-pull
   interface for testing purposes. */

unsafe fn string(s: *const std::ffi::c_char) -> String {
    CStr::from_ptr(s).to_string_lossy().into_owned()
}

fn main() {
    unsafe {
        let mut r: c_int;
        let mut c: Byte;
        let mut z: z_stream = std::mem::zeroed();
        let mut out = stdout().lock();

        z.zalloc = None;
        z.zfree = None;
        r = inflateInit(&mut z);
        if r != Z_OK {
            eprintln!("init error: {}", string(z_errmsg[(1 - r) as usize]));
        }
        for a in stdin().lock().bytes().map_while(Result::ok) {
            /* feed one byte of input */
            z.avail_out = 0;
            c = a;
            z.next_in = &mut c;
            z.avail_in = 1;
            r = inflate(&mut z, 0);
            if r == Z_STREAM_END {
                break;
            }
            if r != Z_OK {
                eprintln!("inflate error: {}", string(z_errmsg[(1 - r) as usize]));
                break;
            }
            if z.avail_in != 0 {
                eprintln!("inflate didn't eat byte and didn't say buf err!");
                break;
            }

            /* empty output one byte at a time */
            loop {
                z.next_out = &mut c;
                z.avail_out = 1;
                r = inflate(&mut z, 0);
                if r == Z_STREAM_END {
                    break;
                }
                if r != Z_OK && r != Z_BUF_ERROR {
                    eprintln!("inflate error: {}", string(z_errmsg[(1 - r) as usize]));
                    break;
                }
                if z.avail_out == 0 {
                    let _ = out.write_all(&[c]);
                } else {
                    break;
                }
            }
            if r != Z_OK && r != Z_BUF_ERROR {
                break;
            }
        }
        inflateEnd(&mut z);
        let _ = out.flush();
        eprintln!("{} bytes in, {} bytes out", z.total_in, z.total_out);
        if !z.msg.is_null() {
            eprintln!("msg is <{}>", string(z.msg));
        }
    }
}
