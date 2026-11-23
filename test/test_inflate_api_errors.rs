/* test_inflate_api_errors.rs - Verify that the inflate-family API functions reject invalid parameters */

use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::zeroed;
use std::ptr::{copy_nonoverlapping, null, null_mut, write_bytes};
use std::slice::from_raw_parts;
use z::zbuild::z_uintmax_t;
use z::zconf::{MAX_MEM_LEVEL, MAX_WBITS, MIN_WBITS};
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
    fn strstr(haystack: *const c_char, needle: *const c_char) -> *mut c_char;
    fn strlen(s: *const c_char) -> usize;
}

/* A zeroed stream stands in for an uninitialized (or already ended) stream. */
unsafe fn zeroed_stream() -> z_stream {
    let strm: z_stream = zeroed();
    strm
}

/* ========================================================================== */
/* Induced allocation failures (after test/infcover.c)                        */
/* ========================================================================== */

/* A memory zone that counts allocations and can be told to fail after a
 * number of successful ones. Allocations are filled with 0xa5 so the code is
 * not allowed to rely on zeroed memory, as in infcover. */
struct mem_zone {
    allocs: c_int,     /* successful allocations so far */
    frees: c_int,      /* frees so far */
    fail_after: c_int, /* fail once this many allocations have succeeded */
}

unsafe extern "C" fn zone_alloc(opaque: *mut c_void, count: u32, size: u32) -> *mut c_void {
    let zone: *mut mem_zone = opaque as *mut mem_zone;
    if zone.is_null() || (*zone).allocs >= (*zone).fail_after {
        return null_mut();
    }
    let ptr: *mut c_void = malloc(count as usize * size as usize);
    if ptr.is_null() {
        return null_mut();
    }
    write_bytes(ptr as *mut u8, 0xa5, count as usize * size as usize);
    (*zone).allocs += 1;
    ptr
}

unsafe extern "C" fn zone_free(opaque: *mut c_void, ptr: *mut c_void) {
    let zone: *mut mem_zone = opaque as *mut mem_zone;
    if zone.is_null() {
        return;
    }
    /* Count real frees only; free(NULL) is a no-op. */
    (*zone).frees += !ptr.is_null() as c_int;
    free(ptr);
}

/* Point the stream's allocator at the zone. */
unsafe fn install_zone(strm: *mut z_stream, zone: *mut mem_zone) {
    (*strm).zalloc = Some(zone_alloc);
    (*strm).zfree = Some(zone_free);
    (*strm).opaque = zone as *mut c_void;
}

/* ========================================================================== */
/* zng_inflateInit / zng_inflateInit2                                         */
/* ========================================================================== */

/* inflateInit() and inflateInit2() with a NULL stream:
 * - both are rejected with Z_STREAM_ERROR without touching anything. */
#[test]
fn init_null_stream() {
    unsafe {
        assert_eq!(inflateInit(null_mut()), Z_STREAM_ERROR);
        assert_eq!(inflateInit2(null_mut(), MAX_WBITS), Z_STREAM_ERROR);
    }
}

/* inflateInit2() with windowBits outside the documented ranges:
 * - magnitudes 1..MIN_WBITS-1 are rejected with Z_STREAM_ERROR, except where
 *   inflateReset2()'s `windowBits &= MAX_WBITS` fold changes the value (see
 *   comment in the loop);
 * - a raw window smaller than MIN_WBITS (windowBits < -MAX_WBITS) is rejected
 *   with Z_STREAM_ERROR. */
#[test]
fn init2_window_bits_rejected() {
    unsafe {
        for window_bits in 1..MIN_WBITS {
            /* Non-negative windowBits are folded through `&= MAX_WBITS` before the
             * range check. When MAX_WBITS is not 2^n-1 (the headers allow e.g. 12)
             * that fold can map a too-small value onto 0, which inflateReset2()
             * accepts as its no-window mode. Only assert rejection where the mask
             * leaves the value untouched; with MAX_WBITS == 15 every iteration is
             * checked. */
            if (window_bits & MAX_WBITS) != window_bits {
                continue;
            }
            let mut strm: z_stream = zeroed_stream();
            assert_eq!(inflateInit2(&mut strm, window_bits), Z_STREAM_ERROR, "windowBits={}", window_bits);
        }
        {
            let mut strm: z_stream = zeroed_stream();
            assert_eq!(inflateInit2(&mut strm, -(MAX_WBITS + 1)), Z_STREAM_ERROR);
        }
    }
}

/* inflateInit2() with the boundary values of every documented windowBits
 * range:
 * - raw windows (-MAX_WBITS..-MIN_WBITS), zlib windows (MIN_WBITS..MAX_WBITS)
 *   and gzip windows (MAX_WBITS + 16) initialize successfully;
 * - MAX_WBITS + 32 selects the combined zlib+gzip wrapper and is the largest
 *   accepted value; inflateReset2() keeps only its low bits, so any larger
 *   offset would mask down below MIN_WBITS in reduced-MAX_WBITS builds;
 * - 0 is accepted as the no-window, no-checks mode;
 * - each successful init can be released with inflateEnd() == Z_OK. */
#[test]
fn init2_window_bits_accepted() {
    unsafe {
        let window_bits: [i32; 7] = [-MAX_WBITS, -MIN_WBITS, 0, MIN_WBITS, MAX_WBITS,
            MAX_WBITS + 16, MAX_WBITS + 32];
        for i in 0..window_bits.len() {
            let mut strm: z_stream = zeroed_stream();
            assert_eq!(inflateInit2(&mut strm, window_bits[i]), Z_OK, "windowBits={}", window_bits[i]);
            assert_eq!(inflateEnd(&mut strm), Z_OK, "windowBits={}", window_bits[i]);
        }
    }
}

/* inflateInit() when the first allocation fails:
 * - Z_MEM_ERROR is returned;
 * - nothing was allocated, so nothing may be leaked and no state exists. */
#[test]
fn init_alloc_failure() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut zone: mem_zone = zeroed();
        zone.fail_after = 0; /* fail the very first allocation */
        install_zone(&mut strm, &mut zone);

        assert_eq!(inflateInit(&mut strm), Z_MEM_ERROR);
        /* Nothing was allocated, so nothing may be leaked, and no state exists. */
        assert_eq!(zone.allocs, 0);
        assert_eq!(zone.frees, 0);
        assert!(strm.state.is_null());
    }
}

/* inflateInit() after a failed initialization:
 * - the first init fails with Z_MEM_ERROR;
 * - the same stream initializes fine once allocation succeeds, using exactly
 *   one allocation (inflate uses a single combined buffer);
 * - inflateEnd releases that single allocation. */
#[test]
fn init_recover_after_alloc_failure() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut zone: mem_zone = zeroed();
        zone.fail_after = 0;
        install_zone(&mut strm, &mut zone);

        assert_eq!(inflateInit(&mut strm), Z_MEM_ERROR);

        /* The same stream works once the allocation succeeds. */
        zone.fail_after = 1;
        assert_eq!(inflateInit(&mut strm), Z_OK);
        assert_eq!(zone.allocs, 1);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
        assert_eq!(zone.frees, 1);
    }
}

/* ========================================================================== */
/* zng_inflate / zng_inflateEnd                                               */
/* ========================================================================== */

/* A fixed message used to build zlib streams for the inflate() tests. */
static kMessage: &CStr = c"hello inflate world";

/* Compress kMessage into buffer with default settings; returns the number of
 * compressed bytes written, or 0 if compression fails. */
unsafe fn compress_message(buffer: *mut u8, buffer_size: usize) -> usize {
    let mut strm: z_stream = zeroed_stream();
    if deflateInit(&mut strm, Z_DEFAULT_COMPRESSION) != Z_OK {
        return 0;
    }
    strm.next_in = kMessage.as_ptr() as *const u8;
    strm.avail_in = strlen(kMessage.as_ptr()) as u32;
    strm.next_out = buffer;
    strm.avail_out = buffer_size as u32;
    let ret: i32 = deflate(&mut strm, Z_FINISH);
    deflateEnd(&mut strm);
    if ret == Z_STREAM_END { strm.total_out as usize } else { 0 }
}

/* inflate() with a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn inflate_null_stream() {
    unsafe {
        assert_eq!(inflate(null_mut(), Z_NO_FLUSH), Z_STREAM_ERROR);
    }
}

/* inflate() on an initialized stream with a NULL output buffer:
 * - rejected with Z_STREAM_ERROR even though input is available. */
