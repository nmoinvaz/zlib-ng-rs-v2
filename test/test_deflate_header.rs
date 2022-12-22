/* test_deflate_header.rs - Test deflateSetHeader() with small buffers */

use crate::test_shared::*;
use std::ffi::{c_char, c_int, c_void};
use std::mem::zeroed;
use z::zbuild::z_size_t;
use z::zlib::*;

unsafe extern "C" {
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
    fn strlen(s: *const c_char) -> usize;
}

#[test]
fn deflate_header() {
    unsafe {
        let mut c_stream: z_stream = zeroed();
        let head: *mut gz_header;
        let mut compr: [u8; 128] = [0; 128];
        let compr_len: z_size_t = size_of_val(&compr) as _;
        let mut err: c_int;

        head = calloc(1, size_of::<gz_header>()) as *mut gz_header;
        assert!(!head.is_null());

        /* gzip */
        err = deflateInit2(&mut c_stream, Z_DEFAULT_COMPRESSION, Z_DEFLATED, MAX_WBITS + 16, 8, Z_DEFAULT_STRATEGY);
        assert_eq!(err, Z_OK);

        (*head).text = 1;
        (*head).comment = c"comment".as_ptr() as *mut u8;
        (*head).name = c"name".as_ptr() as *mut u8;
        (*head).hcrc = 1;
        (*head).extra = c"extra".as_ptr() as *mut u8;
        (*head).extra_len = strlen((*head).extra as *const c_char) as u32;

        err = deflateSetHeader(&mut c_stream, head);
        assert_eq!(err, Z_OK);

        deflateBound(&mut c_stream, compr_len as _);

        c_stream.next_in  = hello as _;
        c_stream.next_out = compr.as_mut_ptr();

        while c_stream.total_in != hello_len as _ && c_stream.total_out < compr_len as _ {
            c_stream.avail_in = 1; /* force small buffers */
            c_stream.avail_out = 1;
            err = deflate(&mut c_stream, Z_NO_FLUSH);
            assert_eq!(err, Z_OK);
        }

        /* Finish the stream, still forcing small buffers: */
        loop {
            c_stream.avail_out = 1;
            err = deflate(&mut c_stream, Z_FINISH);
            if err == Z_STREAM_END {
                break;
            }
            assert_eq!(err, Z_OK);
        }

        /* Check CRC32. */
        assert_eq!(c_stream.adler, 0xb56c3f9d);

        err = deflateEnd(&mut c_stream);
        assert_eq!(err, Z_OK);

        free(head as *mut c_void);
    }
}
