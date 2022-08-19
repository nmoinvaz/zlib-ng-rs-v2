/* infcover.rs -- test zlib's inflate routines with full code coverage
 * Copyright (C) 2011, 2016 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* to use, do: ./configure --cover && make cover */
use std::ffi::{CStr, c_int, c_uchar, c_uint, c_void};
use std::ptr::{null, null_mut, write_bytes};
use z::zbuild::*;
use z::zutil::*;

/* get definition of internal structure so we can mess with it (see pull()),
   and so we can call inflate_trees() (see cover5()) */
use z::inflate::{inflate_mode, inflate_state};
use z::inftrees::*;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

/* -- memory tracking routines -- */

/*
   These memory tracking routines are provided to zlib and track all of zlib's
   allocations and deallocations, check for LIFO operations, keep a current
   and high water mark of total bytes requested, optionally set a limit on the
   total memory that can be allocated, and when done check for memory leaks.

   They are used as follows:

   PREFIX3(stream) strm;
   mem_setup(&strm)         initializes the memory tracking and sets the
                            zalloc, zfree, and opaque members of strm to use
                            memory tracking for all zlib operations on strm
   mem_limit(&strm, limit)  sets a limit on the total bytes requested -- a
                            request that exceeds this limit will result in an
                            allocation failure (returns NULL) -- setting the
                            limit to zero means no limit, which is the default
                            after mem_setup()
   mem_used(&strm, "msg")   prints to stderr "msg" and the total bytes used
   mem_high(&strm, "msg")   prints to stderr "msg" and the high water mark
   mem_done(&strm, "msg")   ends memory tracking, releases all allocations
                            for the tracking as well as leaked zlib blocks, if
                            any.  If there was anything unusual, such as leaked
                            blocks, non-FIFO frees, or frees of addresses not
                            allocated, then "msg" and information about the
                            problem is printed to stderr.  If everything is
                            normal, nothing is printed. mem_done resets the
                            strm members to NULL to use the default memory
                            allocation routines on the next zlib initialization
                            using strm.
 */

/* these items are strung together in a linked list, one for each allocation */
struct mem_item {
    ptr: *mut c_void,           /* pointer to allocated memory */
    size: usize,                /* requested size of allocation */
    next: *mut mem_item,        /* pointer to next item in list, or NULL */
}

/* this structure is at the root of the linked list, and tracks statistics */
struct mem_zone {
    first: *mut mem_item,       /* pointer to first item in list, or NULL */
    total: usize,               /* total allocations */
    highwater: usize,           /* largest total */
    limit: usize,               /* memory allocation limit, or 0 if no limit */
    notlifo: c_int,             /* count of non-LIFO frees */
    rogue: c_int,               /* count of rogue frees */
}

/* memory allocation routine to pass to zlib */
unsafe extern "C" fn mem_alloc(mem: *mut c_void, count: c_uint, size: c_uint) -> *mut c_void {
    let ptr: *mut c_void;
    let item: *mut mem_item;
    let zone = mem as *mut mem_zone;
    let len = count as usize * size as usize;

    /* induced allocation failure */
    if zone.is_null() || ((*zone).limit != 0 && (*zone).total + len > (*zone).limit) {
        return null_mut();
    }

    /* perform allocation using the standard library, fill memory with a
       non-zero value to make sure that the code isn't depending on zeros */
    ptr = malloc(len);
    if ptr.is_null() {
        return null_mut();
    }
    write_bytes(ptr as *mut u8, 0xa5, len);

    /* create a new item for the list */
    item = malloc(size_of::<mem_item>()) as *mut mem_item;
    if item.is_null() {
        free(ptr);
        return null_mut();
    }
    (*item).ptr = ptr;
    (*item).size = len;

    /* insert item at the beginning of the list */
    (*item).next = (*zone).first;
    (*zone).first = item;

    /* update the statistics */
    (*zone).total += (*item).size;
    if (*zone).total > (*zone).highwater {
        (*zone).highwater = (*zone).total;
    }

    /* return the allocated memory */
    ptr
}