#[test]
fn inflate_null_output_buffer() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);
        let mut compressed: [u8; 64] = [0; 64];
        let compressed_len: usize = compress_message(compressed.as_mut_ptr(), size_of_val(&compressed));
        assert!(compressed_len > 0);

        strm.next_in = compressed.as_ptr();
        strm.avail_in = compressed_len as u32;
        strm.next_out = null_mut();
        strm.avail_out = 64;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_STREAM_ERROR);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflate() on an initialized stream with a NULL input pointer but non-zero
 * avail_in:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn inflate_null_input_with_avail() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);

        strm.next_in = null();
        strm.avail_in = 4;
        let mut output: [u8; 64] = [0; 64];
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_STREAM_ERROR);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflate() on a fresh stream with no input and an available output buffer:
 * - the call makes no progress and returns Z_BUF_ERROR;
 * - a NULL next_in with avail_in == 0 is legal (this is how callers wait for
 *   more input), so the error must come from the no-progress rule, not the
 *   entry checks; nothing is consumed or produced. */
#[test]
fn inflate_no_progress() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);

        let mut output: [u8; 64] = [0; 64];
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_BUF_ERROR);
        assert_eq!(strm.total_in, 0);
        assert_eq!(strm.total_out, 0);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflate() on a zlib stream whose header fails the mod-31 check:
 * - rejected with Z_DATA_ERROR and the "incorrect header check" message;
 * - only the two header bytes are consumed. */
#[test]
fn inflate_corrupt_header_check() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);
        let mut compressed: [u8; 64] = [0; 64];
        let compressed_len: usize = compress_message(compressed.as_mut_ptr(), size_of_val(&compressed));
        assert!(compressed_len > 0);
        /* Flip the lowest FLG bit so (CMF*256 + FLG) % 31 != 0. */
        compressed[1] ^= 0x01;

        let mut output: [u8; 64] = [0; 64];
        strm.next_in = compressed.as_ptr();
        strm.avail_in = compressed_len as u32;
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_DATA_ERROR);
        assert!(!strstr(if !strm.msg.is_null() { strm.msg } else { c"".as_ptr() }, c"incorrect header check".as_ptr()).is_null());
        assert_eq!(strm.total_in, 2);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflate() on a stream whose header passes the mod-31 check but names a
 * compression method other than deflate:
 * - rejected with Z_DATA_ERROR and the "unknown compression method" message.
 * CMF = 0x77 (method 7, CINFO 7) with FLG = 0x09 satisfies (0x7709) % 31 == 0. */
#[test]
fn inflate_unknown_compression_method() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);

        let header: [u8; 3] = [0x77, 0x09, 0x00];
        let mut output: [u8; 64] = [0; 64];
        strm.next_in = header.as_ptr();
        strm.avail_in = size_of_val(&header) as u32;
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_DATA_ERROR);
        assert!(!strstr(if !strm.msg.is_null() { strm.msg } else { c"".as_ptr() }, c"unknown compression method".as_ptr()).is_null());
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflate() on a stream whose header declares a window larger than the one
 * requested at initialization:
 * - rejected with Z_DATA_ERROR and the "invalid window size" message, before
 *   the oversized window bits can be stored in the state. */
#[test]
fn inflate_window_larger_than_requested() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, 9), Z_OK);
        let mut compressed: [u8; 64] = [0; 64];
        let compressed_len: usize = compress_message(compressed.as_mut_ptr(), size_of_val(&compressed));
        assert!(compressed_len > 0);
        /* Force CINFO to 7, the largest window the header can declare, so the
         * stream always advertises more history than the 9 bits requested above.
         * deflateInit() already emits CINFO 7 when MAX_WBITS is 15, but reduced
         * MAX_WBITS builds start lower, so patch it unconditionally. CM occupies
         * the low nibble of CMF and must be left untouched. */
        compressed[0] = (compressed[0] & 0x0f) | (7 << 4);
        /* Changing CMF invalidates the mod-31 header check, which would make
         * inflate() report "incorrect header check" before it ever looks at the
         * window size. Repair FLG's check bits with the smallest delta in [0, 30]
         * that satisfies the check; subtracting 31 instead of overflowing the byte
         * keeps the check satisfied as well. */
        let header: u32 = ((compressed[0] as u32) << 8) | compressed[1] as u32;
        let mut flg_fix: u32 = (31 - header % 31) % 31;
        if compressed[1] as u32 + flg_fix > 255 {
            flg_fix -= 31;
        }
        compressed[1] = (compressed[1] as u32 + flg_fix) as u8;

        let mut output: [u8; 64] = [0; 64];
        strm.next_in = compressed.as_ptr();
        strm.avail_in = compressed_len as u32;
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_DATA_ERROR);
        assert!(!strstr(if !strm.msg.is_null() { strm.msg } else { c"".as_ptr() }, c"invalid window size".as_ptr()).is_null());
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflate() fed only the first bytes of a valid zlib stream:
 * - with Z_NO_FLUSH the partial input is accepted and Z_OK is returned with
 *   no output yet;
 * - feeding the rest then completes the stream with Z_STREAM_END and the
 *   original message. */
#[test]
fn inflate_truncated_stream_resumes() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);
        let mut compressed: [u8; 64] = [0; 64];
        let compressed_len: usize = compress_message(compressed.as_mut_ptr(), size_of_val(&compressed));
        assert!(compressed_len > 0);

        let mut output: [u8; 64] = [0; 64];
        strm.next_in = compressed.as_ptr();
        strm.avail_in = 3; /* header plus one bit of block data */
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_OK);
        assert_eq!(strm.total_out, 0);

        /* inflate() has already advanced next_in; expose the remaining input. */
        strm.avail_in = (compressed_len - strm.total_in as usize) as u32;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_STREAM_END);
        assert_eq!(strm.total_out as u32, strlen(kMessage.as_ptr()) as u32);
        assert!(&output[..strlen(kMessage.as_ptr())] == from_raw_parts(kMessage.as_ptr() as *const u8, strlen(kMessage.as_ptr())));
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflateEnd() with a NULL stream and on an already ended stream:
 * - the NULL call is rejected with Z_STREAM_ERROR;
 * - the first end of a live stream returns Z_OK;
 * - the second end is rejected with Z_STREAM_ERROR. */
#[test]
fn inflate_end_null_and_double() {
    unsafe {
        assert_eq!(inflateEnd(null_mut()), Z_STREAM_ERROR);

        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
        assert_eq!(inflateEnd(&mut strm), Z_STREAM_ERROR);
    }
}

/* ========================================================================== */
/* zng_inflateSync                                                            */
/* ========================================================================== */

/* Compress kMessage as a raw (unwrapped) deflate stream; returns the number
 * of compressed bytes written, or 0 if compression fails. */
unsafe fn compress_raw(buffer: *mut u8, buffer_size: usize) -> usize {
    let mut strm: z_stream = zeroed_stream();
    if deflateInit2(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, -MAX_WBITS, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY) != Z_OK {
        return 0;
    }
    strm.next_in = kMessage.as_ptr() as *const u8;
    strm.avail_in = strlen(kMessage.as_ptr()) as u32;
    strm.next_out = buffer;
    strm.avail_out = buffer_size as u32;
    let ret: i32 = deflate(&mut strm, Z_FINISH);
    deflateEnd(&mut strm);
    if ret == Z_STREAM_END { strm.total_out as usize } else { 0 }
}

/* inflateSync() with a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn sync_null_stream() {
    unsafe {
        assert_eq!(inflateSync(null_mut()), Z_STREAM_ERROR);
    }
}

/* inflateSync() on a fresh stream with no input and an empty bit buffer:
 * - there is nothing to search, so Z_BUF_ERROR is returned. */
#[test]
fn sync_no_input() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, -MAX_WBITS), Z_OK);

        let mut output: [u8; 16] = [0; 16];
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflateSync(&mut strm), Z_BUF_ERROR);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflateSync() on input that does not contain the 00 00 ff ff marker:
 * - Z_DATA_ERROR is returned and the searched input is consumed. */
#[test]
fn sync_no_marker() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, -MAX_WBITS), Z_OK);

        let junk: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];
        let mut output: [u8; 16] = [0; 16];
        strm.next_in = junk.as_ptr();
        strm.avail_in = size_of_val(&junk) as u32;
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflateSync(&mut strm), Z_DATA_ERROR);
        assert_eq!(strm.total_in as usize, size_of_val(&junk));
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflateSync() on garbage followed by the sync marker and a valid raw
 * deflate stream:
 * - the marker is found and Z_OK is returned;
 * - inflate() then resumes at the block after the marker and decodes the
 *   original message with Z_STREAM_END. */
