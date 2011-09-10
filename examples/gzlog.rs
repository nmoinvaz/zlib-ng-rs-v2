/*
 * gzlog.rs
 * Copyright (C) 2004 Mark Adler
 * For conditions of distribution and use, see copyright notice in gzlog.rs
 * version 1.0, 26 Nov 2004
 *
 */

/* gzlog.rs
  Copyright (C) 2004 Mark Adler, all rights reserved
  version 1.0, 26 Nov 2004

  This software is provided 'as-is', without any express or implied
  warranty.  In no event will the author be held liable for any damages
  arising from the use of this software.

  Permission is granted to anyone to use this software for any purpose,
  including commercial applications, and to alter it and redistribute it
  freely, subject to the following restrictions:

  1. The origin of this software must not be misrepresented; you must not
     claim that you wrote the original software. If you use this software
     in a product, an acknowledgment in the product documentation would be
     appreciated but is not required.
  2. Altered source versions must be plainly marked as such, and must not be
     misrepresented as being the original software.
  3. This notice may not be removed or altered from any source distribution.

  Mark Adler    madler@alumni.caltech.edu
 */

/*
   The gzlog object allows writing short messages to a gzipped log file,
   opening the log file locked for small bursts, and then closing it.  The log
   object works by appending stored data to the gzip file until 1 MB has been
   accumulated.  At that time, the stored data is compressed, and replaces the
   uncompressed data in the file.  The log file is truncated to its new size at
   that time.  After closing, the log file is always valid gzip file that can
   decompressed to recover what was written.

   A gzip header "extra" field contains two file offsets for appending.  The
   first points to just after the last compressed data.  The second points to
   the last stored block in the deflate stream, which is empty.  All of the
   data between those pointers is uncompressed.
 */

use std::ffi::{CStr, OsStr, c_char, c_int, c_uint, c_ulong, c_void};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::{ffi::OsStrExt, fs::OpenOptionsExt};
use std::ptr::null_mut;
use z::zlib::*;

/* log object structure */
struct gz_log {
    id: c_int,       /* object identifier */
    fd: File,        /* log file descriptor */
    extra: i64,      /* offset of extra "ap" subfield */
    mark_off: i64,   /* offset of marked data */
    last_off: i64,   /* offset of last block */
    crc: c_ulong,    /* uncompressed crc */
    len: c_ulong,    /* uncompressed length (modulo 2^32) */
    stored: c_uint,  /* length of current stored block */
}

const GZLOGID: c_int = 19334; /* gz_log object identifier */

const LOCK_RETRY: c_int = 1;       /* retry lock once a second */
const LOCK_PATIENCE: c_int = 1200; /* try about twenty minutes before forcing */

fn lseek(fd: &mut File, to: SeekFrom) -> i64 {
    fd.seek(to).map_or(-1, |at| at as i64)
}

fn write(fd: &mut File, buf: &[u8]) -> bool {
    matches!(fd.write(buf), Ok(n) if n == buf.len())
}

fn read(fd: &mut File, buf: &mut [u8]) -> bool {
    matches!(fd.read(buf), Ok(n) if n == buf.len())
}

/* acquire a lock on a file */
fn lock(fd: &File) -> c_int {
    let mut patience: c_int;

    /* try to lock every LOCK_RETRY seconds for LOCK_PATIENCE seconds */
    patience = LOCK_PATIENCE;
    loop {
        if fd.try_lock().is_ok() {
            return 0;
        }
        std::thread::sleep(std::time::Duration::from_secs(LOCK_RETRY as u64));
        patience -= LOCK_RETRY;
        if patience <= 0 {
            break;
        }
    }

    /* we've run out of patience -- give up */
    -1
}

/* release lock */
fn unlock(fd: &File) {
    let _ = fd.unlock();
}

/* release a log object */
unsafe fn log_clean(log: *mut gz_log) {
    let log = Box::from_raw(log);
    unlock(&log.fd);
}

/* read an unsigned long from a byte buffer little-endian */
fn make_ulg(buf: &[u8]) -> c_ulong {
    u32::from_le_bytes(buf[..4].try_into().unwrap()) as c_ulong
}

