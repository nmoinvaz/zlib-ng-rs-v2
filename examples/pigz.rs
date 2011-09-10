/* pigz.rs -- parallel implementation of gzip
 * Copyright (C) 2007 Mark Adler
 * Version 1.1  28 January 2007  Mark Adler
 */

/* Version history:
   1.0  17 Jan 2007  First version
   1.1  28 Jan 2007  Avoid void * arithmetic (some compilers don't get that)
                     Add note about requiring zlib 1.2.3
                     Allow compression level 0 (no compression)
                     Completely rewrite parallelism -- add a write thread
                     Use deflateSetDictionary() to make use of history
                     Tune argument defaults to best performance on four cores
 */

/*
   pigz compresses from stdin to stdout using threads to make use of multiple
   processors and cores.  The input is broken up into 128 KB chunks, and each
   is compressed separately.  The CRC for each chunk is also calculated
   separately.  The compressed chunks are written in order to the output,
   and the overall CRC is calculated from the CRC's of the chunks.

   The compressed data format generated is the gzip format using the deflate
   compression method.  First a gzip header is written, followed by raw deflate
   partial streams.  They are partial, in that they do not have a terminating
   block.  At the end, the deflate stream is terminated with a final empty
   static block, and lastly a gzip trailer is written with the CRC and the
   number of input bytes.

   Each raw deflate partial stream is terminated by an empty stored block
   (using the Z_SYNC_FLUSH option of zlib), in order to end that partial
   bit stream at a byte boundary.  That allows the partial streams to be
   concantenated simply as sequences of bytes.  This adds a very small four
   or five byte overhead to the output for each input chunk.

   zlib's crc32_combine() routine allows the calcuation of the CRC of the
   entire input using the independent CRC's of the chunks.  pigz requires zlib
   version 1.2.3 or later, since that is the first version that provides the
   crc32_combine() function.

   pigz uses the POSIX pthread library for thread control and communication.
 */

use std::ffi::{c_int, c_long, c_uint, c_ulong, c_void};
use std::process::exit;
use std::ptr::null_mut;
use std::sync::{Condvar, Mutex};
use std::thread::{JoinHandle, spawn};
use z::zlib::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
    fn read(desc: c_int, buf: *mut c_void, len: usize) -> isize;
    fn write(desc: c_int, buf: *const c_void, len: usize) -> isize;
}

/* exit with error */
fn bail(msg: &str) -> ! {
    eprint!("pigz abort: {msg}\n");
    exit(1);
}

/* read up to len bytes into buf, repeating read() calls as needed */
unsafe fn readn(desc: c_int, mut buf: *mut u8, mut len: usize) -> usize {
    let mut ret: isize;
    let mut got: usize;

    got = 0;
    while len != 0 {
        ret = read(desc, buf as *mut c_void, len);
        if ret < 0 {
            bail("read error");
        }
        if ret == 0 {
            break;
        }
        buf = buf.add(ret as usize);
        len -= ret as usize;
        got += ret as usize;
    }
    got
}

/* write len bytes, repeating write() calls as needed */
unsafe fn writen(desc: c_int, mut buf: *const u8, mut len: usize) {
    let mut ret: isize;

    while len != 0 {
        ret = write(desc, buf as *const c_void, len);
        if ret < 1 {
            bail("write error");
        }
        buf = buf.add(ret as usize);
        len -= ret as usize;
    }
}

/* a flag variable for communication between two threads */
struct flag {
    value: Mutex<c_int>, /* value of flag */
    cond: Condvar,       /* condition for signaling on flag change */
}

/* initialize a flag for use, starting with value val */
fn flag_init(val: c_int) -> flag {
    flag { value: Mutex::new(val), cond: Condvar::new() }
}

/* set the flag to val, signal another process that may be waiting for it */
fn flag_set(me: &flag, val: c_int) {
    let mut value = me.value.lock().unwrap();
    *value = val;
    me.cond.notify_one();
}

/* if it isn't already, wait for some other thread to set the flag to val */
fn flag_wait(me: &flag, val: c_int) {
    let mut value = me.value.lock().unwrap();
    while *value != val {
        value = me.cond.wait(value).unwrap();
    }
}