#[test]
fn sync_resync_after_garbage() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, -MAX_WBITS), Z_OK);

        let mut raw: [u8; 128] = [0; 128];
        let raw_len: usize = compress_raw(raw.as_mut_ptr(), size_of_val(&raw));
        assert!(raw_len > 0);

        let mut feed: [u8; 256] = [0; 256];
        let mut n: usize = 0;
        let garbage: [u8; 3] = [0x5a, 0xa5, 0x13];
        copy_nonoverlapping(garbage.as_ptr(), feed.as_mut_ptr().add(n), size_of_val(&garbage));
        n += size_of_val(&garbage);
        let marker: [u8; 4] = [0x00, 0x00, 0xff, 0xff];
        copy_nonoverlapping(marker.as_ptr(), feed.as_mut_ptr().add(n), size_of_val(&marker));
        n += size_of_val(&marker);
        copy_nonoverlapping(raw.as_ptr(), feed.as_mut_ptr().add(n), raw_len);
        n += raw_len;

        let mut output: [u8; 64] = [0; 64];
        strm.next_in = feed.as_ptr();
        strm.avail_in = n as u32;
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflateSync(&mut strm), Z_OK);

        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_STREAM_END);
        assert_eq!(strm.total_out as u32, strlen(kMessage.as_ptr()) as u32);
        assert!(&output[..strlen(kMessage.as_ptr())] == from_raw_parts(kMessage.as_ptr() as *const u8, strlen(kMessage.as_ptr())));
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_inflateSyncPoint                                                       */
/* ========================================================================== */

/* inflateSyncPoint() with a NULL stream and on a fresh stream:
 * - the NULL call is rejected with Z_STREAM_ERROR;
 * - a fresh stream is not at a stored-block boundary, so 0 is returned. */
#[test]
fn sync_point() {
    unsafe {
        assert_eq!(inflateSyncPoint(null_mut()), Z_STREAM_ERROR);

        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);
        assert_eq!(inflateSyncPoint(&mut strm), 0);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_inflateSetDictionary / zng_inflateGetDictionary                        */
/* ========================================================================== */

/* A preset dictionary for the FDICT stream tests. */
static kDictionary: &CStr = c"hello";

/* Compress kMessage with the preset dictionary; returns the number of
 * compressed bytes written, or 0 on failure, and stores the dictionary
 * identifier (adler32 of the dictionary) in *dict_id. */
unsafe fn compress_with_dictionary(buffer: *mut u8, buffer_size: usize, dict_id: *mut u32) -> usize {
    let mut strm: z_stream = zeroed_stream();
    if deflateInit(&mut strm, Z_DEFAULT_COMPRESSION) != Z_OK {
        return 0;
    }
    if deflateSetDictionary(&mut strm, kDictionary.as_ptr() as *const u8, (strlen(kDictionary.as_ptr()) as c_int) as u32) != Z_OK {
        deflateEnd(&mut strm);
        return 0;
    }
    *dict_id = strm.adler as u32;
    strm.next_in = kMessage.as_ptr() as *const u8;
    strm.avail_in = strlen(kMessage.as_ptr()) as u32;
    strm.next_out = buffer;
    strm.avail_out = buffer_size as u32;
    let ret: i32 = deflate(&mut strm, Z_FINISH);
    deflateEnd(&mut strm);
    if ret == Z_STREAM_END { strm.total_out as usize } else { 0 }
}

/* inflateSetDictionary() on a fresh zlib-wrapped stream that has not reached
 * the dictionary state:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn set_dictionary_wrong_state() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);

        assert_eq!(inflateSetDictionary(&mut strm, kDictionary.as_ptr() as *const u8, strlen(kDictionary.as_ptr()) as u32), Z_STREAM_ERROR);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflateSetDictionary() with a NULL dictionary:
 * - rejected with Z_STREAM_ERROR for any length instead of reading from the
 *   NULL buffer (symmetric with deflateSetDictionary());
 * - the stream remains usable afterwards.
 *
 * The raw window bits are used so the call reaches the dictionary handling
 * instead of being rejected by the state check. */
#[test]
fn set_dictionary_null_buffer() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, -MAX_WBITS), Z_OK);

        assert_eq!(inflateSetDictionary(&mut strm, null(), 5), Z_STREAM_ERROR);
        assert_eq!(inflateSetDictionary(&mut strm, null(), 0), Z_STREAM_ERROR);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflateSetDictionary() with a wrong dictionary in the DICT state:
 * - the adler32 of the supplied dictionary does not match the one stored in
 *   the stream header, so Z_DATA_ERROR is returned;
 * - the correct dictionary is then accepted and the stream decodes to the
 *   original message. */
#[test]
fn set_dictionary_adler_mismatch() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);

        let mut compressed: [u8; 128] = [0; 128];
        let mut dict_id: u32 = 0;
        let compressed_len: usize = compress_with_dictionary(compressed.as_mut_ptr(), size_of_val(&compressed), &mut dict_id);
        assert!(compressed_len > 0);

        let mut output: [u8; 64] = [0; 64];
        strm.next_in = compressed.as_ptr();
        strm.avail_in = compressed_len as u32;
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_NEED_DICT);

        let wrong: [u8; 6] = *b"world\0";
        assert_eq!(inflateSetDictionary(&mut strm, wrong.as_ptr(), size_of_val(&wrong) as u32 - 1), Z_DATA_ERROR);

        assert_eq!(inflateSetDictionary(&mut strm, kDictionary.as_ptr() as *const u8, strlen(kDictionary.as_ptr()) as u32), Z_OK);
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_STREAM_END);
        assert_eq!(strm.total_out as u32, strlen(kMessage.as_ptr()) as u32);
        assert!(&output[..strlen(kMessage.as_ptr())] == from_raw_parts(kMessage.as_ptr() as *const u8, strlen(kMessage.as_ptr())));
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflateSetDictionary() on a raw stream and inflateGetDictionary() reading
 * it back:
 * - the dictionary is accepted in any state when no wrapper is expected;
 * - getDictionary reports its length and returns the bytes as stored. */
#[test]
fn set_get_dictionary_raw_roundtrip() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, -MAX_WBITS), Z_OK);

        assert_eq!(inflateSetDictionary(&mut strm, kDictionary.as_ptr() as *const u8, strlen(kDictionary.as_ptr()) as u32), Z_OK);

        let mut readback: [u8; 16] = [0; 16];
        let mut readback_len: u32 = 0;
        assert_eq!(inflateGetDictionary(&mut strm, readback.as_mut_ptr(), &mut readback_len), Z_OK);
        assert_eq!(readback_len, strlen(kDictionary.as_ptr()) as u32);
        assert!(&readback[..strlen(kDictionary.as_ptr())] == from_raw_parts(kDictionary.as_ptr() as *const u8, strlen(kDictionary.as_ptr())));
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflateGetDictionary() on a fresh stream with no dictionary yet:
 * - Z_OK is returned and the reported length is zero;
 * - a NULL dictionary buffer is accepted when nothing is copied. */
#[test]
fn get_dictionary_fresh() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);

        let mut dict_len: u32 = 0xdeadbeef;
        assert_eq!(inflateGetDictionary(&mut strm, null_mut(), &mut dict_len), Z_OK);
        assert_eq!(dict_len, 0);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_inflateMark                                                            */
/* ========================================================================== */

/* inflateMark() with a NULL stream and on a fresh stream:
 * - the NULL call returns the -65536 sentinel;
 * - a fresh stream has back == -1 (before the start of the window), so the
 *   same sentinel value is returned. */
#[test]
fn mark_null_and_fresh() {
    unsafe {
        assert_eq!(inflateMark(null_mut()), -65536);

        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);
        assert_eq!(inflateMark(&mut strm), -65536);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_inflatePrime                                                           */
/* ========================================================================== */

/* inflatePrime() with a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn prime_null_stream() {
    unsafe {
        assert_eq!(inflatePrime(null_mut(), 8, 0), Z_STREAM_ERROR);
    }
}

/* inflatePrime() bit-count rules on a fresh stream:
 * - zero bits is a no-op returning Z_OK;
 * - more than 16 bits in a single call is rejected with Z_STREAM_ERROR;
 * - filling the 32-bit accumulator (16 + 16) succeeds, and one more bit is
 *   rejected because it would exceed 32 bits. */
#[test]
fn prime_bit_count_rules() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);

        assert_eq!(inflatePrime(&mut strm, 0, 0), Z_OK);
        assert_eq!(inflatePrime(&mut strm, 17, 1), Z_STREAM_ERROR);
        assert_eq!(inflatePrime(&mut strm, 16, 0x1234), Z_OK);
        assert_eq!(inflatePrime(&mut strm, 16, 0xabcd), Z_OK);
        assert_eq!(inflatePrime(&mut strm, 1, 1), Z_STREAM_ERROR);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflatePrime() with a negative bit count:
 * - the bit accumulator is cleared and Z_OK is returned;
 * - subsequent primes are accepted again. */
