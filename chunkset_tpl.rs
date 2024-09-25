/* chunkset_tpl.rs -- inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

macro_rules! chunkcopy_tpl {
    ($(#[$target:meta])* $CHUNKCOPY:ident) => {
        /* Behave like memcpy, but assume that it's OK to overwrite at least
           chunk_t bytes of output even if the length is shorter than this,
           that the length is non-zero, and that `from` lags `out` by at least
           sizeof chunk_t bytes (or that they don't overlap at all or simply that
           the distance is less than the length of the copy).

           Aside from better memory bus utilisation, this means that short copies
           (chunk_t bytes or fewer) will fall straight through the loop
           without iteration, which will hopefully make the branch prediction more
           reliable. */
        #[inline]
        $(#[$target])*
        unsafe fn $CHUNKCOPY(mut out: *mut u8, mut from: *const u8, mut len: c_uint) -> *mut u8 {
            Assert!(len > 0, c"chunkcopy should never have a length 0");
            let mut chunk: chunk_t = core::mem::zeroed();
            let align: i32 = ((len as usize - 1) % size_of::<chunk_t>() + 1) as i32;
            loadchunk(from, &mut chunk);
            storechunk(out, &mut chunk);
            out = out.add(align as usize);
            from = from.add(align as usize);
            len -= align as c_uint;
            while len > 0 {
                loadchunk(from, &mut chunk);
                storechunk(out, &mut chunk);
                out = out.add(size_of::<chunk_t>());
                from = from.add(size_of::<chunk_t>());
                len -= size_of::<chunk_t>() as c_uint;
            }
            out
        }
    };
}
pub(crate) use chunkcopy_tpl;

