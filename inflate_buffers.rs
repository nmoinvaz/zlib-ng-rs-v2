/* inflate_buffers.rs -- checked access to the input, the output and the window of inflate
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#![deny(unsafe_op_in_unsafe_fn)]

/* The code that decodes a stream holds no pointers to the memory of the application. It works through the
   types in this file, which check each position before they use it. A mistake in the decoder then stops the
   program instead of reading or writing other memory. */

use crate::functable::*;
use crate::inflate_p::{bits_t, chunkcopy_safe};
use crate::zlib::{gz_header, gz_headerp};
use crate::zmemory::zng_memread_8;
use core::ffi::c_ulong;
use core::marker::PhantomData;
use core::mem::replace;
use core::ptr::{copy_nonoverlapping, null_mut};
use core::slice::from_raw_parts;

/* Return the bytes, also for a NULL pointer without any.
   IN assertion: the bytes can be read, and nothing writes to them for as long as the slice lives. */
unsafe fn bytes<'a>(data: *const u8, len: u32) -> &'a [u8] {
    if len == 0 { &[] } else { unsafe { from_raw_parts(data, len as usize) } }
}

/* The input that the application provides */
#[derive(Clone, Copy)]
pub struct inflate_input<'a> {
    next: *const u8,
    have: u32,  /* bytes that can be read from next on */
    total: u32, /* the same plus those that were read, which are right before next */
    memory: PhantomData<&'a [u8]>,
}

impl<'a> inflate_input<'a> {
    /* IN assertion: have bytes can be read from next for as long as the input lives. next may be NULL if have is 0. */
    pub unsafe fn new(next: *const u8, have: u32) -> Self {
        inflate_input { next, have, total: have, memory: PhantomData }
    }

    #[inline(always)]
    pub fn next(&self) -> *const u8 {
        self.next
    }

    #[inline(always)]
    pub fn have(&self) -> u32 {
        self.have
    }

    #[inline(always)]
    pub fn used(&self) -> u32 {
        self.total - self.have
    }

    /* Move on by len bytes, of which there are at least that many. */
    #[inline(always)]
    fn skip(&mut self, len: u32) {
        self.next = self.next.wrapping_add(len as usize);
        self.have -= len;
    }

    /* Read a byte, if there is one. */
    #[inline(always)]
    pub fn byte(&mut self) -> Option<u8> {
        if self.have == 0 {
            return None;
        }
        let byte: u8 = unsafe { *self.next };
        self.skip(1);
        Some(byte)
    }

    /* Return all bytes that are left, without reading them. */
    pub fn rest(&self) -> &'a [u8] {
        unsafe { bytes(self.next, self.have) }
    }

    /* Read len bytes. */
    pub fn take(&mut self, len: u32) -> &'a [u8] {
        let taken: &[u8] = &self.rest()[..len as usize];
        self.skip(len);
        taken
    }

    /* Fill hold up to at least 56 bits, and return it. Bits that do not count yet may be set above those. */
    #[inline(always)]
    pub fn refill(&mut self, hold: u64, bits: bits_t) -> u64 {
        assert!(self.have >= 8);
        let chunk: u64 = unsafe { zng_memread_8(self.next) };
        self.skip((63 ^ bits as u32) >> 3 & 7);
        hold | Z_U64_FROM_LE!(chunk) << bits
    }

    /* Put back the last len bytes. */
    pub fn unread(&mut self, len: u32) {
        assert!(len <= self.used());
        self.next = self.next.wrapping_sub(len as usize);
        self.have += len;
    }
}

/* The space for output that the application provides. Matches may be copied from what was written so far. */
pub struct inflate_output<'a> {
    next: *mut u8,
    left: u32,  /* bytes that can be written from next on */
    total: u32, /* the same plus those that were written, which are right before next */
    memory: PhantomData<&'a mut [u8]>,
}