/* read an off_t from a byte buffer little-endian */
fn make_off(buf: &[u8]) -> i64 {
    i64::from_le_bytes(buf[..8].try_into().unwrap())
}

/* write an unsigned long little-endian to byte buffer */
fn dice_ulg(val: c_ulong, buf: &mut [u8]) {
    buf[..4].copy_from_slice(&(val as u32).to_le_bytes());
}

/* write an off_t little-endian to byte buffer */
fn dice_off(val: i64, buf: &mut [u8]) {
    buf[..8].copy_from_slice(&val.to_le_bytes());
}

/* initial, empty gzip file for appending */
static empty_gz: [u8; 45] = [
    0x1f, 0x8b,                 /* magic gzip id */
    8,                          /* compression method is deflate */
    4,                          /* there is an extra field */
    0, 0, 0, 0,                 /* no modification time provided */
    0, 0xff,                    /* no extra flags, no OS */
    20, 0, b'a', b'p', 16, 0,   /* extra field with "ap" subfield */
    32, 0, 0, 0, 0, 0, 0, 0,    /* offset of uncompressed data */
    32, 0, 0, 0, 0, 0, 0, 0,    /* offset of last block */
    1, 0, 0, 0xff, 0xff,        /* empty stored block (last) */
    0, 0, 0, 0,                 /* crc */
    0, 0, 0, 0                  /* uncompressed length */
];

/* Open a gzlog object, creating the log file if it does not exist.  Return
   NULL on error.  Note that gzlog_open() could take a long time to return if
   there is difficulty in locking the file. */

/* initialize a log object with locking */
pub unsafe fn gzlog_open(path: *const c_char) -> *mut c_void {
    let mut xlen: c_uint;
    let mut temp = [0u8; 20];
    let mut sub_len: c_uint;
    let mut good: bool;
    let log: *mut gz_log;

    /* open file, creating it if necessary, and locking it */
    let path = OsStr::from_bytes(CStr::from_ptr(path).to_bytes());
    let fd = match OpenOptions::new().read(true).write(true).create(true).truncate(false).mode(0o600).open(path) {
        Ok(fd) => fd,
        Err(_) => return null_mut(),
    };
    if lock(&fd) != 0 {
        return null_mut();
    }

    /* allocate log structure */
    log = Box::into_raw(Box::new(gz_log { id: GZLOGID, fd, extra: 0, mark_off: 0, last_off: 0, crc: 0, len: 0, stored: 0 }));
    let fd = &mut (*log).fd;

    /* if file is empty, write new gzip stream */
    if lseek(fd, SeekFrom::End(0)) == 0 {
        if !write(fd, &empty_gz) {
            log_clean(log);
            return null_mut();
        }
    }

    /* check gzip header */
    lseek(fd, SeekFrom::Start(0));
    if !read(fd, &mut temp[..12]) || temp[0] != 0x1f ||
        temp[1] != 0x8b || temp[2] != 8 || (temp[3] & 4) == 0 {
        log_clean(log);
        return null_mut();
    }

    /* process extra field to find "ap" sub-field */
    xlen = temp[10] as c_uint + ((temp[11] as c_uint) << 8);
    good = false;
    while xlen != 0 {
        if xlen < 4 || !read(fd, &mut temp[..4]) {
            break;
        }
        sub_len = temp[2] as c_uint;
        sub_len += (temp[3] as c_uint) << 8;
        xlen -= 4;
        if &temp[..2] == b"ap" && sub_len == 16 {
            good = true;
            break;
        }
        if xlen < sub_len {
            break;
        }
        lseek(fd, SeekFrom::Current(sub_len as i64));
        xlen -= sub_len;
    }
    if !good {
        log_clean(log);
        return null_mut();
    }

    /* read in "ap" sub-field */
    (*log).extra = lseek(fd, SeekFrom::Current(0));
    if !read(fd, &mut temp[..16]) {
        log_clean(log);
        return null_mut();
    }
    (*log).mark_off = make_off(&temp);
    (*log).last_off = make_off(&temp[8..]);

    /* get crc, length of gzip file */
    lseek(fd, SeekFrom::Start((*log).last_off as u64));
    if !read(fd, &mut temp[..13]) ||
        &temp[..5] != b"\x01\0\0\xff\xff" {
        log_clean(log);
        return null_mut();
    }
    (*log).crc = make_ulg(&temp[5..]);
    (*log).len = make_ulg(&temp[9..]);

    /* set up to write over empty last block */
    lseek(fd, SeekFrom::Start((*log).last_off as u64 + 5));
    (*log).stored = 0;
    log as *mut c_void
}