/* if flag is equal to val, wait for some other thread to change it */
fn flag_wait_not(me: &flag, val: c_int) {
    let mut value = me.value.lock().unwrap();
    while *value == val {
        value = me.cond.wait(value).unwrap();
    }
}

/* a unit of work to feed to compress_thread() -- it is assumed that the out
   buffer is large enough to hold the maximum size len bytes could deflate to,
   plus five bytes for the final sync marker */
struct work {
    len: usize,                    /* length of input */
    crc: c_ulong,                  /* crc of input */
    buf: *mut u8,                  /* input */
    out: *mut u8,                  /* space for output (guaranteed big enough) */
    strm: z_stream,                /* pre-initialized z_stream */
    busy: flag,                    /* busy flag indicating work unit in use */
    comp: Option<JoinHandle<()>>,  /* this compression thread */
}

/* busy flag values */
const IDLE: c_int = 0;  /* compress and writing done -- can start compress */
const COMP: c_int = 1;  /* compress -- input and output buffers in use */
const WRITE: c_int = 2; /* compress done, writing output -- can read input */

/* read-only globals (set by main/read thread before others started) */
static mut ind: c_int = 0;               /* input file descriptor */
static mut outd: c_int = 0;              /* output file descriptor */
static mut level: c_int = 0;             /* compression level */
static mut procs: c_int = 0;             /* number of compression threads (>= 2) */
static mut size: usize = 0;              /* uncompressed input size per thread (>= 32K) */
static mut jobs: *mut work = null_mut(); /* work units: jobs[0..procs-1] */

/* next and previous jobs[] indices */
unsafe fn NEXT(n: c_int) -> c_int {
    if n == procs - 1 { 0 } else { n + 1 }
}
unsafe fn PREV(n: c_int) -> c_int {
    if n == 0 { procs - 1 } else { n - 1 }
}

/* the work unit with this index */
unsafe fn job_at(n: c_int) -> *mut work {
    jobs.add(n as usize)
}

/* sliding dictionary size for deflate */
const DICT: usize = 32768;

/* largest power of 2 that fits in an unsigned int -- used to limit requests
   to zlib functions that use unsigned int lengths */
const MAX: usize = (c_uint::MAX as usize >> 1) + 1;

/* compress thread: compress the input in the provided work unit and compute
   its crc -- assume that the amount of space at job->out is guaranteed to be
   enough for the compressed output, as determined by the maximum expansion
   of deflate compression -- use the input in the previous work unit (if there
   is one) to set the deflate dictionary for better compression */
unsafe fn compress_thread(job: *mut work) {
    let mut len: usize;                                /* input length for this work unit */
    let mut crc: c_ulong;                              /* crc of input data */
    let prev: *mut work;                               /* previous work unit */
    let strm: *mut z_stream = &raw mut (*job).strm;    /* zlib stream for this work unit */

    /* reset state for a new compressed stream */
    let _ = deflateReset(strm);

    /* initialize input, output, and crc */
    (*strm).next_in = (*job).buf;
    (*strm).next_out = (*job).out;
    len = (*job).len;
    crc = crc32(0, null_mut(), 0);

    /* set dictionary if this isn't the first work unit, and if we will be
           compressing something (the read thread assures that the dictionary
           data in the previous work unit is still there) */
    prev = job_at(PREV(job.offset_from(jobs) as c_int));
    if !(*prev).buf.is_null() && len != 0 {
        deflateSetDictionary(strm, (*prev).buf.add(size - DICT), DICT as uInt);
    }

    /* run MAX-sized amounts of input through deflate and crc32 -- this loop
           is needed for those cases where the integer type is smaller than the
           size_t type, or when len is close to the limit of the size_t type */
    while len > MAX {
        (*strm).avail_in = MAX as uInt;
        (*strm).avail_out = uInt::MAX;
        crc = crc32(crc, (*strm).next_in, (*strm).avail_in);
        let _ = deflate(strm, Z_NO_FLUSH);
        len -= MAX;
    }

    /* run last piece through deflate and crc32, follow with a sync marker */
    if len != 0 {
        (*strm).avail_in = len as uInt;
        (*strm).avail_out = uInt::MAX;
        crc = crc32(crc, (*strm).next_in, (*strm).avail_in);
        let _ = deflate(strm, Z_SYNC_FLUSH);
    }

    /* don't need to Z_FINISH, since we'd delete the last two bytes anyway */

    /* return result */
    (*job).crc = crc;
}

