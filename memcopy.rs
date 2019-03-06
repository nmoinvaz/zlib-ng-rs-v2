/* memcopy.rs -- inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(not(any(
    feature = "x86_sse2",
    all(target_arch = "arm", target_feature = "neon"),
    all(target_arch = "aarch64", target_vendor = "apple")
)))]
pub use byte_chunk::*;
use core::ffi::{c_uchar, c_uint};
#[cfg(any(
    feature = "x86_sse2",
    all(target_arch = "arm", target_feature = "neon"),
    all(target_arch = "aarch64", target_vendor = "apple")
))]
pub use inffast_chunk::*;

/* Load 64 bits from IN and place the bytes at offset BITS in the result. */
#[inline(always)]
pub unsafe fn load_64_bits(r#in: *const c_uchar, bits: c_uint) -> u64 {
    let chunk: u64 = (r#in as *const u64).read_unaligned();

    if cfg!(target_endian = "little") {
        chunk << bits
    } else {
        ZSWAP64!(chunk) << bits
    }
}

/* The registers of a wide copy, on targets that have them. */
#[cfg(any(
    feature = "x86_sse2",
    all(target_arch = "arm", target_feature = "neon"),
    all(target_arch = "aarch64", target_vendor = "apple")
))]
mod inffast_chunk {
    use core::ffi::{c_uchar, c_uint};
    use core::mem::transmute;
    use core::ptr::copy_nonoverlapping;

    pub type inffast_chunk_t = [u8; 16];
    pub const INFFAST_CHUNKSIZE: c_uint = size_of::<inffast_chunk_t>() as c_uint;

    /*
       Ask the compiler to perform a wide, unaligned load with an machine
       instruction appropriate for the inffast_chunk_t type.
     */
    #[inline(always)]
    pub unsafe fn loadchunk(s: *const c_uchar) -> inffast_chunk_t {
        (s as *const inffast_chunk_t).read_unaligned()
    }

    /*
       Ask the compiler to perform a wide, unaligned store with an machine
       instruction appropriate for the inffast_chunk_t type.
     */
    #[inline(always)]
    pub unsafe fn storechunk(d: *mut c_uchar, c: inffast_chunk_t) {
        (d as *mut inffast_chunk_t).write_unaligned(c);
    }

    /*
       Behave like memcpy, but assume that it's OK to overwrite at least
       INFFAST_CHUNKSIZE bytes of output even if the length is shorter than this,
       that the length is non-zero, and that `from` lags `out` by at least
       INFFAST_CHUNKSIZE bytes (or that they don't overlap at all or simply that
       the distance is less than the length of the copy).

       Aside from better memory bus utilisation, this means that short copies
       (INFFAST_CHUNKSIZE bytes or fewer) will fall straight through the loop
       without iteration, which will hopefully make the branch prediction more
       reliable.
     */
    #[inline]
    pub unsafe fn chunkcopy(mut out: *mut c_uchar, mut from: *const c_uchar, mut len: c_uint) -> *mut c_uchar {
        len -= 1;
        storechunk(out, loadchunk(from));
        out = out.add((len % INFFAST_CHUNKSIZE) as usize + 1);
        from = from.add((len % INFFAST_CHUNKSIZE) as usize + 1);
        len /= INFFAST_CHUNKSIZE;
        while len > 0 {
            storechunk(out, loadchunk(from));
            out = out.add(INFFAST_CHUNKSIZE as usize);
            from = from.add(INFFAST_CHUNKSIZE as usize);
            len -= 1;
        }
        out
    }

    /*
       Behave like chunkcopy, but avoid writing beyond of legal output.
     */
    #[inline]
    pub unsafe fn chunkcopysafe(mut out: *mut c_uchar, mut from: *const c_uchar, len: c_uint, safe: *mut c_uchar) -> *mut c_uchar {
        if (safe as isize).wrapping_sub(out as isize) < INFFAST_CHUNKSIZE as isize {
            if len & 8 != 0 {
                copy_nonoverlapping(from, out, 8);
                out = out.add(8);
                from = from.add(8);
            }
            if len & 4 != 0 {
                copy_nonoverlapping(from, out, 4);
                out = out.add(4);
                from = from.add(4);
            }
            if len & 2 != 0 {
                copy_nonoverlapping(from, out, 2);
                out = out.add(2);
                from = from.add(2);
            }
            if len & 1 != 0 {
                *out = *from;
                out = out.add(1);
            }
            return out;
        }
        chunkcopy(out, from, len)
    }