/* memory free routine to pass to zlib */
unsafe extern "C" fn mem_free(mem: *mut c_void, ptr: *mut c_void) {
    let mut item: *mut mem_item;
    let mut next: *mut mem_item;
    let zone = mem as *mut mem_zone;

    /* if no zone, just do a free */
    if zone.is_null() {
        free(ptr);
        return;
    }

    /* point next to the item that matches ptr, or NULL if not found -- remove
       the item from the linked list if found */
    next = (*zone).first;
    if !next.is_null() {
        if (*next).ptr == ptr {
            (*zone).first = (*next).next;   /* first one is it, remove from list */
        } else {
            loop {                          /* search the linked list */
                item = next;
                next = (*item).next;
                if next.is_null() || (*next).ptr == ptr {
                    break;
                }
            }
            if !next.is_null() {            /* if found, remove from linked list */
                (*item).next = (*next).next;
                (*zone).notlifo += 1;       /* not a LIFO free */
            }
        }
    }

    /* if found, update the statistics and free the item */
    if !next.is_null() {
        (*zone).total -= (*next).size;
        free(next as *mut c_void);
    }
    /* if not found, update the rogue count */
    else {
        (*zone).rogue += 1;
    }

    /* in any case, do the requested free with the standard library function */
    free(ptr);
}

/* set up a controlled memory allocation space for monitoring, set the stream
   parameters to the controlled routines, with opaque pointing to the space */
unsafe fn mem_setup(strm: &mut z_stream) {
    let zone: *mut mem_zone;

    zone = malloc(size_of::<mem_zone>()) as *mut mem_zone;
    assert!(!zone.is_null());
    (*zone).first = null_mut();
    (*zone).total = 0;
    (*zone).highwater = 0;
    (*zone).limit = 0;
    (*zone).notlifo = 0;
    (*zone).rogue = 0;
    strm.opaque = zone as voidpf;
    strm.zalloc = Some(mem_alloc);
    strm.zfree = Some(mem_free);
}

/* set a limit on the total memory allocation, or 0 to remove the limit */
unsafe fn mem_limit(strm: &mut z_stream, limit: usize) {
    let zone = strm.opaque as *mut mem_zone;

    (*zone).limit = limit;
}

/* show the current total requested allocations in bytes */
unsafe fn mem_used(strm: &z_stream, prefix: &str) {
    let zone = strm.opaque as *mut mem_zone;

    eprintln!("{}: {} allocated", prefix, { (*zone).total });
}

/* show the high water allocation in bytes */
unsafe fn mem_high(strm: &z_stream, prefix: &str) {
    let zone = strm.opaque as *mut mem_zone;

    eprintln!("{}: {} high water mark", prefix, { (*zone).highwater });
}

/* release the memory allocation zone -- if there are any surprises, notify */
unsafe fn mem_done(strm: &mut z_stream, prefix: &str) {
    let mut count = 0;
    let mut item: *mut mem_item;
    let mut next: *mut mem_item;
    let zone = strm.opaque as *mut mem_zone;

    /* show high water mark */
    mem_high(strm, prefix);

    /* free leftover allocations and item structures, if any */
    item = (*zone).first;
    while !item.is_null() {
        free((*item).ptr);
        next = (*item).next;
        free(item as *mut c_void);
        item = next;
        count += 1;
    }

    /* issue alerts about anything unexpected */
    if count != 0 || (*zone).total != 0 {
        eprintln!("** {}: {} bytes in {} blocks not freed", prefix, { (*zone).total }, count);
    }
    if (*zone).notlifo != 0 {
        eprintln!("** {}: {} frees not LIFO", prefix, { (*zone).notlifo });
    }
    if (*zone).rogue != 0 {
        eprintln!("** {}: {} frees not recognized", prefix, { (*zone).rogue });
    }

    /* free the zone and delete from the stream */
    free(zone as *mut c_void);
    strm.opaque = null_mut();
    strm.zalloc = None;
    strm.zfree = None;
}