/* put a 4-byte integer into a byte array in LSB order */
fn PUT4(a: &mut [u8], b: c_ulong) {
    a[..4].copy_from_slice(&(b as u32).to_le_bytes());
}

/* write thread: wait for compression threads to complete, write output in
   order, also write gzip header and trailer around the compressed data */
unsafe fn write_thread() {
    let mut n: c_int;       /* compress thread index */
    let mut len: usize;     /* length of input processed */
    let mut tot: c_ulong;   /* total uncompressed size (overflow ok) */
    let mut crc: c_ulong;   /* CRC-32 of uncompressed data */
    let mut wrap: [u8; 10]; /* gzip header or trailer */

    /* write simple gzip header */
    wrap = *b"\x1f\x8b\x08\0\0\0\0\0\0\x03";
    wrap[8] = if level == 9 { 2 } else if level == 1 { 4 } else { 0 };
    writen(outd, wrap.as_ptr(), 10);

    /* process output of compress threads until end of input */
    tot = 0;
    crc = crc32(0, null_mut(), 0);
    n = 0;
    loop {
        let job = job_at(n);

        /* wait for compress thread to start, then wait to complete */
        flag_wait(&(*job).busy, COMP);
        let _ = (*job).comp.take().unwrap().join();

        /* now that compress is done, allow read thread to use input buffer */
        flag_set(&(*job).busy, WRITE);

        /* write compressed data and update length and crc */
        writen(outd, (*job).out, (*job).strm.next_out.offset_from((*job).out) as usize);
        len = (*job).len;
        tot = tot.wrapping_add(len as c_ulong);
        crc = crc32_combine(crc, (*job).crc, len as z_off_t);

        /* release this work unit and go to the next work unit */
        flag_set(&(*job).busy, IDLE);
        n = NEXT(n);

        /* an input buffer less than size in length indicates end of input */
        if len != size {
            break;
        }
    }

    /* write final static block and gzip trailer (crc and len mod 2^32) */
    wrap[0] = 3;
    wrap[1] = 0;
    PUT4(&mut wrap[2..], crc);
    PUT4(&mut wrap[6..], tot);
    writen(outd, wrap.as_ptr(), 10);
}

/* one-time initialization of a work unit -- this is where we set the deflate
   compression level and request raw deflate, and also where we set the size
   of the output buffer to guarantee enough space for a worst-case deflate
   ending with a Z_SYNC_FLUSH */
unsafe fn job_init(job: *mut work) {
    let ret: c_int; /* deflateInit2() return value */

    (*job).buf = malloc(size) as *mut u8;
    (*job).out = malloc(size + (size >> 11) + 10) as *mut u8;
    (*job).strm.zfree = None;
    (*job).strm.zalloc = None;
    (*job).strm.opaque = null_mut();
    ret = deflateInit2(&raw mut (*job).strm, level, Z_DEFLATED, -15, 8,
                       Z_DEFAULT_STRATEGY);
    if (*job).buf.is_null() || (*job).out.is_null() || ret != Z_OK {
        bail("not enough memory");
    }
}

/* compress ind to outd in the gzip format, using multiple threads for the
   compression and crc calculation and another thread for writing the output --
   the read thread is the main thread */