    /*
       Perform short copies until distance can be rewritten as being at least
       INFFAST_CHUNKSIZE.

       This assumes that it's OK to overwrite at least the first
       2*INFFAST_CHUNKSIZE bytes of output even if the copy is shorter than this.
       This assumption holds because inflate_fast() starts every iteration with at
       least 258 bytes of output space available (258 being the maximum length
       output from a single token; see inflate_fast()'s assumptions below).
     */
    #[inline]
    pub unsafe fn chunkunroll(mut out: *mut c_uchar, dist: &mut c_uint, len: &mut c_uint) -> *mut c_uchar {
        let from: *const c_uchar = out.wrapping_sub(*dist as usize);
        while *dist < *len && *dist < INFFAST_CHUNKSIZE {
            storechunk(out, loadchunk(from));
            out = out.add(*dist as usize);
            *len -= *dist;
            *dist += *dist;
        }
        out
    }

    #[inline(always)]
    unsafe fn chunkmemset_1(from: *const c_uchar) -> inffast_chunk_t {
        [*from; 16]
    }

    #[inline(always)]
    unsafe fn chunkmemset_2(from: *const c_uchar) -> inffast_chunk_t {
        let c: i16 = (from as *const i16).read_unaligned();
        transmute([c; 8])
    }

    #[inline(always)]
    unsafe fn chunkmemset_4(from: *const c_uchar) -> inffast_chunk_t {
        let c: i32 = (from as *const i32).read_unaligned();
        transmute([c; 4])
    }

    #[inline(always)]
    unsafe fn chunkmemset_8(from: *const c_uchar) -> inffast_chunk_t {
        let c: i64 = (from as *const i64).read_unaligned();
        transmute([c; 2])
    }

    #[cfg(target_feature = "neon")]
    #[inline]
    unsafe fn chunkmemset_3(mut out: *mut c_uchar, from: *const c_uchar, mut dist: c_uint, mut len: c_uint) -> *mut c_uchar {
        let chunks: [[u8; 3]; 8];
        let sz: c_uint = size_of::<[[u8; 3]; 8]>() as c_uint;
        if len < sz {
            out = chunkunroll(out, &mut dist, &mut len);
            return chunkcopy(out, out.wrapping_sub(dist as usize), len);
        }

        /* Load 3 bytes 'a,b,c' from FROM and repeat them 8 times. */
        chunks = [*(from as *const [u8; 3]); 8];

        let mut rem: c_uint = len % sz;
        len -= rem;
        while len != 0 {
            /* Store "a,b,c, ..., a,b,c". */
            *(out as *mut [[u8; 3]; 8]) = chunks;
            out = out.add(sz as usize);
            len -= sz;
        }

        if rem == 0 {
            return out;
        }

        /* Last, deal with the case when LEN is not a multiple of SZ. */
        out = chunkunroll(out, &mut dist, &mut rem);
        chunkcopy(out, out.wrapping_sub(dist as usize), rem)
    }

    #[cfg(target_arch = "aarch64")]
    #[inline]
    unsafe fn chunkmemset_6(mut out: *mut c_uchar, from: *const c_uchar, mut dist: c_uint, mut len: c_uint) -> *mut c_uchar {
        let chunks: [[u8; 6]; 8];
        let sz: c_uint = size_of::<[[u8; 6]; 8]>() as c_uint;
        if len < sz {
            out = chunkunroll(out, &mut dist, &mut len);
            return chunkcopy(out, out.wrapping_sub(dist as usize), len);
        }

        /* Load 6 bytes 'ab,cd,ef' from FROM and repeat them 8 times. */
        chunks = [*(from as *const [u8; 6]); 8];

        let mut rem: c_uint = len % sz;
        len -= rem;
        while len != 0 {
            /* Store "ab,cd,ef, ..., ab,cd,ef". */
            *(out as *mut [[u8; 6]; 8]) = chunks;
            out = out.add(sz as usize);
            len -= sz;
        }

        if rem != 0 {
            return out;
        }

        /* Last, deal with the case when LEN is not a multiple of SZ. */
        out = chunkunroll(out, &mut dist, &mut rem);
        chunkcopy(out, out.wrapping_sub(dist as usize), rem)
    }