/* maximum amount to put in a stored block before starting a new one */
const MAX_BLOCK: c_uint = 16384;

/* Write to a gzlog object.  Return non-zero on error.  This function will
   simply write data to the file uncompressed.  Compression of the data
   will not occur until gzlog_close() is called.  It is expected that
   gzlog_write() is used for a short message, and then gzlog_close() is
   called.  If a large amount of data is to be written, then the application
   should write no more than 1 MB at a time with gzlog_write() before
   calling gzlog_close() and then gzlog_open() again. */

/* write a block to a log object */
pub unsafe fn gzlog_write(obj: *mut c_void, mut data: *const c_char, mut len: usize) -> c_int {
    let mut some: usize;
    let mut temp = [0u8; 5];

    /* check object */
    let log = obj as *mut gz_log;
    if log.is_null() || (*log).id != GZLOGID {
        return 1;
    }
    let log = &mut *log;

    /* write stored blocks until all of the input is written */
    loop {
        some = (MAX_BLOCK - log.stored) as usize;
        if some > len {
            some = len;
        }
        if !write(&mut log.fd, std::slice::from_raw_parts(data as *const u8, some)) {
            return 1;
        }
        log.crc = crc32(log.crc, data as *const Bytef, some as uInt);
        log.len = log.len.wrapping_add(some as c_ulong);
        len -= some;
        data = data.add(some);
        log.stored += some as c_uint;

        /* if the stored block is full, end it and start another */
        if log.stored == MAX_BLOCK {
            lseek(&mut log.fd, SeekFrom::Start(log.last_off as u64));
            temp[0] = 0;
            dice_ulg(log.stored as c_ulong + ((!log.stored as c_ulong) << 16),
                     &mut temp[1..]);
            if !write(&mut log.fd, &temp) {
                return 1;
            }
            log.last_off = lseek(&mut log.fd, SeekFrom::Current(log.stored as i64));
            lseek(&mut log.fd, SeekFrom::Current(5));
            log.stored = 0;
        }
        if len == 0 {
            break;
        }
    }
    0
}