impl inflate_output<'_> {
    /* IN assertion: left bytes can be written from next on for as long as the output lives, and nothing else uses
       them, except for a window that is the same memory. */
    pub unsafe fn new(next: *mut u8, left: u32) -> Self {
        inflate_output { next, left, total: left, memory: PhantomData }
    }

    /* Move the output out, and leave one without space. */
    #[inline(always)]
    pub fn take(&mut self) -> Self {
        replace(self, inflate_output { next: null_mut(), left: 0, total: 0, memory: PhantomData })
    }

    #[inline(always)]
    pub fn next(&self) -> *mut u8 {
        self.next
    }

    #[inline(always)]
    pub fn left(&self) -> u32 {
        self.left
    }

    #[inline(always)]
    pub fn written(&self) -> u32 {
        self.total - self.left
    }

    /* Return the end of the space. */
    #[inline(always)]
    pub fn end(&self) -> *mut u8 {
        self.next.wrapping_add(self.left as usize)
    }

    /* Count bytes that were written through next().
       IN assertion: these are the next len bytes, and there was space for them. */
    #[inline(always)]
    pub unsafe fn wrote(&mut self, len: u32) {
        self.next = self.next.wrapping_add(len as usize);
        self.left -= len;
    }

    /* Return the last len bytes that were written. */
    pub fn last(&self, len: u32) -> &[u8] {
        assert!(len <= self.written());
        unsafe { bytes(self.next.wrapping_sub(len as usize), len) }
    }

    /* Return where to write len bytes, which must not be 0. There is also space for at least min bytes. */
    #[inline(always)]
    pub fn room(&self, len: u32, min: u32) -> *mut u8 {
        assert!(len.wrapping_sub(1) < self.left && min <= self.left);
        self.next
    }

    /* Return where to copy a match to, with room as above, and where from. */
    #[inline(always)]
    pub fn match_room(&self, dist: u32, len: u32, min: u32) -> (*mut u8, *mut u8) {
        assert!(dist.wrapping_sub(1) < self.written());
        (self.room(len, min), self.next.wrapping_sub(dist as usize))
    }

    /* Write a byte. */
    #[inline(always)]
    pub fn put(&mut self, byte: u8) {
        assert!(self.left != 0);
        unsafe {
            *self.next = byte;
            self.wrote(1);
        }
    }

    /* Write some bytes. */
    pub fn write(&mut self, bytes: &[u8]) {
        assert!(bytes.len() <= self.left as usize);
        unsafe {
            copy_nonoverlapping(bytes.as_ptr(), self.next, bytes.len());
            self.wrote(bytes.len() as u32);
        }
    }

    /* Write len zeros. */
    pub fn zeros(&mut self, len: u32) {
        assert!(len <= self.left);
        unsafe {
            self.next.write_bytes(0, len as usize);
            self.wrote(len);
        }
    }

    /* Copy a match from the output. It may be longer than its distance, which repeats the bytes. This may also
       write to the space after the match. */
    pub fn copy_match(&mut self, dist: u32, len: u32) {
        let (to, from): (*mut u8, *mut u8) = self.match_room(dist, len, 0);
        unsafe {
            FUNCTABLE_CALL!(chunkmemset_safe)(to, from, len as usize, self.left as usize);
            self.wrote(len);
        }
    }

    /* Do the same without writing to any space after the match. */
    #[inline(always)]
    pub fn copy_exact_match(&mut self, dist: u32, len: u32) {
        let (to, from): (*mut u8, *mut u8) = self.match_room(dist, len, 0);
        unsafe {
            chunkcopy_safe(to, from, len as usize, self.end());
            self.wrote(len);
        }
    }

    /* Copy len bytes from a position in the window. */
    #[inline(always)]
    pub fn copy_window(&mut self, window: &inflate_window, at: u32, len: u32) {
        let (to, from): (*mut u8, *mut u8) = (self.room(len, 0), window.at(at, len));
        unsafe {
            chunkcopy_safe(to, from, len as usize, self.end());
            self.wrote(len);
        }
    }

    /* Go back to the start once all space was used. */
    pub fn rewind(&mut self) {
        assert!(self.left == 0);
        self.next = self.next.wrapping_sub(self.total as usize);
        self.left = self.total;
    }
}

/* The sliding window. inflate() allocates it, while the one of inflateBack() is also its output. */
#[repr(C)]
pub struct inflate_window {
    data: *mut u8,
    size: u32,  /* real size of the buffer, including padding */
    valid: u32, /* bytes from the start on that were ever written, never more than size */
}

impl inflate_window {
    /* IN assertion: data has size bytes that nothing else uses for as long as the window lives, except for an output
       that is the same memory. */
    pub unsafe fn new(data: *mut u8, size: u32) -> Self {
        inflate_window { data, size, valid: 0 }
    }