    /* Copy DIST bytes from OUT - DIST into OUT + DIST * k, for 0 <= k < LEN/DIST. Return OUT + LEN. */
    #[inline]
    pub unsafe fn chunkmemset(mut out: *mut c_uchar, mut dist: c_uint, mut len: c_uint) -> *mut c_uchar {
        Assert!(len >= size_of::<u64>() as c_uint, c"chunkmemset should be called on larger chunks");
        Assert!(dist > 0, c"cannot have a distance 0");

        let mut from: *const c_uchar = out.wrapping_sub(dist as usize);
        let chunk: inffast_chunk_t;
        let sz: c_uint = size_of::<inffast_chunk_t>() as c_uint;
        if len < sz {
            loop {
                *out = *from;
                out = out.add(1);
                from = from.add(1);
                len -= 1;
                if len == 0 {
                    break;
                }
            }
            return out;
        }

        match dist {
            1 => {
                chunk = chunkmemset_1(from);
            }
            2 => {
                chunk = chunkmemset_2(from);
            }
            #[cfg(target_feature = "neon")]
            3 => return chunkmemset_3(out, from, dist, len),
            4 => {
                chunk = chunkmemset_4(from);
            }
            #[cfg(target_arch = "aarch64")]
            6 => return chunkmemset_6(out, from, dist, len),
            8 => {
                chunk = chunkmemset_8(from);
            }
            16 => {
                chunk = loadchunk(from);
            }
            _ => {
                out = chunkunroll(out, &mut dist, &mut len);
                return chunkcopy(out, out.wrapping_sub(dist as usize), len);
            }
        }

        let rem: c_uint = len % sz;
        len -= rem;
        while len != 0 {
            storechunk(out, chunk);
            out = out.add(sz as usize);
            len -= sz;
        }

        /* Last, deal with the case when LEN is not a multiple of SZ. */
        if rem != 0 {
            copy_nonoverlapping(chunk.as_ptr(), out, rem as usize);
        }
        out = out.add(rem as usize);
        out
    }

    #[inline]
    pub unsafe fn chunkmemsetsafe(mut out: *mut c_uchar, dist: c_uint, mut len: c_uint, left: c_uint) -> *mut c_uchar {
        if left < 3 * INFFAST_CHUNKSIZE {
            while len > 0 {
                *out = *out.wrapping_sub(dist as usize);
                out = out.add(1);
                len -= 1;
            }
            return out;
        }

        chunkmemset(out, dist, len)
    }
}

/* The copies for all other targets. */
#[cfg(not(any(
    feature = "x86_sse2",
    all(target_arch = "arm", target_feature = "neon"),
    all(target_arch = "aarch64", target_vendor = "apple")
)))]
mod byte_chunk {
    use core::ffi::{c_int, c_uchar, c_uint};
    use core::ptr::write_bytes;

    const SZ: c_uint = size_of::<u64>() as c_uint;

    #[inline(always)]
    unsafe fn copy_1_bytes(out: *mut c_uchar, from: *const c_uchar) -> *mut c_uchar {
        *out = *from;
        out.add(1)
    }

    #[inline(always)]
    unsafe fn copy_2_bytes(out: *mut c_uchar, from: *const c_uchar) -> *mut c_uchar {
        let chunk: u16 = (from as *const u16).read_unaligned();
        (out as *mut u16).write_unaligned(chunk);
        out.add(size_of::<u16>())
    }

    #[inline(always)]
    unsafe fn copy_3_bytes(mut out: *mut c_uchar, from: *const c_uchar) -> *mut c_uchar {
        out = copy_1_bytes(out, from);
        copy_2_bytes(out, from.add(1))
    }

    #[inline(always)]
    unsafe fn copy_4_bytes(out: *mut c_uchar, from: *const c_uchar) -> *mut c_uchar {
        let chunk: u32 = (from as *const u32).read_unaligned();
        (out as *mut u32).write_unaligned(chunk);
        out.add(size_of::<u32>())
    }

    #[inline(always)]
    unsafe fn copy_5_bytes(mut out: *mut c_uchar, from: *const c_uchar) -> *mut c_uchar {
        out = copy_1_bytes(out, from);
        copy_4_bytes(out, from.add(1))
    }

    #[inline(always)]
    unsafe fn copy_6_bytes(mut out: *mut c_uchar, from: *const c_uchar) -> *mut c_uchar {
        out = copy_2_bytes(out, from);
        copy_4_bytes(out, from.add(2))
    }