/* -- inflate test routines -- */

/* Decode a hexadecimal string and return the bytes.  This decodes liberally,
   in that hex digits can be adjacent, in which case two in a row writes a
   byte.  Or they can be delimited by any non-hex character, where the
   delimiters are ignored except when a single hex digit is followed by a
   delimiter, where that single digit writes a byte. */
fn h2b(hex: &str) -> Vec<c_uchar> {
    let mut r#in: Vec<c_uchar>;
    let mut val: c_uint;
    let inlen: usize;

    inlen = (hex.len() + 1) >> 1;
    assert!(inlen != 0);    /* tell static analyzer we won't call malloc(0) */
    r#in = Vec::with_capacity(inlen);
    val = 1;
    for hex in hex.bytes().chain([0]) { /* go through the loop with the terminating null */
        if hex >= b'0' && hex <= b'9' {
            val = (val << 4) + (hex - b'0') as c_uint;
        } else if hex >= b'A' && hex <= b'F' {
            val = (val << 4) + (hex - b'A') as c_uint + 10;
        } else if hex >= b'a' && hex <= b'f' {
            val = (val << 4) + (hex - b'a') as c_uint + 10;
        } else if val != 1 && val < 32 { /* one digit followed by delimiter */
            val += 240;                 /* make it look like two digits */
        }
        if val > 255 {                  /* have two digits */
            r#in.push((val & 0xff) as c_uchar); /* save the decoded byte */
            val = 1;                    /* start over */
        }
    }
    assert!(!r#in.is_empty()); /* tell static analyzer we won't call realloc(in, 0) */
    r#in
}

/* generic inflate() run, where hex is the hexadecimal input data, what is the
   text to include in an error message, step is how much input data to feed
   inflate() on each call, or zero to feed it all, win is the window bits
   parameter to inflateInit2(), len is the size of the output buffer, and err
   is the error code expected from the first inflate() call (the second
   inflate() call is expected to return Z_STREAM_END).  If win is 47, then
   header information is collected with inflateGetHeader().  If a zlib stream
   is looking for a dictionary, then an empty dictionary is provided.
   inflate() is run until all of the input data is consumed. */
unsafe fn inf(hex: &str, what: &str, mut step: c_uint, win: c_int, len: c_uint, mut err: c_int) {
    let mut ret: c_int;
    let mut have: c_uint;
    let mut r#in: Vec<c_uchar>;
    let mut out: Vec<c_uchar>;
    let mut strm: z_stream = core::mem::zeroed();
    let mut copy: z_stream = core::mem::zeroed();
    let mut head: gz_header = core::mem::zeroed();

    mem_setup(&mut strm);
    strm.avail_in = 0;
    strm.next_in = null();
    ret = inflateInit2(&mut strm, win);
    if ret != Z_OK {
        mem_done(&mut strm, what);
        return;
    }
    out = vec![0; len as usize];
    if win == 47 {
        head.extra = out.as_mut_ptr();
        head.extra_max = len;
        head.name = out.as_mut_ptr();
        head.name_max = len;
        head.comment = out.as_mut_ptr();
        head.comm_max = len;
        ret = inflateGetHeader(&mut strm, &mut head);
        assert!(ret == Z_OK);
    }
    r#in = h2b(hex);
    have = r#in.len() as c_uint;
    if step == 0 || step > have {
        step = have;
    }
    strm.avail_in = step;
    have -= step;
    strm.next_in = r#in.as_mut_ptr();
    loop {
        strm.avail_out = len;
        strm.next_out = out.as_mut_ptr();
        ret = inflate(&mut strm, Z_NO_FLUSH);
        assert!(err == 9 || ret == err);
        if ret != Z_OK && ret != Z_BUF_ERROR && ret != Z_NEED_DICT {
            break;
        }
        if ret == Z_NEED_DICT {
            ret = inflateSetDictionary(&mut strm, r#in.as_ptr(), 1);
            assert!(ret == Z_DATA_ERROR);
            mem_limit(&mut strm, 1);
            ret = inflateSetDictionary(&mut strm, out.as_ptr(), 0);
            assert!(ret == Z_MEM_ERROR);
            mem_limit(&mut strm, 0);
            (*(strm.state as *mut inflate_state)).mode = inflate_mode::DICT;
            ret = inflateSetDictionary(&mut strm, out.as_ptr(), 0);
            assert!(ret == Z_OK);
            ret = inflate(&mut strm, Z_NO_FLUSH);
            assert!(ret == Z_BUF_ERROR);
        }
        ret = inflateCopy(&mut copy, &mut strm);
        assert!(ret == Z_OK);
        ret = inflateEnd(&mut copy);
        assert!(ret == Z_OK);
        err = 9;                        /* don't care next time around */
        have += strm.avail_in;
        strm.avail_in = if step > have { have } else { step };
        have -= strm.avail_in;
        if strm.avail_in == 0 {
            break;
        }
    }
    ret = inflateReset2(&mut strm, -8);
    assert!(ret == Z_OK);
    ret = inflateEnd(&mut strm);
    assert!(ret == Z_OK);
    mem_done(&mut strm, what);
}

/* cover all of the lines in inflate.rs up to inflate() */
unsafe fn cover_support() {
    let mut ret: c_int;
    let mut strm: z_stream = core::mem::zeroed();

    mem_setup(&mut strm);
    strm.avail_in = 0;
    strm.next_in = null();
    ret = inflateInit(&mut strm);
    assert!(ret == Z_OK);
    mem_used(&strm, "inflate init");
    ret = inflatePrime(&mut strm, 5, 31);
    assert!(ret == Z_OK);
    ret = inflatePrime(&mut strm, -1, 0);
    assert!(ret == Z_OK);
    ret = inflateSetDictionary(&mut strm, null_mut(), 0);
    assert!(ret == Z_STREAM_ERROR);
    ret = inflateEnd(&mut strm);
    assert!(ret == Z_OK);
    mem_done(&mut strm, "prime");

    inf("63 0", "force window allocation", 0, -15, 1, Z_OK);
    inf("63 18 5", "force window replacement", 0, -8, 259, Z_OK);
    inf("63 18 68 30 d0 0 0", "force split window update", 4, -8, 259, Z_OK);
    inf("3 0", "use fixed blocks", 0, -15, 1, Z_STREAM_END);
    inf("", "bad window size", 0, 1, 0, Z_STREAM_ERROR);

    #[cfg(feature = "zlib_compat")]
    {
        mem_setup(&mut strm);
        strm.avail_in = 0;
        strm.next_in = null();
        ret = inflateInit_(&mut strm, z::PREFIX2!(VERSION).as_ptr().add(1), size_of::<z_stream>() as c_int);
        assert!(ret == Z_VERSION_ERROR);
        mem_done(&mut strm, "wrong version");
    }

    strm.avail_in = 0;
    strm.next_in = null();
    ret = inflateInit(&mut strm);
    assert!(ret == Z_OK);
    ret = inflateEnd(&mut strm);
    assert!(ret == Z_OK);
    eprintln!("inflate built-in memory routines");
}

/* cover all inflate() header and trailer cases and code after inflate() */
unsafe fn cover_wrap() {
    let mut ret: c_int;
    let mut strm: z_stream = core::mem::zeroed();
    let mut copy: z_stream = core::mem::zeroed();
    let dict: [c_uchar; 257] = [0; 257];

    ret = inflate(null_mut(), 0);
    assert!(ret == Z_STREAM_ERROR);
    ret = inflateEnd(null_mut());
    assert!(ret == Z_STREAM_ERROR);
    ret = inflateCopy(null_mut(), null_mut());
    assert!(ret == Z_STREAM_ERROR);
    eprintln!("inflate bad parameters");

    inf("1f 8b 0 0", "bad gzip method", 0, 31, 0, Z_DATA_ERROR);
    inf("1f 8b 8 80", "bad gzip flags", 0, 31, 0, Z_DATA_ERROR);
    inf("77 85", "bad zlib method", 0, 15, 0, Z_DATA_ERROR);
    inf("8 99", "set window size from header", 0, 0, 0, Z_OK);
    inf("78 9c", "bad zlib window size", 0, 8, 0, Z_DATA_ERROR);
    inf("78 9c 63 0 0 0 1 0 1", "check adler32", 0, 15, 1, Z_STREAM_END);
    inf("1f 8b 8 1e 0 0 0 0 0 0 1 0 0 0 0 0 0", "bad header crc", 0, 47, 1,
        Z_DATA_ERROR);
    inf("1f 8b 8 2 0 0 0 0 0 0 1d 26 3 0 0 0 0 0 0 0 0 0", "check gzip length",
        0, 47, 0, Z_STREAM_END);
    inf("78 90", "bad zlib header check", 0, 47, 0, Z_DATA_ERROR);
    inf("8 b8 0 0 0 1", "need dictionary", 0, 8, 0, Z_NEED_DICT);
    inf("78 9c 63 0", "compute adler32", 0, 15, 1, Z_OK);

    mem_setup(&mut strm);
    strm.avail_in = 0;
    strm.next_in = null();
    ret = inflateInit2(&mut strm, -8);
    strm.avail_in = 2;
    strm.next_in = c"\x63".as_ptr() as *const c_uchar;
    strm.avail_out = 1;
    strm.next_out = &raw mut ret as *mut c_uchar;
    mem_limit(&mut strm, 1);
    ret = inflate(&mut strm, Z_NO_FLUSH);
    assert!(ret == Z_MEM_ERROR);
    ret = inflate(&mut strm, Z_NO_FLUSH);
    assert!(ret == Z_MEM_ERROR);
    mem_limit(&mut strm, 0);
    ret = inflateSetDictionary(&mut strm, dict.as_ptr(), 257);
    assert!(ret == Z_OK);
    mem_limit(&mut strm, (size_of::<inflate_state>() << 1) + 256);
    ret = inflatePrime(&mut strm, 16, 0);
    assert!(ret == Z_OK);
    strm.avail_in = 2;
    strm.next_in = c"\x80".as_ptr() as *const c_uchar;
    ret = inflateSync(&mut strm);
    assert!(ret == Z_DATA_ERROR);
    ret = inflate(&mut strm, Z_NO_FLUSH);
    assert!(ret == Z_STREAM_ERROR);
    strm.avail_in = 4;
    strm.next_in = b"\0\0\xff\xff".as_ptr() as *const c_uchar;
    ret = inflateSync(&mut strm);
    assert!(ret == Z_OK);
    inflateSyncPoint(&mut strm);
    ret = inflateCopy(&mut copy, &mut strm);
    assert!(ret == Z_MEM_ERROR);
    mem_limit(&mut strm, 0);
    ret = inflateUndermine(&mut strm, 1);
    if cfg!(feature = "inflate_allow_invalid_distance_toofar_arrr") {
        assert!(ret == Z_OK);
    } else {
        assert!(ret == Z_DATA_ERROR);
    }
    inflateMark(&mut strm);
    ret = inflateEnd(&mut strm);
    assert!(ret == Z_OK);
    mem_done(&mut strm, "miscellaneous, force memory errors");
}

/* input and output functions for inflateBack() */
unsafe extern "C" fn pull(desc: *mut c_void, buf: *mut *const c_uchar) -> c_uint {
    static mut next: c_uint = 0;
    static mut dat: [c_uchar; 4] = [0x63, 0, 2, 0];
    let state: *mut inflate_state;

    if desc.is_null() {
        next = 0;
        return 0;   /* no input (already provided at next_in) */
    }
    state = (*(desc as *mut z_stream)).state as *mut inflate_state;
    if !state.is_null() {
        (*state).mode = inflate_mode::SYNC;   /* force an otherwise impossible situation */
    }
    if (next as usize) < size_of::<[c_uchar; 4]>() {
        *buf = (&raw mut dat as *mut c_uchar).add(next as usize);
        next += 1;
        1
    } else {
        0
    }
}

unsafe extern "C" fn push(desc: *mut c_void, buf: *mut c_uchar, len: c_uint) -> c_int {
    !desc.is_null() as c_int    /* force error if desc not null */
}

/* cover inflateBack() up to common deflate data cases and after those */
unsafe fn cover_back() {
    let mut ret: c_int;
    let mut strm: z_stream = core::mem::zeroed();
    let mut win: [c_uchar; 32768] = [0; 32768];

    #[cfg(feature = "zlib_compat")]
    {
        ret = inflateBackInit_(null_mut(), 0, win.as_mut_ptr(), null_mut(), 0);
        assert!(ret == Z_VERSION_ERROR);
    }

    ret = inflateBackInit(null_mut(), 0, win.as_mut_ptr());
    assert!(ret == Z_STREAM_ERROR);
    ret = inflateBack(null_mut(), None, null_mut(), None, null_mut());
    assert!(ret == Z_STREAM_ERROR);
    ret = inflateBackEnd(null_mut());
    assert!(ret == Z_STREAM_ERROR);
    eprintln!("inflateBack bad parameters");

    mem_setup(&mut strm);
    ret = inflateBackInit(&mut strm, 15, win.as_mut_ptr());
    assert!(ret == Z_OK);
    strm.avail_in = 2;
    strm.next_in = c"\x03".as_ptr() as *const c_uchar;
    ret = inflateBack(&mut strm, Some(pull), null_mut(), Some(push), null_mut());
    assert!(ret == Z_STREAM_END);
        /* force output error */
    strm.avail_in = 3;
    strm.next_in = b"\x63\x00\0".as_ptr() as *const c_uchar;
    let desc = &raw mut strm as *mut c_void;
    ret = inflateBack(&raw mut strm, Some(pull), null_mut(), Some(push), desc);
    assert!(ret == Z_BUF_ERROR);
        /* force mode error by mucking with state */
    ret = inflateBack(&raw mut strm, Some(pull), desc, Some(push), null_mut());
    assert!(ret == Z_STREAM_ERROR);
    ret = inflateBackEnd(&mut strm);
    assert!(ret == Z_OK);
    mem_done(&mut strm, "inflateBack bad state");

    ret = inflateBackInit(&mut strm, 15, win.as_mut_ptr());
    assert!(ret == Z_OK);
    ret = inflateBackEnd(&mut strm);
    assert!(ret == Z_OK);
    eprintln!("inflateBack built-in memory routines");
}

/* do a raw inflate of data in hexadecimal with both inflate and inflateBack */
unsafe fn r#try(hex: &str, id: &str, err: c_int) -> c_int {
    let mut ret: c_int;
    let len: c_uint;
    let size: c_uint;
    let mut r#in: Vec<c_uchar>;
    let mut out: Vec<c_uchar>;
    let mut win: Vec<c_uchar>;
    let mut prefix: String;
    let mut strm: z_stream = core::mem::zeroed();

    /* convert to hex */
    r#in = h2b(hex);
    len = r#in.len() as c_uint;

    /* allocate work areas */
    size = len << 3;
    out = vec![0; size as usize];
    win = vec![0; 32768];

    /* first with inflate */
    prefix = format!("{id}-late");
    mem_setup(&mut strm);
    strm.avail_in = 0;
    strm.next_in = null();
    ret = inflateInit2(&mut strm, if err < 0 { 47 } else { -15 });
    assert!(ret == Z_OK);
    strm.avail_in = len;
    strm.next_in = r#in.as_mut_ptr();
    loop {
        strm.avail_out = size;
        strm.next_out = out.as_mut_ptr();
        ret = inflate(&mut strm, Z_TREES);
        assert!(ret != Z_STREAM_ERROR && ret != Z_MEM_ERROR);
        if ret == Z_DATA_ERROR || ret == Z_NEED_DICT {
            break;
        }
        if strm.avail_in == 0 && strm.avail_out != 0 {
            break;
        }
    }
    if err != 0 {
        assert!(ret == Z_DATA_ERROR);
        assert!(CStr::from_ptr(strm.msg).to_str() == Ok(id));
    }
    inflateEnd(&mut strm);
    mem_done(&mut strm, &prefix);

    /* then with inflateBack */
    if err >= 0 {
        prefix = format!("{id}-back");
        mem_setup(&mut strm);
        ret = inflateBackInit(&mut strm, 15, win.as_mut_ptr());
        assert!(ret == Z_OK);
        strm.avail_in = len;
        strm.next_in = r#in.as_mut_ptr();
        ret = inflateBack(&mut strm, Some(pull), null_mut(), Some(push), null_mut());
        assert!(ret != Z_STREAM_ERROR);
        if err != 0 && ret != Z_BUF_ERROR {
            assert!(ret == Z_DATA_ERROR);
            assert!(CStr::from_ptr(strm.msg).to_str() == Ok(id));
        }
        inflateBackEnd(&mut strm);
        mem_done(&mut strm, &prefix);
    }
    ret
}

/* cover deflate data cases in both inflate() and inflateBack() */
unsafe fn cover_inflate() {
    r#try("0 0 0 0 0", "invalid stored block lengths", 1);
    r#try("3 0", "fixed", 0);
    r#try("6", "invalid block type", 1);
    r#try("1 1 0 fe ff 0", "stored", 0);
    r#try("fc 0 0", "too many length or distance symbols", 1);
    r#try("4 0 fe ff", "invalid code lengths set", 1);
    r#try("4 0 24 49 0", "invalid bit length repeat", 1);
    r#try("4 0 24 e9 ff ff", "invalid bit length repeat", 1);
    r#try("4 0 24 e9 ff 6d", "invalid code -- missing end-of-block", 1);
    r#try("4 80 49 92 24 49 92 24 71 ff ff 93 11 0",
        "invalid literal/lengths set", 1);
    r#try("4 80 49 92 24 49 92 24 f b4 ff ff c3 84", "invalid distances set", 1);
    r#try("4 c0 81 8 0 0 0 0 20 7f eb b 0 0", "invalid literal/length code", 1);
    r#try("2 7e ff ff", "invalid distance code", 1);
    if cfg!(feature = "inflate_allow_invalid_distance_toofar_arrr") {
        r#try("c c0 81 0 0 0 0 0 90 ff 6b 4 0", "invalid distance too far back", 0);
    } else {
        r#try("c c0 81 0 0 0 0 0 90 ff 6b 4 0", "invalid distance too far back", 1);
    }

    /* also trailer mismatch just in inflate() */
    r#try("1f 8b 8 0 0 0 0 0 0 0 3 0 0 0 0 1", "incorrect data check", -1);
    r#try("1f 8b 8 0 0 0 0 0 0 0 3 0 0 0 0 0 0 0 0 1",
        "incorrect length check", -1);
    r#try("5 c0 21 d 0 0 0 80 b0 fe 6d 2f 91 6c", "pull 17", 0);
    r#try("5 e0 81 91 24 cb b2 2c 49 e2 f 2e 8b 9a 47 56 9f fb fe ec d2 ff 1f",
        "long code", 0);
    r#try("ed c0 1 1 0 0 0 40 20 ff 57 1b 42 2c 4f", "length extra", 0);
    r#try("ed cf c1 b1 2c 47 10 c4 30 fa 6f 35 1d 1 82 59 3d fb be 2e 2a fc f c",
        "long distance and extra", 0);
    r#try("ed c0 81 0 0 0 0 80 a0 fd a9 17 a9 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 \
         0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 6", "window end", 0);
    inf("2 8 20 80 0 3 0", "inflate_fast TYPE return", 0, -15, 258,
        Z_STREAM_END);
    inf("63 18 5 40 c 0", "window wrap", 3, -8, 300, Z_OK);
}

