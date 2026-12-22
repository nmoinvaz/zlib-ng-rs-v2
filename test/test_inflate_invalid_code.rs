/* test_inflate_invalid_code.rs - Test the reporting of the invalid fixed literal/length codes 286 and 287 */

use std::ffi::{CStr, c_int, c_void};
use std::mem::zeroed;
use std::ptr::null_mut;
use z::zconf::MAX_WBITS;
use z::zlib::*;

/* Raw deflate streams with one fixed block, which holds three literals 'a' and then the
   8-bit code for the invalid symbol 286 or 287. The stream ends with that code. */
static sym286_at_end: [u8; 5] = [0x4b, 0x4c, 0x4c, 0x1c, 0x03];
static sym287_at_end: [u8; 5] = [0x4b, 0x4c, 0x4c, 0x1c, 0x07];
const AT_END_LITERALS: u32 = 3;

/* Raw deflate stream with one fixed block, which holds 40 literals 'a' and then the code
   for the invalid symbol 287, followed by 40 zero bytes so that inflate_fast() decodes it */
static sym287_fast: [u8; 82] = [
    0x4b, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c,
    0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c,
    0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x4c, 0x1c, 0x07, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00,
];
const FAST_LITERALS: u32 = 40;
/* Bytes up to and including the one that holds the last bit of the invalid code */
const FAST_USED: u32 = 42;

/* Inflate the whole stream in one call and expect the invalid code to be reported */
unsafe fn inflate_invalid(stream: &[u8], literals: u32, used: u32) {
    let mut strm: z_stream = zeroed();
    let mut out: [u8; 1024] = [0; 1024];
    let mut err: c_int;

    err = inflateInit2(&mut strm, -MAX_WBITS);
    assert_eq!(err, Z_OK);

    strm.next_in = stream.as_ptr();
    strm.avail_in = stream.len() as u32;
    strm.next_out = out.as_mut_ptr();
    strm.avail_out = out.len() as u32;

    err = inflate(&mut strm, Z_NO_FLUSH);
    assert_eq!(err, Z_DATA_ERROR);
    if cfg!(feature = "s390_dfltcc_inflate") {
        /* DFLTCC sets its own error message and counts input only up to the last valid symbol */
        assert!(!strm.msg.is_null());
        assert!(strm.total_in as u32 <= used);
    } else {
        assert_eq!(CStr::from_ptr(strm.msg), c"invalid literal/length code");
        assert_eq!(strm.total_in as u32, used);
    }
    assert_eq!(strm.total_out as u32, literals);
    for i in 0..literals as usize {
        assert_eq!(out[i], b'a');
    }

    inflateEnd(&mut strm);
}

#[test]
fn sym286_at_end_test() {
    unsafe { inflate_invalid(&sym286_at_end, AT_END_LITERALS, sym286_at_end.len() as u32) };
}

#[test]
fn sym287_at_end_test() {
    unsafe { inflate_invalid(&sym287_at_end, AT_END_LITERALS, sym287_at_end.len() as u32) };
}

#[test]
fn sym287_fast_test() {
    unsafe { inflate_invalid(&sym287_fast, FAST_LITERALS, FAST_USED) };
}

/* Give inflateBack() the whole stream at once */
unsafe extern "C" fn pull_once(desc: *mut c_void, buf: *mut *const u8) -> u32 {
    let strm = desc as *mut z_stream;
    let avail: u32 = (*strm).avail_in;
    *buf = (*strm).next_in;
    (*strm).avail_in = 0;
    avail
}

unsafe extern "C" fn push_none(_desc: *mut c_void, _buf: *mut u8, _len: u32) -> i32 {
    0
}

#[test]
fn back_sym287_at_end() {
    unsafe {
        let mut strm: z_stream = zeroed();
        let mut in_desc: z_stream = zeroed();
        let mut window: [u8; 1 << MAX_WBITS] = [0; 1 << MAX_WBITS];
        let mut err: c_int;

        err = inflateBackInit(&mut strm, MAX_WBITS, window.as_mut_ptr());
        assert_eq!(err, Z_OK);

        in_desc.next_in = sym287_at_end.as_ptr();
        in_desc.avail_in = sym287_at_end.len() as u32;

        err = inflateBack(&mut strm, Some(pull_once), &raw mut in_desc as *mut c_void, Some(push_none), null_mut());
        assert_eq!(err, Z_DATA_ERROR);
        assert_eq!(CStr::from_ptr(strm.msg), c"invalid literal/length code");

        inflateBackEnd(&mut strm);
    }
}
