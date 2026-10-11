/* test_inflate_mark.rs - Test inflateMark() when a match does not fit in the output buffer */

use std::ffi::{c_int, c_long, c_void};
use std::mem::zeroed;
use std::ptr::write_bytes;
use z::zconf::MAX_WBITS;
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

/* Raw deflate stream with one fixed block, which holds the literals a to z, a match of
   234 bytes at distance 26, the literals 0 to 9 and A to J, and the end of block code */
static match_stream: [u8; 50] = [
    0x4b, 0x4c, 0x4a, 0x4e, 0x49, 0x4d, 0x4b, 0xcf, 0xc8, 0xcc, 0xca, 0xce, 0xc9, 0xcd, 0xcb, 0x2f,
    0x28, 0x2c, 0x2a, 0x2e, 0x29, 0x2d, 0x2b, 0xaf, 0xa8, 0xac, 0x1a, 0x39, 0x32, 0x06, 0x86, 0x46,
    0xc6, 0x26, 0xa6, 0x66, 0xe6, 0x16, 0x96, 0x8e, 0x4e, 0xce, 0x2e, 0xae, 0x6e, 0xee, 0x1e, 0x9e,
    0x5e, 0x00,
];
const LITERALS_LEN: usize = 26;
const MATCH_LEN: usize = 234;

static match_text: [u8; 281] = *b"abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJ\0";
const MATCH_TEXT_LEN: usize = size_of_val(&match_text) - 1;

/* Fill the state with a pattern, so that a field inflate() does not set cannot pass as zero */
unsafe extern "C" fn alloc_fill(opaque: *mut c_void, items: u32, size: u32) -> *mut c_void {
    let len: usize = items as usize * size as usize;
    let ptr: *mut c_void = malloc(len);
    let _ = opaque;
    if !ptr.is_null() {
        write_bytes(ptr as *mut u8, 0xa5, len);
    }
    ptr
}

unsafe extern "C" fn free_fill(opaque: *mut c_void, ptr: *mut c_void) {
    let _ = opaque;
    free(ptr);
}

/* End the output buffer inside the match and check how much of it inflateMark() reports */
unsafe fn mark_inside_match(out_len: u32) {
    let mut strm: z_stream = zeroed();
    let mut uncompr: [u8; MATCH_TEXT_LEN] = [0; MATCH_TEXT_LEN];
    let mut err: c_int;

    strm.zalloc = Some(alloc_fill);
    strm.zfree = Some(free_fill);

    err = inflateInit2(&mut strm, -MAX_WBITS);
    assert_eq!(err, Z_OK);

    strm.next_in = match_stream.as_ptr();
    strm.avail_in = size_of_val(&match_stream) as u32;
    strm.next_out = uncompr.as_mut_ptr();
    strm.avail_out = out_len;

    err = inflate(&mut strm, Z_NO_FLUSH);
    assert_eq!(err, Z_OK);
    assert_eq!(strm.avail_out, 0);
    /* The lower 16 bits are the number of bytes already written for the match */
    assert_eq!(inflateMark(&mut strm) & 0xffff, (out_len as usize - LITERALS_LEN) as c_long);

    /* The count goes on from there with more output */
    strm.avail_out = 1;
    err = inflate(&mut strm, Z_NO_FLUSH);
    assert_eq!(err, Z_OK);
    assert_eq!(inflateMark(&mut strm) & 0xffff, (out_len as usize - LITERALS_LEN + 1) as c_long);

    strm.avail_out = MATCH_TEXT_LEN as u32 - out_len - 1;
    err = inflate(&mut strm, Z_FINISH);
    assert_eq!(err, Z_STREAM_END);

    assert_eq!(strm.total_out as usize, MATCH_TEXT_LEN);
    assert!(uncompr[..MATCH_TEXT_LEN] == match_text[..MATCH_TEXT_LEN]);

    err = inflateEnd(&mut strm);
    assert_eq!(err, Z_OK);
}

#[test]
fn inflate_mark_inside_match() {
    #[cfg(feature = "s390_dfltcc_inflate")]
    {
        eprintln!("inflateMark is not supported with S390_DFLTCC_INFLATE");
    }
    #[cfg(not(feature = "s390_dfltcc_inflate"))]
    unsafe {
        /* Every output size that ends at least two bytes before the end of the match */
        for out_len in (LITERALS_LEN + 1) as u32..(LITERALS_LEN + MATCH_LEN - 1) as u32 {
            mark_inside_match(out_len);
        }
    }
}