unsafe fn read_thread() {
    let mut n: c_int;            /* general index */
    let mut got: usize;          /* amount read */
    let write: JoinHandle<()>;   /* write thread */

    /* allocate and set up work list (individual work units will be initialized
           as needed, in case the input is short), assure that allocation size
           arithmetic does not overflow */
    if size.checked_add((size >> 11) + 10).is_none_or(|n| n > isize::MAX as usize) ||
        usize::MAX / procs as usize <= size_of::<work>() || {
            jobs = malloc(procs as usize * size_of::<work>()) as *mut work;
            jobs.is_null()
        } {
        bail("not enough memory");
    }
    for n in 0..procs {
        job_at(n).write(work { len: 0, crc: 0, buf: null_mut(), out: null_mut(), strm: std::mem::zeroed(),
                               busy: flag_init(IDLE), comp: None });
    }

    /* start write thread */
    write = spawn(|| write_thread());

    /* read from input and start compress threads (write thread will pick up
       the output of the compress threads) */
    n = 0;
    loop {
        /* initialize this work unit if it's the first time it's used */
        if (*job_at(n)).buf.is_null() {
            job_init(job_at(n));
        }

        /* read input data, but wait for last compress on this work unit to be
                   done, and wait for the dictionary to be used by the last compress on
                   the next work unit */
        flag_wait_not(&(*job_at(n)).busy, COMP);
        flag_wait_not(&(*job_at(NEXT(n))).busy, COMP);
        got = readn(ind, (*job_at(n)).buf, size);

        /* start compress thread, but wait for write to be done first */
        flag_wait(&(*job_at(n)).busy, IDLE);
        (*job_at(n)).len = got;
        (*job_at(n)).comp = Some(spawn(move || compress_thread(job_at(n))));

        /* mark work unit so write thread knows compress was started */
        flag_set(&(*job_at(n)).busy, COMP);

        /* go to the next work unit */
        n = NEXT(n);

        /* do until end of input, indicated by a read less than size */
        if got != size {
            break;
        }
    }

    /* wait for the write thread to complete -- the write thread will join with
           all of the compress threads, so this waits for all of the threads to
           complete */
    let _ = write.join();

    /* free up all requested resources and return */
    for n in (0..procs).rev() {
        let mut job = job_at(n).read();
        let _ = deflateEnd(&mut job.strm);
        free(job.out as *mut c_void);
        free(job.buf as *mut c_void);
    }
    free(jobs as *mut c_void);
}

/* the number at the start of an argument, like atol() */
fn atol(arg: &str) -> c_long {
    let arg = arg.trim_ascii_start();
    let digits = arg.strip_prefix(['+', '-']).unwrap_or(arg);
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    let value = digits[..end].parse::<c_long>().unwrap_or(0);
    if arg.starts_with('-') { -value } else { value }
}

/* Process arguments for level, size, and procs, compress from stdin to
   stdout in the gzip format.  Note that procs must be at least two in
   order to provide a dictionary in one work unit for the other work
   unit, and that size must be at least 32K to store a full dictionary. */
fn main() {
    unsafe {
        let mut get: c_int; /* command line parameters to get */

        /* set defaults -- 32 processes and 128K buffers was found to provide
               good utilization of four cores (about 97%) and balanced the overall
               execution time impact of more threads against more dictionary
               processing for a fixed amount of memory -- the memory usage for these
               settings and full use of all work units (at least 4 MB of input) is
               16.2 MB
               */
        level = Z_DEFAULT_COMPRESSION;
        procs = 32;
        size = 131072;

        /* process command-line arguments */
        get = 0;
        for arg in std::env::args().skip(1) {
            if let Some(options) = arg.strip_prefix('-') {
                for option in options.bytes() {
                    match option {
                        b'0'..=b'9' => level = (option - b'0') as c_int, /* compression level */
                        b'b' => get |= 1, /* chunk size in K */
                        b'p' => get |= 2, /* number of processes */
                        b'h' => { /* help */
                            eprint!("usage: pigz [-0..9] [-b blocksizeinK]");
                            eprint!(" [-p processes] < foo > foo.gz\n");
                            return;
                        }
                        _ => bail("invalid option"),
                    }
                }
            } else if get & 1 != 0 {
                if get & 2 != 0 {
                    bail("you need to separate the -b and -p options");
                }
                size = (atol(&arg) as usize) << 10; /* chunk size */
                if size < DICT {
                    bail("invalid option");
                }
                get = 0;
            } else if get & 2 != 0 {
                procs = atol(&arg) as c_int; /* processes */
                if procs < 2 {
                    bail("invalid option");
                }
                get = 0;
            } else {
                bail("invalid option (you need to pipe input and output)");
            }
        }
        if get != 0 {
            bail("missing option argument");
        }

        /* do parallel compression from stdin to stdout (the read thread starts up
               the write thread and the compression threads, and they all join before
               the read thread returns) */
        ind = 0;
        outd = 1;
        read_thread();
    }
}