#[test]
fn prime_negative_clears() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);

        assert_eq!(inflatePrime(&mut strm, 16, 0x1234), Z_OK);
        assert_eq!(inflatePrime(&mut strm, -1, 0), Z_OK);
        assert_eq!(inflatePrime(&mut strm, 16, 0xabcd), Z_OK);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_uncompress / zng_uncompress2                                           */
/* ========================================================================== */

/* uncompress2() with a NULL destLen pointer:
 * - in native mode the call is rejected with Z_STREAM_ERROR;
 * - in compat mode a NULL destLen is treated as a zero-byte buffer, so the
 *   stream is decoded into a one-byte probe buffer and the truncated result
 *   is reported as Z_DATA_ERROR. */
#[test]
fn uncompress2_null_dest_len() {
    unsafe {
        let mut compressed: [u8; 128] = [0; 128];
        let compressed_len: usize = compress_message(compressed.as_mut_ptr(), size_of_val(&compressed));
        assert!(compressed_len > 0);

        let mut source_len: z_uintmax_t = compressed_len as z_uintmax_t;
        #[cfg(feature = "zlib_compat")]
        assert_eq!(uncompress2(null_mut(), null_mut(), compressed.as_ptr(), &mut source_len), Z_DATA_ERROR);
        #[cfg(not(feature = "zlib_compat"))]
        assert_eq!(uncompress2(null_mut(), null_mut(), compressed.as_ptr(), &mut source_len), Z_STREAM_ERROR);
    }
}

/* uncompress2() with a NULL sourceLen pointer:
 * - in native mode the call is rejected with Z_STREAM_ERROR;
 * - in compat mode a NULL sourceLen is treated as an empty input, so the
 *   call fails with Z_DATA_ERROR. */
#[test]
fn uncompress2_null_source_len() {
    unsafe {
        let mut compressed: [u8; 128] = [0; 128];
        let compressed_len: usize = compress_message(compressed.as_mut_ptr(), size_of_val(&compressed));
        assert!(compressed_len > 0);

        let mut output: [u8; 64] = [0; 64];
        #[cfg(feature = "zlib_compat")]
        assert_eq!(uncompress2(output.as_mut_ptr(), null_mut(), compressed.as_ptr(), null_mut()), Z_DATA_ERROR);
        #[cfg(not(feature = "zlib_compat"))]
        assert_eq!(uncompress2(output.as_mut_ptr(), null_mut(), compressed.as_ptr(), null_mut()), Z_STREAM_ERROR);
    }
}

/* uncompress2() with a NULL source and a non-zero source length:
 * - rejected with Z_STREAM_ERROR in both native and compat mode. */
#[test]
fn uncompress_null_source_with_length() {
    unsafe {
        let mut output: [u8; 64] = [0; 64];
        let mut output_len: z_uintmax_t = size_of_val(&output) as z_uintmax_t;
        let mut source_len: z_uintmax_t = 5;

        assert_eq!(uncompress2(output.as_mut_ptr(), &mut output_len, null(), &mut source_len), Z_STREAM_ERROR);
        assert_eq!(output_len as usize, size_of_val(&output));
    }
}

/* uncompress2() with a NULL output buffer and a non-zero destLen:
 * - rejected with Z_STREAM_ERROR in both native and compat mode. */
#[test]
fn uncompress_null_dest_with_length() {
    unsafe {
        let mut output_len: z_uintmax_t = 64;
        let mut source_len: z_uintmax_t = strlen(kMessage.as_ptr()) as z_uintmax_t;

        assert_eq!(uncompress2(null_mut(), &mut output_len, kMessage.as_ptr() as *const u8, &mut source_len), Z_STREAM_ERROR);
        assert_eq!(output_len, 64);
    }
}

/* uncompress2() with an empty source:
 * - there is no stream to decode, so Z_DATA_ERROR is returned in both modes;
 * - the reported output length is zero. */
#[test]
fn uncompress_empty_source() {
    unsafe {
        let mut output: [u8; 64] = [0; 64];
        let mut output_len: z_uintmax_t = size_of_val(&output) as z_uintmax_t;
        let mut source_len: z_uintmax_t = 0;

        assert_eq!(uncompress2(output.as_mut_ptr(), &mut output_len, null(), &mut source_len), Z_DATA_ERROR);
        assert_eq!(output_len, 0);
    }
}

/* uncompress2() with an output buffer smaller than the decompressed data:
 * - Z_BUF_ERROR is returned;
 * - destLen reports how much was written before the buffer filled up. */
#[test]
fn uncompress_undersized_output() {
    unsafe {
        let mut compressed: [u8; 128] = [0; 128];
        let compressed_len: usize = compress_message(compressed.as_mut_ptr(), size_of_val(&compressed));
        assert!(compressed_len > 0);

        let mut output: [u8; 64] = [0; 64];
        let mut output_len: z_uintmax_t = (strlen(kMessage.as_ptr()) - 3) as z_uintmax_t; /* leave room for the last bytes */
        let mut source_len: z_uintmax_t = compressed_len as z_uintmax_t;
        assert_eq!(uncompress2(output.as_mut_ptr(), &mut output_len, compressed.as_ptr(), &mut source_len), Z_BUF_ERROR);
        assert_eq!(output_len, (strlen(kMessage.as_ptr()) - 3) as z_uintmax_t);
    }
}

/* uncompress() with an output buffer whose capacity is exactly the length of
 * the decompressed message (no slack byte):
 * - Z_OK is returned;
 * - destLen reports the full decompressed length and the data matches. */
#[test]
fn uncompress_exact_output() {
    unsafe {
        let mut compressed: [u8; 128] = [0; 128];
        let compressed_len: usize = compress_message(compressed.as_mut_ptr(), size_of_val(&compressed));
        assert!(compressed_len > 0);

        let mut output: [u8; 64] = [0; 64];
        /* Offer exactly strlen(kMessage) bytes: a capacity of sizeof(output) would
         * not exercise the exact-capacity boundary this test is named for. */
        let mut output_len: z_uintmax_t = strlen(kMessage.as_ptr()) as z_uintmax_t;
        assert_eq!(uncompress(output.as_mut_ptr(), &mut output_len, compressed.as_ptr(), (compressed_len as z_uintmax_t) as _), Z_OK);
        assert_eq!(output_len, strlen(kMessage.as_ptr()) as z_uintmax_t);
        assert!(&output[..strlen(kMessage.as_ptr())] == from_raw_parts(kMessage.as_ptr() as *const u8, strlen(kMessage.as_ptr())));
    }
}

/* uncompress2() fed only the first bytes of a valid zlib stream:
 * - the incomplete stream is rejected with Z_DATA_ERROR. */
#[test]
fn uncompress_truncated_source() {
    unsafe {
        let mut compressed: [u8; 128] = [0; 128];
        let compressed_len: usize = compress_message(compressed.as_mut_ptr(), size_of_val(&compressed));
        assert!(compressed_len > 0);

        let mut output: [u8; 64] = [0; 64];
        let mut output_len: z_uintmax_t = size_of_val(&output) as z_uintmax_t;
        let mut source_len: z_uintmax_t = 3;
        assert_eq!(uncompress2(output.as_mut_ptr(), &mut output_len, compressed.as_ptr(), &mut source_len), Z_DATA_ERROR);
    }
}

/* uncompress2() on a stream with a corrupted payload byte:
 * - rejected with Z_DATA_ERROR. */
#[test]
fn uncompress_corrupt_data() {
    unsafe {
        let mut compressed: [u8; 128] = [0; 128];
        let compressed_len: usize = compress_message(compressed.as_mut_ptr(), size_of_val(&compressed));
        assert!(compressed_len > 0);
        compressed[compressed_len / 2] ^= 0xff;

        let mut output: [u8; 64] = [0; 64];
        let mut output_len: z_uintmax_t = size_of_val(&output) as z_uintmax_t;
        let mut source_len: z_uintmax_t = compressed_len as z_uintmax_t;
        assert_eq!(uncompress2(output.as_mut_ptr(), &mut output_len, compressed.as_ptr(), &mut source_len), Z_DATA_ERROR);
    }
}

/* ========================================================================== */
/* zng_inflateBackInit / zng_inflateBack / zng_inflateBackEnd                 */
/* ========================================================================== */

/* Input callback state for inflateBack() tests. */
struct back_input {
    data: *mut u8,
    len: usize,
    pos: usize,
    fail: c_int, /* if set, in() reports no input */
}

/* Output callback state for inflateBack() tests. */
struct back_output {
    data: *mut u8,
    size: usize,
    used: usize,
    fail: c_int, /* if set, out() reports a write failure */
}