    #[inline(always)]
    unsafe fn copy_7_bytes(mut out: *mut c_uchar, from: *const c_uchar) -> *mut c_uchar {
        out = copy_3_bytes(out, from);
        copy_4_bytes(out, from.add(3))
    }

    #[inline(always)]
    unsafe fn copy_8_bytes(out: *mut c_uchar, from: *const c_uchar) -> *mut c_uchar {
        let chunk: u64 = (from as *const u64).read_unaligned();
        (out as *mut u64).write_unaligned(chunk);
        out.add(size_of::<u64>())
    }

    /* Copy LEN bytes (7 or fewer) from FROM into OUT. Return OUT + LEN. */
    #[inline]
    pub unsafe fn copy_bytes(out: *mut c_uchar, from: *const c_uchar, len: c_uint) -> *mut c_uchar {
        Assert!(len < 8, c"copy_bytes should be called with less than 8 bytes");

        #[cfg(not(feature = "unaligned_ok"))]
        {
            let (mut out, mut from, mut len) = (out, from, len);
            while len != 0 {
                len -= 1;
                *out = *from;
                out = out.add(1);
                from = from.add(1);
            }
            out
        }
        #[cfg(feature = "unaligned_ok")]
        {
            match len {
                7 => return copy_7_bytes(out, from),
                6 => return copy_6_bytes(out, from),
                5 => return copy_5_bytes(out, from),
                4 => return copy_4_bytes(out, from),
                3 => return copy_3_bytes(out, from),
                2 => return copy_2_bytes(out, from),
                1 => return copy_1_bytes(out, from),
                0 => return out,
                _ => {
                    Assert!(false, c"should not happen");
                }
            }

            out
        }
    }

    /* Copy LEN bytes (7 or fewer) from FROM into OUT. Return OUT + LEN. */
    #[inline]
    pub unsafe fn set_bytes(mut out: *mut c_uchar, from: *const c_uchar, dist: c_uint, len: c_uint) -> *mut c_uchar {
        Assert!(len < 8, c"set_bytes should be called with less than 8 bytes");

        #[cfg(not(feature = "unaligned_ok"))]
        {
            let (mut from, mut len) = (from, len);
            while len != 0 {
                len -= 1;
                *out = *from;
                out = out.add(1);
                from = from.add(1);
            }
            out
        }
        #[cfg(feature = "unaligned_ok")]
        {
            if dist >= len {
                return copy_bytes(out, from, len);
            }

            match dist {
                6 => {
                    Assert!(len == 7, c"len should be exactly 7");
                    out = copy_6_bytes(out, from);
                    return copy_1_bytes(out, from);
                }
                5 => {
                    Assert!(len == 6 || len == 7, c"len should be either 6 or 7");
                    out = copy_5_bytes(out, from);
                    return copy_bytes(out, from, len - 5);
                }
                4 => {
                    Assert!(len == 5 || len == 6 || len == 7, c"len should be either 5, 6, or 7");
                    out = copy_4_bytes(out, from);
                    return copy_bytes(out, from, len - 4);
                }
                3 => {
                    Assert!(4 <= len && len <= 7, c"len should be between 4 and 7");
                    out = copy_3_bytes(out, from);
                    match len {
                        7 => return copy_4_bytes(out, from),
                        6 => return copy_3_bytes(out, from),
                        5 => return copy_2_bytes(out, from),
                        4 => return copy_1_bytes(out, from),
                        _ => {
                            Assert!(false, c"should not happen");
                        }
                    }
                }
                2 => {
                    Assert!(3 <= len && len <= 7, c"len should be between 3 and 7");
                    out = copy_2_bytes(out, from);
                    match len {
                        7 => {
                            out = copy_4_bytes(out, from);
                            out = copy_1_bytes(out, from);
                            return out;
                        }
                        6 => {
                            out = copy_4_bytes(out, from);
                            return out;
                        }
                        5 => {
                            out = copy_2_bytes(out, from);
                            out = copy_1_bytes(out, from);
                            return out;
                        }
                        4 => {
                            out = copy_2_bytes(out, from);
                            return out;
                        }
                        3 => {
                            out = copy_1_bytes(out, from);
                            return out;
                        }
                        _ => {
                            Assert!(false, c"should not happen");
                        }
                    }
                }
                1 => {
                    Assert!(2 <= len && len <= 7, c"len should be between 2 and 7");
                    let c: c_uchar = *from;
                    match len {
                        7 => {
                            write_bytes(out, c, 7);
                            return out.add(7);
                        }
                        6 => {
                            write_bytes(out, c, 6);
                            return out.add(6);
                        }
                        5 => {
                            write_bytes(out, c, 5);
                            return out.add(5);
                        }
                        4 => {
                            write_bytes(out, c, 4);
                            return out.add(4);
                        }
                        3 => {
                            write_bytes(out, c, 3);
                            return out.add(3);
                        }
                        2 => {
                            write_bytes(out, c, 2);
                            return out.add(2);
                        }
                        _ => {
                            Assert!(false, c"should not happen");
                        }
                    }
                }
                _ => {}
            }
            out
        }
    }