    /* Copy the first len bytes to another buffer of the same size.
       IN assertion: as for new(). */
    pub unsafe fn copy_to(&self, data: *mut u8, len: u32) -> Self {
        assert!(len <= self.size);
        unsafe { copy_nonoverlapping(self.data, data, len as usize) };
        inflate_window { data, size: self.size, valid: self.valid.min(len) }
    }

    pub fn data(&self) -> *mut u8 {
        self.data
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    /* Note that the first len bytes were written through data().
       IN assertion: they were. */
    pub unsafe fn wrote(&mut self, len: u32) {
        assert!(len <= self.size);
        self.valid = self.valid.max(len);
    }

    /* Return where to read len bytes. */
    #[inline(always)]
    pub fn at(&self, at: u32, len: u32) -> *mut u8 {
        assert!(at <= self.valid && len <= self.valid - at);
        self.data.wrapping_add(at as usize)
    }

    /* Do the same for code that may read up to extra bytes more. */
    #[inline(always)]
    pub fn at_padded(&self, at: u32, len: u32, extra: u32) -> *mut u8 {
        assert!(self.size - self.valid >= extra);
        self.at(at, len)
    }

    /* Return part of the window. */
    pub fn part(&self, at: u32, len: u32) -> &[u8] {
        unsafe { bytes(self.at(at, len), len) }
    }

    /* Return where to write len bytes, which may not leave a gap, and count them as written. */
    fn room(&mut self, at: u32, len: usize) -> *mut u8 {
        assert!(at <= self.valid && len <= (self.size - at) as usize);
        self.valid = self.valid.max(at + len as u32);
        self.data.wrapping_add(at as usize)
    }

    pub fn write(&mut self, at: u32, bytes: &[u8]) {
        unsafe { copy_nonoverlapping(bytes.as_ptr(), self.room(at, bytes.len()), bytes.len()) };
    }

    /* Write bytes, and return the check value with them added. */
    pub fn write_checked(&mut self, at: u32, bytes: &[u8], check: c_ulong, gzip: bool) -> c_ulong {
        let (room, from, len): (*mut u8, *const u8, usize) = (self.room(at, bytes.len()), bytes.as_ptr(), bytes.len());
        unsafe {
            if gzip {
                FUNCTABLE_CALL!(crc32_copy)(check as u32, room, from, len) as c_ulong
            } else {
                FUNCTABLE_CALL!(adler32_copy)(check as u32, room, from, len) as c_ulong
            }
        }
    }
}

/* Where to save the header of a gzip stream, if the application wants that */
#[repr(transparent)]
pub struct inflate_header(gz_headerp);

impl inflate_header {
    pub const NONE: Self = inflate_header(null_mut());

    /* IN assertion: head is valid until the stream is reset or ended, its buffers have the space that it says, and
       nothing else uses them during a call of inflate(). */
    pub unsafe fn new(head: gz_headerp) -> Self {
        inflate_header(head)
    }

    pub fn get(&mut self) -> Option<&mut gz_header> {
        unsafe { self.0.as_mut() }
    }

    /* Save what fits of the extra field. left is how much of the field was missing before these bytes. */
    pub fn put_extra(&mut self, left: u32, bytes: &[u8]) {
        if let Some(head) = self.get() {
            let at: u32 = head.extra_len.wrapping_sub(left);
            if !head.extra.is_null() && at < head.extra_max {
                let len: usize = bytes.len().min((head.extra_max - at) as usize);
                unsafe { copy_nonoverlapping(bytes.as_ptr(), head.extra.add(at as usize), len) };
            }
        }
    }

    /* Save a byte of the name, and return whether it fit. */
    pub fn put_name(&mut self, at: u32, byte: u8) -> bool {
        self.get().is_some_and(|head| unsafe { put_byte(head.name, head.name_max, at, byte) })
    }

    /* Save a byte of the comment, and return whether it fit. */
    pub fn put_comment(&mut self, at: u32, byte: u8) -> bool {
        self.get().is_some_and(|head| unsafe { put_byte(head.comment, head.comm_max, at, byte) })
    }
}

/* IN assertion: field is NULL or has max bytes. */
unsafe fn put_byte(field: *mut u8, max: u32, at: u32, byte: u8) -> bool {
    let fits: bool = !field.is_null() && at < max;
    if fits {
        unsafe { *field.add(at as usize) = byte };
    }
    fits
}