/* recompress the remaining stored deflate data in place */
unsafe fn recomp(log: &mut gz_log) -> c_int {
    let mut strm: z_stream = std::mem::zeroed();
    let (mut len, max): (usize, usize);
    let mut r#in: Vec<u8>;
    let mut out: Vec<u8>;
    let mut temp = [0u8; 16];

    /* allocate space and read it all in (it's around 1 MB) */
    len = (log.last_off - log.mark_off) as usize;
    max = len + (len >> 12) + (len >> 14) + 11;
    out = vec![0; max];
    r#in = vec![0; len];
    lseek(&mut log.fd, SeekFrom::Start(log.mark_off as u64));
    if !read(&mut log.fd, &mut r#in) {
        return 1;
    }

    /* recompress in memory, decoding stored data as we go */
    /* note: this assumes that unsigned is four bytes or more */
    /*       consider not making that assumption */
    strm.zalloc = None;
    strm.zfree = None;
    strm.opaque = null_mut();
    if deflateInit2(&mut strm, Z_BEST_COMPRESSION, Z_DEFLATED, -15, 8,
        Z_DEFAULT_STRATEGY) != Z_OK {
        return 1;
    }
    strm.next_in = r#in.as_mut_ptr();
    strm.avail_out = max as uInt;
    strm.next_out = out.as_mut_ptr();
    while len >= 5 {
        if *strm.next_in != 0 {
            break;
        }
        strm.avail_in = *strm.next_in.add(1) as uInt + ((*strm.next_in.add(2) as uInt) << 8);
        strm.next_in = strm.next_in.add(5);
        len -= 5;
        if strm.avail_in != 0 {
            if len < strm.avail_in as usize {
                break;
            }
            len -= strm.avail_in as usize;
            let _ = deflate(&mut strm, Z_NO_FLUSH);
            if strm.avail_in != 0 || strm.avail_out == 0 {
                break;
            }
        }
    }
    let _ = deflate(&mut strm, Z_SYNC_FLUSH);
    let _ = deflateEnd(&mut strm);
    if len != 0 || strm.avail_out == 0 {
        return 1;
    }

    /* overwrite stored data with compressed data */
    lseek(&mut log.fd, SeekFrom::Start(log.mark_off as u64));
    len = max - strm.avail_out as usize;
    if !write(&mut log.fd, &out[..len]) {
        return 1;
    }

    /* write last empty block, crc, and length */
    log.last_off = lseek(&mut log.fd, SeekFrom::Current(0));
    log.mark_off = log.last_off;
    temp[0] = 1;
    dice_ulg(0xffff << 16, &mut temp[1..]);
    dice_ulg(log.crc, &mut temp[5..]);
    dice_ulg(log.len, &mut temp[9..]);
    if !write(&mut log.fd, &temp[..13]) {
        return 1;
    }

    /* truncate file to discard remaining stored data and old trailer */
    let end = lseek(&mut log.fd, SeekFrom::Current(0));
    let _ = log.fd.set_len(end as u64);

    /* update extra field to point to new last empty block */
    lseek(&mut log.fd, SeekFrom::Start(log.extra as u64));
    dice_off(log.mark_off, &mut temp);
    dice_off(log.last_off, &mut temp[8..]);
    if !write(&mut log.fd, &temp) {
        return 1;
    }
    0
}

/* maximum accumulation of stored blocks before compressing */
const MAX_STORED: i64 = 1048576;

/* Close a gzlog object.  Return non-zero on error.  The log file is locked
   until this function is called.  This function will compress stored data
   at the end of the gzip file if at least 1 MB has been accumulated.  Note
   that the file will not be a valid gzip file until this function completes.
 */

/* close log object */
pub unsafe fn gzlog_close(obj: *mut c_void) -> c_int {
    let mut temp = [0u8; 8];

    /* check object */
    let log = obj as *mut gz_log;
    if log.is_null() || (*log).id != GZLOGID {
        return 1;
    }
    let log = &mut *log;

    /* go to start of most recent block being written */
    lseek(&mut log.fd, SeekFrom::Start(log.last_off as u64));

    /* if some stuff was put there, update block */
    if log.stored != 0 {
        temp[0] = 0;
        dice_ulg(log.stored as c_ulong + ((!log.stored as c_ulong) << 16),
                 &mut temp[1..]);
        if !write(&mut log.fd, &temp[..5]) {
            return 1;
        }
        log.last_off = lseek(&mut log.fd, SeekFrom::Current(log.stored as i64));
    }

    /* write last block (empty) */
    if !write(&mut log.fd, b"\x01\0\0\xff\xff") {
        return 1;
    }

    /* write updated crc and uncompressed length */
    dice_ulg(log.crc, &mut temp);
    dice_ulg(log.len, &mut temp[4..]);
    if !write(&mut log.fd, &temp) {
        return 1;
    }

    /* put offset of that last block in gzip extra block */
    lseek(&mut log.fd, SeekFrom::Start(log.extra as u64 + 8));
    dice_off(log.last_off, &mut temp);
    if !write(&mut log.fd, &temp) {
        return 1;
    }

    /* if more than 1 MB stored, then time to compress it */
    if log.last_off - log.mark_off > MAX_STORED {
        if recomp(log) != 0 {
            return 1;
        }
    }

    /* unlock and close file */
    log_clean(log);
    0
}