/* Provide the remaining input in one piece, or nothing when fail is set.
 * The const-qualified buffer pointer matches both the native (const)
 * and compat (non-const) in_func signatures. */
unsafe extern "C" fn back_in(descriptor: *mut c_void, buffer: *mut *const u8) -> u32 {
    let r#in: *mut back_input = descriptor as *mut back_input;
    if (*r#in).fail != 0 || (*r#in).pos >= (*r#in).len {
        return 0;
    }
    *buffer = (*r#in).data.add((*r#in).pos);
    let available: u32 = ((*r#in).len - (*r#in).pos) as u32;
    (*r#in).pos = (*r#in).len;
    available
}

/* Append the output chunk, failing when told to or when the buffer is full. */
unsafe extern "C" fn back_out(descriptor: *mut c_void, buffer: *mut u8, length: u32) -> i32 {
    let out: *mut back_output = descriptor as *mut back_output;
    if (*out).fail != 0 || (*out).used + length as usize > (*out).size {
        return 1;
    }
    copy_nonoverlapping(buffer, (*out).data.add((*out).used), length as usize);
    (*out).used += length as usize;
    0
}

/* inflateBackInit() with a NULL stream or a NULL window:
 * - both are rejected with Z_STREAM_ERROR. */
#[test]
fn back_init_null_arguments() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut window: [u8; 1 << 9] = [0; 1 << 9];

        assert_eq!(inflateBackInit(null_mut(), 9, window.as_mut_ptr()) as c_int, Z_STREAM_ERROR);
        assert_eq!(inflateBackInit(&mut strm, 9, null_mut()) as c_int, Z_STREAM_ERROR);
    }
}

/* inflateBackInit() with windowBits outside the 8..15 range:
 * - both a too-small and a too-large value are rejected with Z_STREAM_ERROR. */
#[test]
fn back_init_window_bits_out_of_range() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut window: [u8; 1 << 9] = [0; 1 << 9];

        assert_eq!(inflateBackInit(&mut strm, MIN_WBITS - 1, window.as_mut_ptr()) as c_int, Z_STREAM_ERROR);
        assert_eq!(inflateBackInit(&mut strm, MAX_WBITS + 1, window.as_mut_ptr()) as c_int, Z_STREAM_ERROR);
    }
}

/* inflateBackInit() when the first allocation fails:
 * - Z_MEM_ERROR is returned and no state exists. */
#[test]
fn back_init_alloc_failure() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut zone: mem_zone = zeroed();
        zone.fail_after = 0; /* fail the very first allocation */
        install_zone(&mut strm, &mut zone);
        let mut window: [u8; 1 << 9] = [0; 1 << 9];

        assert_eq!(inflateBackInit(&mut strm, 9, window.as_mut_ptr()) as c_int, Z_MEM_ERROR);
        assert_eq!(zone.allocs, 0);
        assert!(strm.state.is_null());
    }
}

/* inflateBack() with a NULL stream:
 * - rejected with Z_STREAM_ERROR. */