    /* Byte by byte semantics: copy LEN bytes from OUT + DIST and write them to OUT. Return OUT + LEN. */
    #[inline]
    pub unsafe fn chunk_memcpy(mut out: *mut c_uchar, mut from: *const c_uchar, mut len: c_uint) -> *mut c_uchar {
        Assert!(len >= SZ, c"chunk_memcpy should be called on larger chunks");

        /* Copy a few bytes to make sure the loop below has a multiple of SZ bytes to be copied. */
        copy_8_bytes(out, from);

        let rem: c_uint = len % SZ;
        len /= SZ;
        out = out.add(rem as usize);
        from = from.add(rem as usize);

        let by8: c_uint = len % SZ;
        len -= by8;
        for _ in 0..by8 {
            out = copy_8_bytes(out, from);
            from = from.add(SZ as usize);
        }

        while len != 0 {
            for _ in 0..8 {
                out = copy_8_bytes(out, from);
                from = from.add(SZ as usize);
            }

            len -= 8;
        }

        out
    }

    /* Memset LEN bytes in OUT with the value at OUT - 1. Return OUT + LEN. */
    #[inline]
    pub unsafe fn byte_memset(mut out: *mut c_uchar, mut len: c_uint) -> *mut c_uchar {
        Assert!(len >= SZ, c"byte_memset should be called on larger chunks");

        let c: c_uchar = *out.sub(1);

        /* First, deal with the case when LEN is not a multiple of SZ. */
        write_bytes(out, c, SZ as usize);
        let rem: c_uint = len % SZ;
        len /= SZ;
        out = out.add(rem as usize);

        let by8: c_uint = len % 8;
        len -= by8;
        for _ in 0..by8 {
            write_bytes(out, c, SZ as usize);
            out = out.add(SZ as usize);
        }

        while len != 0 {
            /* When SZ is a constant, the compiler replaces write_bytes with an
               inline version that does not incur a function call overhead. */
            for _ in 0..8 {
                write_bytes(out, c, SZ as usize);
                out = out.add(SZ as usize);
            }
            len -= 8;
        }

        out
    }

    /* Copy DIST bytes from OUT - DIST into OUT + DIST * k, for 0 <= k < LEN/DIST. Return OUT + LEN. */
    #[inline]
    pub unsafe fn chunk_memset(mut out: *mut c_uchar, from: *const c_uchar, mut dist: c_uint, mut len: c_uint) -> *mut c_uchar {
        if dist >= len {
            return chunk_memcpy(out, from, len);
        }
        Assert!(len >= SZ, c"chunk_memset should be called on larger chunks");

        /* Double up the size of the memset pattern until reaching the largest pattern of size less than SZ. */
        while dist < len && dist < SZ {
            copy_8_bytes(out, from);

            out = out.add(dist as usize);
            len -= dist;
            dist += dist;

            /* Make sure the next memcpy has at least SZ bytes to be copied.  */
            if len < SZ {
                /* Finish up byte by byte when there are not enough bytes left. */
                return set_bytes(out, from, dist, len);
            }
        }

        chunk_memcpy(out, from, len)
    }

    /* Byte by byte semantics: copy LEN bytes from FROM and write them to OUT. Return OUT + LEN. */
    #[inline]
    pub unsafe fn chunk_copy(out: *mut c_uchar, from: *const c_uchar, dist: c_int, len: c_uint) -> *mut c_uchar {
        if len < SZ {
            if dist > 0 {
                return set_bytes(out, from, dist as c_uint, len);
            }

            return copy_bytes(out, from, len);
        }

        if dist == 1 {
            return byte_memset(out, len);
        }

        if dist > 0 {
            return chunk_memset(out, from, dist as c_uint, len);
        }

        chunk_memcpy(out, from, len)
    }
}