/* cover remaining lines in inftrees.rs */
unsafe fn cover_trees() {
    let mut ret: c_int;
    let mut bits: c_uint;
    let mut lens: [u16; 16] = [0; 16];
    let mut work: [u16; 16] = [0; 16];
    let mut next: *mut code;
    let mut table: [code; ENOUGH_DISTS] = core::mem::zeroed();

    /* we need to call inflate_table() directly in order to manifest not-
       enough errors, since zlib insures that enough is always enough */
    bits = 0;
    while bits < 15 {
        lens[bits as usize] = (bits + 1) as u16;
        bits += 1;
    }
    lens[15] = 15;
    next = table.as_mut_ptr();
    bits = 15;
    ret = zng_inflate_table(codetype::DISTS, lens.as_mut_ptr(), 16, &mut next, &mut bits, work.as_mut_ptr());
    assert!(ret == 1);
    next = table.as_mut_ptr();
    bits = 1;
    ret = zng_inflate_table(codetype::DISTS, lens.as_mut_ptr(), 16, &mut next, &mut bits, work.as_mut_ptr());
    assert!(ret == 1);
    eprintln!("inflate_table not enough errors");
}

/* cover remaining inffast.rs decoding and window copying */
unsafe fn cover_fast() {
    inf("e5 e0 81 ad 6d cb b2 2c c9 01 1e 59 63 ae 7d ee fb 4d fd b5 35 41 68 \
         ff 7f 0f 0 0 0", "fast length extra bits", 0, -8, 258, Z_DATA_ERROR);
    inf("25 fd 81 b5 6d 59 b6 6a 49 ea af 35 6 34 eb 8c b9 f6 b9 1e ef 67 49 \
         50 fe ff ff 3f 0 0", "fast distance extra bits", 0, -8, 258,
        Z_DATA_ERROR);
    inf("3 7e 0 0 0 0 0", "fast invalid distance code", 0, -8, 258,
        Z_DATA_ERROR);
    inf("1b 7 0 0 0 0 0", "fast invalid literal/length code", 0, -8, 258,
        Z_DATA_ERROR);
    inf("d c7 1 ae eb 38 c 4 41 a0 87 72 de df fb 1f b8 36 b1 38 5d ff ff 0",
        "fast 2nd level codes and too far back", 0, -8, 258, Z_DATA_ERROR);
    inf("63 18 5 8c 10 8 0 0 0 0", "very common case", 0, -8, 259, Z_OK);
    inf("63 60 60 18 c9 0 8 18 18 18 26 c0 28 0 29 0 0 0",
        "contiguous and wrap around window", 6, -8, 259, Z_OK);
    inf("63 0 3 0 0 0 0 0", "copy direct from output", 0, -8, 259,
        Z_STREAM_END);
}

unsafe fn cover_cve_2022_37434() {
    inf("1f 8b 08 04 61 62 63 64 61 62 52 51 1f 8b 08 04 61 62 63 64 61 62 52 51 1f 8b 08 04 61 62 63 64 61 62 52 51 1f 8b 08 04 61 62 63 64 61 62 52 51", "wtf", 13, 47, 12, Z_OK);
}

fn main() {
    unsafe {
        eprintln!("{}", CStr::from_ptr(zVersion()).to_string_lossy());
        cover_support();
        cover_wrap();
        cover_back();
        cover_inflate();
        cover_trees();
        cover_fast();
        cover_cve_2022_37434();
    }
}