#[test]
fn back_null_stream() {
    unsafe {
        let mut r#in: back_input = zeroed();
        let mut out: back_output = zeroed();
        assert_eq!(inflateBack(null_mut(), Some(back_in), &raw mut r#in as *mut c_void, Some(back_out), &raw mut out as *mut c_void), Z_STREAM_ERROR);
    }
}

/* inflateBack() with a NULL input or output callback:
 * - rejected with Z_STREAM_ERROR instead of calling through the NULL
 *   function pointer once input runs out or the window fills;
 * - the stream remains usable afterwards. */
#[test]
fn back_null_callbacks() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut window: [u8; 1 << 9] = [0; 1 << 9];
        assert_eq!(inflateBackInit(&mut strm, 9, window.as_mut_ptr()) as c_int, Z_OK);

        let mut r#in: back_input = zeroed();
        let mut out: back_output = zeroed();
        assert_eq!(inflateBack(&mut strm, None, &raw mut r#in as *mut c_void, Some(back_out), &raw mut out as *mut c_void), Z_STREAM_ERROR);
        assert_eq!(inflateBack(&mut strm, Some(back_in), &raw mut r#in as *mut c_void, None, &raw mut out as *mut c_void), Z_STREAM_ERROR);
        assert_eq!(inflateBackEnd(&mut strm), Z_OK);
    }
}

/* inflateBack() when the input callback reports no data:
 * - Z_BUF_ERROR is returned. */
#[test]
fn back_input_exhausted() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut window: [u8; 1 << 9] = [0; 1 << 9];
        assert_eq!(inflateBackInit(&mut strm, 9, window.as_mut_ptr()) as c_int, Z_OK);

        let mut r#in: back_input = zeroed();
        r#in.fail = 1;
        let mut out: back_output = zeroed();
        assert_eq!(inflateBack(&mut strm, Some(back_in), &raw mut r#in as *mut c_void, Some(back_out), &raw mut out as *mut c_void), Z_BUF_ERROR);
        assert_eq!(inflateBackEnd(&mut strm), Z_OK);
    }
}

/* inflateBack() when the output callback reports a write failure:
 * - Z_BUF_ERROR is returned. */
#[test]
fn back_output_failure() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut window: [u8; 1 << 9] = [0; 1 << 9];
        assert_eq!(inflateBackInit(&mut strm, 9, window.as_mut_ptr()) as c_int, Z_OK);

        let mut raw: [u8; 128] = [0; 128];
        let raw_len: usize = compress_raw(raw.as_mut_ptr(), size_of_val(&raw));
        assert!(raw_len > 0);

        let mut r#in: back_input = zeroed();
        r#in.data = raw.as_mut_ptr();
        r#in.len = raw_len;
        let mut out: back_output = zeroed();
        out.fail = 1;
        assert_eq!(inflateBack(&mut strm, Some(back_in), &raw mut r#in as *mut c_void, Some(back_out), &raw mut out as *mut c_void), Z_BUF_ERROR);
        assert_eq!(inflateBackEnd(&mut strm), Z_OK);
    }
}

/* inflateBack() on a valid raw deflate stream:
 * - Z_STREAM_END is returned;
 * - the decompressed data matches the original message and all input was
 *   consumed. */
#[test]
fn back_valid_raw_stream() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut window: [u8; 1 << 9] = [0; 1 << 9];
        assert_eq!(inflateBackInit(&mut strm, 9, window.as_mut_ptr()) as c_int, Z_OK);

        let mut raw: [u8; 128] = [0; 128];
        let raw_len: usize = compress_raw(raw.as_mut_ptr(), size_of_val(&raw));
        assert!(raw_len > 0);

        let mut r#in: back_input = zeroed();
        r#in.data = raw.as_mut_ptr();
        r#in.len = raw_len;
        let mut output: [u8; 64] = [0; 64];
        let mut out: back_output = zeroed();
        out.data = output.as_mut_ptr();
        out.size = size_of_val(&output);

        assert_eq!(inflateBack(&mut strm, Some(back_in), &raw mut r#in as *mut c_void, Some(back_out), &raw mut out as *mut c_void), Z_STREAM_END);
        assert_eq!(out.used, strlen(kMessage.as_ptr()));
        assert!(&output[..strlen(kMessage.as_ptr())] == from_raw_parts(kMessage.as_ptr() as *const u8, strlen(kMessage.as_ptr())));
        assert_eq!(r#in.pos, raw_len);
        assert_eq!(inflateBackEnd(&mut strm), Z_OK);
    }
}

/* inflateBack() on a stored block whose LEN and NLEN fields disagree:
 * - rejected with Z_DATA_ERROR. The stream is BFINAL=1, BTYPE=00 (stored),
 *   LEN = 5, NLEN = 0. */
#[test]
fn back_corrupt_stored_block() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut window: [u8; 1 << 9] = [0; 1 << 9];
        assert_eq!(inflateBackInit(&mut strm, 9, window.as_mut_ptr()) as c_int, Z_OK);

        let mut bad: [u8; 6] = [0x01, 0x00, 0x05, 0x00, 0x00, 0x00];
        let mut r#in: back_input = zeroed();
        r#in.data = bad.as_mut_ptr();
        r#in.len = size_of_val(&bad);
        let mut output: [u8; 64] = [0; 64];
        let mut out: back_output = zeroed();
        out.data = output.as_mut_ptr();
        out.size = size_of_val(&output);

        assert_eq!(inflateBack(&mut strm, Some(back_in), &raw mut r#in as *mut c_void, Some(back_out), &raw mut out as *mut c_void), Z_DATA_ERROR);
        assert_eq!(inflateBackEnd(&mut strm), Z_OK);
    }
}

/* inflateBackEnd() with a NULL stream and on an already ended stream:
 * - the NULL call is rejected with Z_STREAM_ERROR;
 * - the first end of a live stream returns Z_OK;
 * - the second end is rejected with Z_STREAM_ERROR. */
#[test]
fn back_end_null_and_double() {
    unsafe {
        assert_eq!(inflateBackEnd(null_mut()), Z_STREAM_ERROR);

        let mut strm: z_stream = zeroed_stream();
        let mut window: [u8; 1 << 9] = [0; 1 << 9];
        assert_eq!(inflateBackInit(&mut strm, 9, window.as_mut_ptr()) as c_int, Z_OK);
        assert_eq!(inflateBackEnd(&mut strm), Z_OK);
        assert_eq!(inflateBackEnd(&mut strm), Z_STREAM_ERROR);
    }
}

/* ========================================================================== */
/* zng_inflateReset / zng_inflateReset2                                       */
/* ========================================================================== */

/* inflateReset() and inflateReset2() with a NULL stream:
 * - both are rejected with Z_STREAM_ERROR. */
#[test]
fn reset_null_stream() {
    unsafe {
        assert_eq!(inflateReset(null_mut()), Z_STREAM_ERROR);
        assert_eq!(inflateReset2(null_mut(), MAX_WBITS), Z_STREAM_ERROR);
    }
}

/* inflateReset2() with windowBits outside the documented ranges:
 * - magnitudes 1..MIN_WBITS-1 are rejected with Z_STREAM_ERROR, except where
 *   the `windowBits &= MAX_WBITS` fold changes the value (see comment);
 * - raw windows below MIN_WBITS (windowBits < -MAX_WBITS) are rejected;
 * - values above the gzip range (>= 48) are rejected;
 * - each rejection leaves the stream usable. */
#[test]
fn reset2_window_bits_rejected() {
    unsafe {
        for wb in 1..MIN_WBITS {
            /* Same fold as in init2_window_bits_rejected: skip values that
             * `&= MAX_WBITS` would rewrite instead of range-checking them. */
            if (wb & MAX_WBITS) != wb {
                continue;
            }
            let mut strm: z_stream = zeroed_stream();
            assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);
            assert_eq!(inflateReset2(&mut strm, wb), Z_STREAM_ERROR);
            assert_eq!(inflateEnd(&mut strm), Z_OK);
        }

        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);
        assert_eq!(inflateReset2(&mut strm, -(MAX_WBITS + 1)), Z_STREAM_ERROR);
        for wb in 48..=63 {
            assert_eq!(inflateReset2(&mut strm, wb), Z_STREAM_ERROR);
        }
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_inflateResetKeep / zng_inflateValidate / zng_inflateUndermine          */
/* ========================================================================== */

/* Defined below with the corrupted-data tests; reused here for the gzip case. */

/* inflateResetKeep() parameter and effect checks:
 * - a NULL stream is rejected with Z_STREAM_ERROR;
 * - on a live stream it returns Z_OK and clears msg, data_type and the byte
 *   counters, leaving the stream ready to decode a fresh stream. */
#[test]
fn reset_keep_null_and_basic() {
    unsafe {
        assert_eq!(inflateResetKeep(null_mut()), Z_STREAM_ERROR);

        let mut raw: [u8; 64] = [0; 64];
        let raw_len: usize = compress_raw(raw.as_mut_ptr(), size_of_val(&raw));
        assert!(raw_len > 0);

        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, -MAX_WBITS), Z_OK);

        let mut output: [u8; 64] = [0; 64];
        strm.next_in = raw.as_ptr();
        strm.avail_in = raw_len as u32;
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflate(&mut strm, Z_FINISH), Z_STREAM_END);
        assert!(strm.total_out > 0);

        assert_eq!(inflateResetKeep(&mut strm), Z_OK);
        assert!(strm.msg.is_null());
        assert_eq!(strm.data_type, 0);
        assert_eq!(strm.total_in, 0);
        assert_eq!(strm.total_out, 0);

        /* Reusable for a new stream after the reset. */
        strm.next_in = raw.as_ptr();
        strm.avail_in = raw_len as u32;
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflate(&mut strm, Z_FINISH), Z_STREAM_END);
        assert_eq!(strm.total_out as u32, strlen(kMessage.as_ptr()) as u32);
        assert!(&output[..strlen(kMessage.as_ptr())] == from_raw_parts(kMessage.as_ptr() as *const u8, strlen(kMessage.as_ptr())));
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflateValidate() parameter and effect checks:
 * - a NULL stream is rejected with Z_STREAM_ERROR for either argument;
 * - by default a broken Adler-32 trailer in a zlib stream is rejected with
 *   Z_DATA_ERROR and "incorrect data check";
 * - inflateValidate(strm, 0) clears the validation bit, so the very same bytes
 *   decode to Z_STREAM_END; this covers the zlib (Adler-32) path;
 * - re-enabling with inflateValidate(strm, 1) makes it fail again;
 * - the same holds for the gzip CRC-32 path, which uses a different comparison
 *   in the CHECK state;
 * - on a raw stream there is no checksum to validate, yet both calls are
 *   accepted with Z_OK. */
#[test]
fn validate_null_and_disables_checksum_enforcement() {
    unsafe {
        assert_eq!(inflateValidate(null_mut(), 0), Z_STREAM_ERROR);
        assert_eq!(inflateValidate(null_mut(), 1), Z_STREAM_ERROR);

        let mut compressed: [u8; 64] = [0; 64];
        let compressed_len: usize = compress_message(compressed.as_mut_ptr(), size_of_val(&compressed));
        assert!(compressed_len > 4);
        compressed[compressed_len - 1] ^= 0xff; /* break the Adler-32 trailer */

        /* Default: enforced. */
        {
            let mut strm: z_stream = zeroed_stream();
            assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);
            let mut output: [u8; 64] = [0; 64];
            strm.next_in = compressed.as_ptr();
            strm.avail_in = compressed_len as u32;
            strm.next_out = output.as_mut_ptr();
            strm.avail_out = size_of_val(&output) as u32;
            assert_eq!(inflate(&mut strm, Z_FINISH), Z_DATA_ERROR);
            assert!(!strstr(if !strm.msg.is_null() { strm.msg } else { c"".as_ptr() }, c"incorrect data check".as_ptr()).is_null());
            assert_eq!(inflateEnd(&mut strm), Z_OK);
        }

        /* Validation off: the corrupt trailer is ignored and the payload decodes. */
        {
            let mut strm: z_stream = zeroed_stream();
            assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);
            assert_eq!(inflateValidate(&mut strm, 0), Z_OK);
            let mut output: [u8; 64] = [0; 64];
            strm.next_in = compressed.as_ptr();
            strm.avail_in = compressed_len as u32;
            strm.next_out = output.as_mut_ptr();
            strm.avail_out = size_of_val(&output) as u32;
            assert_eq!(inflate(&mut strm, Z_FINISH), Z_STREAM_END);
            assert_eq!(strm.total_out as u32, strlen(kMessage.as_ptr()) as u32);
            assert!(&output[..strlen(kMessage.as_ptr())] == from_raw_parts(kMessage.as_ptr() as *const u8, strlen(kMessage.as_ptr())));
            assert_eq!(inflateEnd(&mut strm), Z_OK);
        }

        /* Validation turned back on. */
        {
            let mut strm: z_stream = zeroed_stream();
            assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);
            assert_eq!(inflateValidate(&mut strm, 0), Z_OK);
            assert_eq!(inflateValidate(&mut strm, 1), Z_OK);
            let mut output: [u8; 64] = [0; 64];
            strm.next_in = compressed.as_ptr();
            strm.avail_in = compressed_len as u32;
            strm.next_out = output.as_mut_ptr();
            strm.avail_out = size_of_val(&output) as u32;
            assert_eq!(inflate(&mut strm, Z_FINISH), Z_DATA_ERROR);
            assert!(!strstr(if !strm.msg.is_null() { strm.msg } else { c"".as_ptr() }, c"incorrect data check".as_ptr()).is_null());
            assert_eq!(inflateEnd(&mut strm), Z_OK);
        }

        /* Gzip CRC-32 path, validation off. */
        {
            let mut gzip_data: [u8; 128] = [0; 128];
            let gzip_len: usize = compress_gzip(gzip_data.as_mut_ptr(), size_of_val(&gzip_data));
            assert!(gzip_len > 8);
            gzip_data[gzip_len - 8] ^= 0xff; /* break the CRC-32 trailer */

            let mut strm: z_stream = zeroed_stream();
            assert_eq!(inflateInit2(&mut strm, MAX_WBITS + 16), Z_OK);
            assert_eq!(inflateValidate(&mut strm, 0), Z_OK);
            let mut output: [u8; 64] = [0; 64];
            strm.next_in = gzip_data.as_ptr();
            strm.avail_in = gzip_len as u32;
            strm.next_out = output.as_mut_ptr();
            strm.avail_out = size_of_val(&output) as u32;
            assert_eq!(inflate(&mut strm, Z_FINISH), Z_STREAM_END);
            assert_eq!(strm.total_out as u32, strlen(kMessage.as_ptr()) as u32);
            assert!(&output[..strlen(kMessage.as_ptr())] == from_raw_parts(kMessage.as_ptr() as *const u8, strlen(kMessage.as_ptr())));
            assert_eq!(inflateEnd(&mut strm), Z_OK);
        }

        /* Raw streams have no checksum; the calls are still accepted. */
        {
            let mut strm: z_stream = zeroed_stream();
            assert_eq!(inflateInit2(&mut strm, -MAX_WBITS), Z_OK);
            assert_eq!(inflateValidate(&mut strm, 1), Z_OK);
            assert_eq!(inflateValidate(&mut strm, 0), Z_OK);
            assert_eq!(inflateEnd(&mut strm), Z_OK);
        }
    }
}