macro_rules! chunkunroll_tpl {
    ($(#[$target:meta])* $CHUNKUNROLL:ident) => {
        /* Perform short copies until distance can be rewritten as being at least
           sizeof chunk_t.

           This assumes that it's OK to overwrite at least the first
           2*sizeof(chunk_t) bytes of output even if the copy is shorter than this.
           This assumption holds because inflate_fast() starts every iteration with at
           least 258 bytes of output space available (258 being the maximum length
           output from a single token; see inflate_fast()'s assumptions below). */
        #[inline]
        $(#[$target])*
        unsafe fn $CHUNKUNROLL(mut out: *mut u8, dist: &mut c_uint, len: &mut c_uint) -> *mut u8 {
            let from: *const c_uchar = out.wrapping_sub(*dist as usize);
            let mut chunk: chunk_t = core::mem::zeroed();
            while *dist < *len && (*dist as usize) < size_of::<chunk_t>() {
                loadchunk(from, &mut chunk);
                storechunk(out, &mut chunk);
                out = out.add(*dist as usize);
                *len -= *dist;
                *dist += *dist;
            }
            out
        }
    };
}
pub(crate) use chunkunroll_tpl;

macro_rules! get_chunk_mag_tpl {
    () => {
        /* Loads a magazine to feed into memory of the pattern */
        #[inline]
        unsafe fn GET_CHUNK_MAG(buf: *mut u8, chunk_rem: &mut u32, dist: u32) -> chunk_t {
            /* This code takes string of length dist from "from" and repeats
             * it for as many times as can fit in a chunk_t (vector register) */
            let mut cpy_dist: u64;
            let mut bytes_remaining: u64 = size_of::<chunk_t>() as u64;
            let mut chunk_load: chunk_t = core::mem::zeroed();
            let mut cur_chunk: *mut u8 = &raw mut chunk_load as *mut u8;
            while bytes_remaining != 0 {
                cpy_dist = MIN!(dist as u64, bytes_remaining);
                copy_nonoverlapping(buf, cur_chunk, cpy_dist as usize);
                bytes_remaining -= cpy_dist;
                cur_chunk = cur_chunk.add(cpy_dist as usize);
                /* This allows us to bypass an expensive integer division since we're effectively
                 * counting in this loop, anyway */
                *chunk_rem = cpy_dist as u32;
            }

            chunk_load
        }
    };
}
pub(crate) use get_chunk_mag_tpl;

macro_rules! halfchunkcopy_tpl {
    ($(#[$target:meta])* $HALFCHUNKCOPY:ident) => {
        #[inline]
        $(#[$target])*
        unsafe fn $HALFCHUNKCOPY(mut out: *mut u8, mut from: *const u8, mut len: c_uint) -> *mut u8 {
            let mut chunk: halfchunk_t = core::mem::zeroed();
            let align: i32 = ((len as usize - 1) % size_of::<halfchunk_t>() + 1) as i32;
            loadhalfchunk(from, &mut chunk);
            storehalfchunk(out, &mut chunk);
            out = out.add(align as usize);
            from = from.add(align as usize);
            len -= align as c_uint;
            while len > 0 {
                loadhalfchunk(from, &mut chunk);
                storehalfchunk(out, &mut chunk);
                out = out.add(size_of::<halfchunk_t>());
                from = from.add(size_of::<halfchunk_t>());
                len -= size_of::<halfchunk_t>() as c_uint;
            }
            out
        }
    };
}
#[allow(unused_imports)]
pub(crate) use halfchunkcopy_tpl;

/* The last argument is only for chunks that have a half chunk type. */
macro_rules! chunkset_tpl {
    ($HAVE_MASKED_READWRITE:tt, $(#[$target:meta])* $CHUNKSIZE:ident, $CHUNKCOPY:ident, $CHUNKMEMSET:ident, $CHUNKMEMSET_SAFE:ident,
     [$($dist:literal => $chunkmemset:ident),*] $(, $HALFCHUNKCOPY:ident)?) => {
        /* Returns the chunk size */
        $(#[$target])*
        pub unsafe fn $CHUNKSIZE() -> u32 {
            size_of::<chunk_t>() as u32
        }

        /* Copy DIST bytes from OUT - DIST into OUT + DIST * k, for 0 <= k < LEN/DIST.
           Return OUT + LEN. */
        #[inline]
        $(#[$target])*
        #[allow(unused_labels)]
        unsafe fn $CHUNKMEMSET(mut out: *mut u8, from: *mut u8, mut len: c_uint) -> *mut u8 {
            /* Debug performance related issues when len < sizeof(uint64_t):
               Assert!(len >= size_of::<u64>() as c_uint, c"chunkmemset should be called on larger chunks"); */
            Assert!(from != out, c"chunkmemset cannot have a distance 0");

            let mut chunk_load: chunk_t = core::mem::zeroed();
            let mut chunk_mod: u32 = 0;
            let adv_amount: u32;
            let sdist: i64 = (out as isize).wrapping_sub(from as isize) as i64;
            let dist: u64 = sdist.unsigned_abs();

            /* We are supporting the case for when we are reading bytes from ahead in the buffer.
             * We now have to handle this, though it wasn't _quite_ clear if this rare circumstance
             * always needed to be handled here or if we're just now seeing it because we are
             * dispatching to this function, more */
            if sdist < 0 && dist < len as u64 {
                if cfg!($HAVE_MASKED_READWRITE) {
                    /* We can still handle this case if we can mitigate over writing _and_ we
                     * fit the entirety of the copy length with one load */
                    if len as usize <= size_of::<chunk_t>() {
                        /* Tempting to add a goto to the block below but hopefully most compilers
                         * collapse these identical code segments as one label to jump to */
                        return $CHUNKCOPY(out, from, len);
                    }
                }
                /* Here the memmove semantics match perfectly, as when this happens we are
                 * effectively sliding down the contents of memory by dist bytes */
                core::ptr::copy(from, out, len as usize);
                return out.add(len as usize);
            }

            if dist == 1 {
                out.write_bytes(*from, len as usize);
                return out.add(len as usize);
            } else if dist >= size_of::<chunk_t>() as u64 {
                return $CHUNKCOPY(out, from, len);
            }

            'rem_bytes: {
                $(
                    /* Only AVX2+ as there's 128 bit vectors and 256 bit. We allow for shorter vector
                     * lengths because they serve to allow more cases to fall into chunkcopy, as the
                     * distance of the shorter length is still deemed a safe distance. We rewrite this
                     * here rather than calling the ssse3 variant directly now because doing so required
                     * dispatching to another function and broke inlining for this function entirely. We
                     * also can merge an assert and some remainder peeling behavior into the same code blocks,
                     * making the code a little smaller.  */
                    if len as usize <= size_of::<halfchunk_t>() {
                        if dist >= size_of::<halfchunk_t>() as u64 {
                            return $HALFCHUNKCOPY(out, from, len);
                        }

                        if (dist % 2) != 0 || dist == 6 {
                            let mut halfchunk_load: halfchunk_t = GET_HALFCHUNK_MAG(from, &mut chunk_mod, dist as c_uint);

                            if len as usize == size_of::<halfchunk_t>() {
                                storehalfchunk(out, &mut halfchunk_load);
                                len -= size_of::<halfchunk_t>() as c_uint;
                                out = out.add(size_of::<halfchunk_t>());
                            }

                            chunk_load = halfchunk2whole(&mut halfchunk_load);
                            break 'rem_bytes;
                        }
                    }
                )?

                match dist {
                    $($dist => $chunkmemset(from, &mut chunk_load),)*
                    _ => chunk_load = GET_CHUNK_MAG(from, &mut chunk_mod, dist as c_uint),
                }

                adv_amount = size_of::<chunk_t>() as u32 - chunk_mod;

                while len as usize >= 2 * size_of::<chunk_t>() {
                    storechunk(out, &mut chunk_load);
                    storechunk(out.add(adv_amount as usize), &mut chunk_load);
                    out = out.add(2 * adv_amount as usize);
                    len -= 2 * adv_amount;
                }

                /* If we don't have a "dist" length that divides evenly into a vector
                 * register, we can write the whole vector register but we need only
                 * advance by the amount of the whole string that fits in our chunk_t.
                 * If we do divide evenly into the vector length, adv_amount = chunk_t size*/
                while len as usize >= size_of::<chunk_t>() {
                    storechunk(out, &mut chunk_load);
                    len -= adv_amount;
                    out = out.add(adv_amount as usize);
                }
            }

            if len != 0 {
                #[cfg(not($HAVE_MASKED_READWRITE))]
                copy_nonoverlapping(&raw const chunk_load as *const u8, out, len as usize);
                #[cfg($HAVE_MASKED_READWRITE)]
                storechunk_mask(out, gen_mask(len), &mut chunk_load);
                out = out.add(len as usize);
            }

            out
        }

        $(#[$target])*
        pub unsafe fn $CHUNKMEMSET_SAFE(mut out: *mut u8, mut from: *mut u8, mut len: c_uint, left: c_uint) -> *mut u8 {
            const align_mask: u32 = if !UNALIGNED_OK { 7 } else { 3 };
            let mut left: c_uint = left;

            len = MIN!(len, left);

            if !UNALIGNED64_OK {
                while out as usize & align_mask as usize != 0 && len > 0 {
                    *out = *from;
                    out = out.add(1);
                    from = from.add(1);
                    len -= 1;
                    left -= 1;
                }
            }
            #[cfg(not($HAVE_MASKED_READWRITE))]
            if UNLIKELY((left as usize) < size_of::<chunk_t>()) {
                while len > 0 {
                    *out = *from;
                    out = out.add(1);
                    from = from.add(1);
                    len -= 1;
                }

                return out;
            }

            if len != 0 {
                out = $CHUNKMEMSET(out, from, len);
            }

            out
        }

        #[inline]
        $(#[$target])*
        #[allow(unused_mut)]
        unsafe fn CHUNKCOPY_SAFE(mut out: *mut u8, mut from: *mut u8, mut len: u64, safe: *mut u8) -> *mut u8 {
            if out == from {
                return out.wrapping_add(len as usize);
            }

            let safelen: u64 = (safe as isize).wrapping_sub(out as isize) as u64;
            len = MIN!(len, safelen);

            #[cfg(not($HAVE_MASKED_READWRITE))]
            {
                let from_dist: u64 = (safe as isize).wrapping_sub(from as isize).unsigned_abs() as u64;
                if UNLIKELY(from_dist < size_of::<chunk_t>() as u64 || safelen < size_of::<chunk_t>() as u64) {
                    while len != 0 {
                        len -= 1;
                        *out = *from;
                        out = out.add(1);
                        from = from.add(1);
                    }

                    return out;
                }
            }

            $CHUNKMEMSET(out, from, len as c_uint)
        }
    };
}
pub(crate) use chunkset_tpl;