/* inflateUndermine() returns an error unless the build allows invalid distances:
 * - with INFLATE_ALLOW_INVALID_DISTANCE_TOOFAR_ARRR defined it accepts a live
 *   stream with Z_OK for both directions of the flag, and rejects a NULL stream
 *   with Z_STREAM_ERROR;
 * - without that macro the function is a stub that ignores both arguments, so
 *   it reports Z_DATA_ERROR even for a NULL stream; asserting Z_STREAM_ERROR
 *   there would be wrong. */
#[test]
fn undermine_returns_error_when_disabled() {
    unsafe {
        #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
        let mut strm: z_stream = zeroed_stream();
        #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
        assert_eq!(inflateInit2(&mut strm, -MAX_WBITS), Z_OK);
        #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
        assert_eq!(inflateUndermine(null_mut(), 1), Z_STREAM_ERROR);
        #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
        assert_eq!(inflateUndermine(&mut strm, 1), Z_OK);
        #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
        assert_eq!(inflateUndermine(&mut strm, 0), Z_OK);
        #[cfg(feature = "inflate_allow_invalid_distance_toofar_arrr")]
        assert_eq!(inflateEnd(&mut strm), Z_OK);
        #[cfg(not(feature = "inflate_allow_invalid_distance_toofar_arrr"))]
        assert_eq!(inflateUndermine(null_mut(), 1), Z_DATA_ERROR);

        #[cfg(not(feature = "inflate_allow_invalid_distance_toofar_arrr"))]
        let mut strm: z_stream = zeroed_stream();
        #[cfg(not(feature = "inflate_allow_invalid_distance_toofar_arrr"))]
        assert_eq!(inflateInit2(&mut strm, -MAX_WBITS), Z_OK);
        #[cfg(not(feature = "inflate_allow_invalid_distance_toofar_arrr"))]
        assert_eq!(inflateUndermine(&mut strm, 1), Z_DATA_ERROR);
        #[cfg(not(feature = "inflate_allow_invalid_distance_toofar_arrr"))]
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* zng_inflateCopy                                                            */
/* ========================================================================== */

/* inflateCopy() with NULL arguments:
 * - a NULL destination, a NULL source, and both are all rejected with
 *   Z_STREAM_ERROR. */
#[test]
fn copy_null_arguments() {
    unsafe {
        let mut dest: z_stream = zeroed_stream();
        assert_eq!(inflateCopy(null_mut(), &mut dest), Z_STREAM_ERROR);
        assert_eq!(inflateCopy(&mut dest, null_mut()), Z_STREAM_ERROR);
        assert_eq!(inflateCopy(null_mut(), null_mut()), Z_STREAM_ERROR);
    }
}

/* inflateCopy() when the copy's allocation fails:
 * - Z_MEM_ERROR is returned with no allocation performed;
 * - the source stream remains fully usable afterwards.
 *
 * Note that inflateCopy() memcpys the whole source stream (allocators
 * included) before allocating, so the failing zone must be installed on the
 * source to take effect for the copy. */
#[test]
fn copy_alloc_failure() {
    unsafe {
        let mut source: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut source, MAX_WBITS), Z_OK);

        /* install a zone that fails every allocation on the source stream */
        let mut zone: mem_zone = zeroed();
        zone.fail_after = 0; /* fail the very first allocation */
        install_zone(&mut source, &mut zone);

        let mut dest: z_stream = zeroed_stream();
        assert_eq!(inflateCopy(&mut dest, &mut source), Z_MEM_ERROR);
        assert_eq!(zone.allocs, 0);
        assert_eq!(inflateEnd(&mut source), Z_OK);
    }
}

/* ========================================================================== */
/* zng_inflateGetHeader                                                       */
/* ========================================================================== */

/* inflateGetHeader() with a NULL stream and on non-gzip streams:
 * - the NULL call is rejected with Z_STREAM_ERROR;
 * - header collection is only supported for gzip-wrapped streams, so zlib-
 *   and raw-wrapped streams are rejected with Z_STREAM_ERROR. */
#[test]
fn get_header_wrong_stream() {
    unsafe {
        let mut head: gz_header = zeroed();
        assert_eq!(inflateGetHeader(null_mut(), &mut head), Z_STREAM_ERROR);

        let non_gzip: [i32; 2] = [MAX_WBITS, -MAX_WBITS];
        for i in 0..non_gzip.len() {
            let mut strm: z_stream = zeroed_stream();
            assert_eq!(inflateInit2(&mut strm, non_gzip[i]), Z_OK);
            assert_eq!(inflateGetHeader(&mut strm, &mut head), Z_STREAM_ERROR);
            assert_eq!(inflateEnd(&mut strm), Z_OK);
        }
    }
}

/* inflateGetHeader() with a NULL gz_header on a gzip-wrapped stream:
 * - rejected with Z_STREAM_ERROR instead of dereferencing the NULL head;
 * - the stream remains usable afterwards. */
#[test]
fn get_header_null_head() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS + 16), Z_OK);

        assert_eq!(inflateGetHeader(&mut strm, null_mut()), Z_STREAM_ERROR);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* Corrupted stream data: checksums and unwrapped streams                     */
/* ========================================================================== */

/* Compress kMessage as a gzip-wrapped stream; returns the number of compressed
 * bytes written, or 0 if compression fails. */
unsafe fn compress_gzip(buffer: *mut u8, buffer_size: usize) -> usize {
    let mut strm: z_stream = zeroed_stream();
    if deflateInit2(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, MAX_WBITS + 16, MAX_MEM_LEVEL, Z_DEFAULT_STRATEGY) != Z_OK {
        return 0;
    }
    strm.next_in = kMessage.as_ptr() as *const u8;
    strm.avail_in = strlen(kMessage.as_ptr()) as u32;
    strm.next_out = buffer;
    strm.avail_out = buffer_size as u32;
    let ret: i32 = deflate(&mut strm, Z_FINISH);
    deflateEnd(&mut strm);
    if ret == Z_STREAM_END { strm.total_out as usize } else { 0 }
}

/* inflate() on a zlib stream whose Adler-32 trailer does not match the data:
 * - rejected with Z_DATA_ERROR and the "incorrect data check" message;
 * - the whole message was still decoded before the trailer was examined, so
 *   total_out reports the full length (a checksum failure is not a decode
 *   failure);
 * - only the Adler-32 value is wrong, so the compressed payload itself stays
 *   valid and the stream reaches CHECK before failing. */
#[test]
fn inflate_adler32_mismatch() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS), Z_OK);

        let mut compressed: [u8; 64] = [0; 64];
        let compressed_len: usize = compress_message(compressed.as_mut_ptr(), size_of_val(&compressed));
        assert!(compressed_len > 4);
        /* Corrupt one byte of the big-endian Adler-32 trailer. */
        compressed[compressed_len - 1] ^= 0xff;

        let mut output: [u8; 64] = [0; 64];
        strm.next_in = compressed.as_ptr();
        strm.avail_in = compressed_len as u32;
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_DATA_ERROR);
        assert!(!strstr(if !strm.msg.is_null() { strm.msg } else { c"".as_ptr() }, c"incorrect data check".as_ptr()).is_null());
        assert_eq!(strm.total_out as u32, strlen(kMessage.as_ptr()) as u32);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflate() on a gzip stream whose CRC-32 trailer does not match the data:
 * - rejected with Z_DATA_ERROR and the same "incorrect data check" message
 *   used for Adler-32, since only the accumulator differs;
 * - the full message is decoded before the trailer check fails. */
#[test]
fn inflate_crc32_mismatch() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS + 16), Z_OK);

        let mut compressed: [u8; 128] = [0; 128];
        let compressed_len: usize = compress_gzip(compressed.as_mut_ptr(), size_of_val(&compressed));
        assert!(compressed_len > 8);
        /* The gzip trailer is CRC-32 (little-endian) followed by ISIZE; corrupt
         * the low byte of the CRC while leaving ISIZE intact. */
        compressed[compressed_len - 8] ^= 0xff;

        let mut output: [u8; 64] = [0; 64];
        strm.next_in = compressed.as_ptr();
        strm.avail_in = compressed_len as u32;
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_DATA_ERROR);
        assert!(!strstr(if !strm.msg.is_null() { strm.msg } else { c"".as_ptr() }, c"incorrect data check".as_ptr()).is_null());
        assert_eq!(strm.total_out as u32, strlen(kMessage.as_ptr()) as u32);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflate() on a gzip stream whose ISIZE trailer does not match the amount of
 * data produced:
 * - the CRC-32 check passes, so the failure is reported by the length check
 *   with "incorrect length check"; this is a distinct error from the checksum
 *   failure above. */
#[test]
fn inflate_gzip_isize_mismatch() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS + 16), Z_OK);

        let mut compressed: [u8; 128] = [0; 128];
        let compressed_len: usize = compress_gzip(compressed.as_mut_ptr(), size_of_val(&compressed));
        assert!(compressed_len > 8);
        /* Corrupt the low byte of the little-endian ISIZE field (last four bytes). */
        compressed[compressed_len - 4] ^= 0xff;

        let mut output: [u8; 64] = [0; 64];
        strm.next_in = compressed.as_ptr();
        strm.avail_in = compressed_len as u32;
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_DATA_ERROR);
        assert!(!strstr(if !strm.msg.is_null() { strm.msg } else { c"".as_ptr() }, c"incorrect length check".as_ptr()).is_null());
        assert_eq!(strm.total_out as u32, strlen(kMessage.as_ptr()) as u32);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflate() on a raw (unwrapped) stream with trailing bytes appended:
 * - a valid raw stream ends with Z_STREAM_END; there is no wrapper, so no
 *   Adler-32 or CRC-32 trailer exists and none is demanded;
 * - the appended bytes are never examined: inflate() stops at the end-of-block
 *   code and reports them as still-available input rather than as corrupt
 *   data. This is what distinguishes raw mode from the wrapped cases above,
 *   where the same trailing garbage produced "incorrect data check". */
#[test]
fn inflate_raw_has_no_checksum_trailer() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, -MAX_WBITS), Z_OK);

        let mut raw: [u8; 128] = [0; 128];
        let raw_len: usize = compress_raw(raw.as_mut_ptr(), size_of_val(&raw));
        assert!(raw_len > 0);

        let mut feed: [u8; 160] = [0; 160];
        copy_nonoverlapping(raw.as_ptr(), feed.as_mut_ptr(), raw_len);
        /* Four bytes that would have corrupted an Adler-32 trailer. */
        feed[raw_len] = 0xff;
        feed[raw_len + 1] = 0xff;
        feed[raw_len + 2] = 0xff;
        feed[raw_len + 3] = 0xff;

        let mut output: [u8; 64] = [0; 64];
        strm.next_in = feed.as_ptr();
        strm.avail_in = (raw_len + 4) as u32;
        strm.next_out = output.as_mut_ptr();
        strm.avail_out = size_of_val(&output) as u32;
        assert_eq!(inflate(&mut strm, Z_FINISH), Z_STREAM_END);
        assert_eq!(strm.total_out as u32, strlen(kMessage.as_ptr()) as u32);
        assert!(&output[..strlen(kMessage.as_ptr())] == from_raw_parts(kMessage.as_ptr() as *const u8, strlen(kMessage.as_ptr())));
        /* The garbage was left unconsumed. */
        assert_eq!(strm.avail_in, 4);
        assert_eq!(strm.total_in as u64, raw_len as u64);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* Gzip wrapper header errors                                                 */
/* ========================================================================== */

/* inflate() on a gzip stream whose compression method byte is not deflate:
 * - Z_DATA_ERROR is returned with the "unknown compression method" message. */
#[test]
fn gzip_unknown_method() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS + 16), Z_OK);

        let r#in: [u8; 4] = [0x1f, 0x8b, 0x00, 0x00];
        let mut out: [u8; 16] = [0; 16];
        strm.next_in = r#in.as_ptr();
        strm.avail_in = size_of_val(&r#in) as u32;
        strm.next_out = out.as_mut_ptr();
        strm.avail_out = size_of_val(&out) as u32;

        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_DATA_ERROR);
        assert_eq!(CStr::from_ptr(strm.msg), c"unknown compression method");
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflate() on a gzip stream with reserved header flag bits set:
 * - Z_DATA_ERROR is returned with the "unknown header flags set" message. */
#[test]
fn gzip_reserved_flags() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS + 16), Z_OK);

        let r#in: [u8; 4] = [0x1f, 0x8b, 0x08, 0x80];
        let mut out: [u8; 16] = [0; 16];
        strm.next_in = r#in.as_ptr();
        strm.avail_in = size_of_val(&r#in) as u32;
        strm.next_out = out.as_mut_ptr();
        strm.avail_out = size_of_val(&out) as u32;

        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_DATA_ERROR);
        assert_eq!(CStr::from_ptr(strm.msg), c"unknown header flags set");
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflate() on a gzip stream with FHCRC set and a wrong header CRC:
 * - Z_DATA_ERROR is returned with the "header crc mismatch" message. */
#[test]
fn gzip_header_crc_mismatch() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit2(&mut strm, MAX_WBITS + 16), Z_OK);

        /* magic, CM=8, FLG=FHCRC, mtime=0, XFL=0, OS=255, bogus header CRC */
        let r#in: [u8; 12] = [0x1f, 0x8b, 0x08, 0x02, 0, 0, 0, 0, 0, 0xff, 0x34, 0x12];
        let mut out: [u8; 16] = [0; 16];
        strm.next_in = r#in.as_ptr();
        strm.avail_in = size_of_val(&r#in) as u32;
        strm.next_out = out.as_mut_ptr();
        strm.avail_out = size_of_val(&out) as u32;

        assert_eq!(inflate(&mut strm, Z_NO_FLUSH), Z_DATA_ERROR);
        assert_eq!(CStr::from_ptr(strm.msg), c"header crc mismatch");
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* ========================================================================== */
/* Version validation (compat mode only: the underscore init variants are     */
/* only declared by the compat header)                                        */
/* ========================================================================== */

/* inflateInit_() with a wrong version string, a NULL version, or a wrong
 * stream size:
 * - all three mismatches are rejected with Z_VERSION_ERROR;
 * - the correct pair initializes successfully. */
#[cfg(feature = "zlib_compat")]
#[test]
fn init_version_validation() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        assert_eq!(inflateInit_(&mut strm, c"0".as_ptr(), size_of_val(&strm) as c_int), Z_VERSION_ERROR);
        assert_eq!(inflateInit_(&mut strm, null(), size_of_val(&strm) as c_int), Z_VERSION_ERROR);
        assert_eq!(inflateInit_(&mut strm, z::PREFIX2!(VERSION).as_ptr(), size_of_val(&strm) as c_int - 1), Z_VERSION_ERROR);
        assert_eq!(inflateInit_(&mut strm, z::PREFIX2!(VERSION).as_ptr(), size_of_val(&strm) as c_int), Z_OK);
        assert_eq!(inflateEnd(&mut strm), Z_OK);
    }
}

/* inflateBackInit_() with a wrong version string:
 * - rejected with Z_VERSION_ERROR before any allocation;
 * - the correct pair initializes successfully. */
#[cfg(feature = "zlib_compat")]
#[test]
fn back_init_version_validation() {
    unsafe {
        let mut strm: z_stream = zeroed_stream();
        let mut window: [u8; 1 << MAX_WBITS] = [0; 1 << MAX_WBITS];
        assert_eq!(inflateBackInit_(&mut strm, MAX_WBITS, window.as_mut_ptr(), c"0".as_ptr(), 0), Z_VERSION_ERROR);
        assert_eq!(inflateBackInit_(&mut strm, MAX_WBITS, window.as_mut_ptr(), z::PREFIX2!(VERSION).as_ptr(), size_of_val(&strm) as c_int), Z_OK);
        assert_eq!(inflateBackEnd(&mut strm), Z_OK);
    }
}
