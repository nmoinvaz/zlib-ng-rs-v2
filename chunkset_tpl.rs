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

           Aside from better memory bus utilization, this means that short copies
           (chunk_t bytes or fewer) will fall straight through the loop
           without iteration, which will hopefully make the branch prediction more
           reliable. */
        #[inline]
        $(#[$target])*
        unsafe fn $CHUNKCOPY(mut out: *mut u8, mut from: *const u8, mut len: usize) -> *mut u8 {
            Assert!(len > 0, c"chunkcopy should never have a length 0");
            let mut chunk: chunk_t = core::mem::zeroed();
            let align: usize = (len - 1) % size_of::<chunk_t>() + 1;
            loadchunk(from, &mut chunk);
            storechunk(out, &mut chunk);
            out = out.add(align);
            from = from.add(align);
            len -= align;
            while len > 0 {
                loadchunk(from, &mut chunk);
                storechunk(out, &mut chunk);
                out = out.add(size_of::<chunk_t>());
                from = from.add(size_of::<chunk_t>());
                len -= size_of::<chunk_t>();
            }
            out
        }
    };
}
pub(crate) use chunkcopy_tpl;

macro_rules! doublechunkcopy_tpl {
    ($(#[$target:meta])* $DOUBLECHUNKCOPY:ident) => {
        /* Behave like CHUNKCOPY, but copy two chunks at a time with the loads issued
           ahead of the stores so they can pair into wider memory operations. Requires
           that `from` lags `out` by at least 2*sizeof(chunk_t) bytes, or that the
           regions don't overlap at all. May write up to 2*sizeof(chunk_t) bytes. */
        #[inline]
        $(#[$target])*
        unsafe fn $DOUBLECHUNKCOPY(mut out: *mut u8, mut from: *const u8, mut len: usize) -> *mut u8 {
            Assert!(len > 0, c"chunkcopy should never have a length 0");
            let (mut chunk0, mut chunk1): (chunk_t, chunk_t) = (core::mem::zeroed(), core::mem::zeroed());
            let align: usize = (len - 1) % (2 * size_of::<chunk_t>()) + 1;
            loadchunk(from, &mut chunk0);
            loadchunk(from.add(size_of::<chunk_t>()), &mut chunk1);
            storechunk(out, &mut chunk0);
            storechunk(out.add(size_of::<chunk_t>()), &mut chunk1);
            out = out.add(align);
            from = from.add(align);
            len -= align;
            while len > 0 {
                loadchunk(from, &mut chunk0);
                loadchunk(from.add(size_of::<chunk_t>()), &mut chunk1);
                storechunk(out, &mut chunk0);
                storechunk(out.add(size_of::<chunk_t>()), &mut chunk1);
                out = out.add(2 * size_of::<chunk_t>());
                from = from.add(2 * size_of::<chunk_t>());
                len -= 2 * size_of::<chunk_t>();
            }
            out
        }
    };
}
#[allow(unused_imports)]
pub(crate) use doublechunkcopy_tpl;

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
        unsafe fn GET_CHUNK_MAG(buf: *mut u8, chunk_rem: &mut usize, dist: usize) -> chunk_t {
            /* This code takes string of length dist from "from" and repeats
             * it for as many times as can fit in a chunk_t (vector register) */
            let mut cpy_dist: usize;
            let mut bytes_remaining: usize = size_of::<chunk_t>();
            let mut chunk_load: chunk_t = core::mem::zeroed();
            let mut cur_chunk: *mut u8 = &raw mut chunk_load as *mut u8;
            while bytes_remaining != 0 {
                cpy_dist = MIN!(dist, bytes_remaining);
                copy_nonoverlapping(buf, cur_chunk, cpy_dist);
                bytes_remaining -= cpy_dist;
                cur_chunk = cur_chunk.add(cpy_dist);
                /* This allows us to bypass an expensive integer division since we're effectively
                 * counting in this loop, anyway */
                *chunk_rem = cpy_dist;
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
        unsafe fn $HALFCHUNKCOPY(mut out: *mut u8, mut from: *const u8, mut len: usize) -> *mut u8 {
            Assert!(len > 0, c"halfchunkcopy should never have a length 0");
            let mut chunk: halfchunk_t = core::mem::zeroed();
            let align: usize = (len - 1) % size_of::<halfchunk_t>() + 1;
            loadhalfchunk(from, &mut chunk);
            storehalfchunk(out, &mut chunk);
            out = out.add(align);
            from = from.add(align);
            len -= align;
            while len > 0 {
                loadhalfchunk(from, &mut chunk);
                storehalfchunk(out, &mut chunk);
                out = out.add(size_of::<halfchunk_t>());
                from = from.add(size_of::<halfchunk_t>());
                len -= size_of::<halfchunk_t>();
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
        #[inline]
        $(#[$target])*
        unsafe fn $CHUNKSIZE() -> usize {
            size_of::<chunk_t>()
        }

        /* Copy DIST bytes from OUT - DIST into OUT + DIST * k, for 0 <= k < LEN/DIST.
           Return OUT + LEN. */
        #[inline]
        $(#[$target])*
        #[allow(unused_labels)]
        unsafe fn $CHUNKMEMSET(mut out: *mut u8, from: *mut u8, mut len: usize) -> *mut u8 {
            /* Debug performance related issues when len < sizeof(uint64_t):
               Assert!(len >= size_of::<u64>() as c_uint, c"chunkmemset should be called on larger chunks"); */
            Assert!(from != out, c"chunkmemset cannot have a distance 0");

            let mut chunk_load: chunk_t = core::mem::zeroed();
            let mut chunk_mod: usize = 0;
            let adv_amount: usize;
            let dist: usize = ABS!((out as isize).wrapping_sub(from as isize)) as usize;

            /* We are supporting the case for when we are reading bytes from ahead in the buffer.
             * We now have to handle this, though it wasn't _quite_ clear if this rare circumstance
             * always needed to be handled here or if we're just now seeing it because we are
             * dispatching to this function, more */
            if out < from && dist < len {
                #[cfg($HAVE_MASKED_READWRITE)]
                if len <= size_of::<chunk_t>() {
                    loadchunk_masked(from, &mut chunk_load, len);
                    storechunk_masked(out, &mut chunk_load, len);
                    return out.add(len);
                }
                /* Here the memmove semantics match perfectly, as when this happens we are
                 * effectively sliding down the contents of memory by dist bytes */
                core::ptr::copy(from, out, len);
                return out.add(len);
            }

            const HAVE_CHUNKMEMSET_1: bool = false $(|| $dist == 1)*;
            if !HAVE_CHUNKMEMSET_1 && dist == 1 {
                out.write_bytes(*from, len);
                return out.add(len);
            }

            /* A distance equal to sizeof(chunk_t) falls through to the broadcast path below instead
             * of going to CHUNKCOPY. CHUNKCOPY would read its source one chunk behind the store it
             * just issued, so every iteration waits on store to load forwarding. */
            if dist >= len || dist > size_of::<chunk_t>() {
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
                    if dist > 1 && len <= size_of::<halfchunk_t>() {
                        if dist >= size_of::<halfchunk_t>() {
                            return $HALFCHUNKCOPY(out, from, len);
                        }

                        if (dist % 2) != 0 || dist == 6 {
                            /* The permute tables only cover distances below the half chunk width */
                            Assert!(dist < size_of::<halfchunk_t>(), c"half chunk magazine distance out of range");
                            let mut halfchunk_load: halfchunk_t = GET_HALFCHUNK_MAG(from, &mut chunk_mod, dist);

                            if len == size_of::<halfchunk_t>() {
                                storehalfchunk(out, &mut halfchunk_load);
                                len -= size_of::<halfchunk_t>();
                                out = out.add(size_of::<halfchunk_t>());
                            }

                            chunk_load = halfchunk2whole(&mut halfchunk_load);
                            break 'rem_bytes;
                        }
                    }
                )?

                /* Broadcast + chunk store beats memset on NEON/AVX2/AVX-512 */
                match dist {
                    $($dist => $chunkmemset(from, &mut chunk_load),)*
                    /* A period of exactly one chunk needs no replication, so a plain load fills the magazine */
                    _ if dist == size_of::<chunk_t>() => loadchunk(from, &mut chunk_load),
                    _ => {
                        /* The permute tables only cover distances below the chunk width */
                        Assert!(dist < size_of::<chunk_t>(), c"chunk magazine distance out of range");
                        chunk_load = GET_CHUNK_MAG(from, &mut chunk_mod, dist);
                    }
                }

                if len <= size_of::<chunk_t>() {
                    #[cfg($HAVE_MASKED_READWRITE)]
                    storechunk_masked(out, &mut chunk_load, len);
                    #[cfg(not($HAVE_MASKED_READWRITE))]
                    storechunk(out, &mut chunk_load);
                    return out.add(len);
                }

                adv_amount = size_of::<chunk_t>() - chunk_mod;

                while len >= 2 * size_of::<chunk_t>() {
                    storechunk(out, &mut chunk_load);
                    storechunk(out.add(adv_amount), &mut chunk_load);
                    out = out.add(2 * adv_amount);
                    len -= 2 * adv_amount;
                }

                /* If we don't have a "dist" length that divides evenly into a vector
                 * register, we can write the whole vector register but we need only
                 * advance by the amount of the whole string that fits in our chunk_t.
                 * If we do divide evenly into the vector length, adv_amount = chunk_t size*/
                while len >= size_of::<chunk_t>() {
                    storechunk(out, &mut chunk_load);
                    len -= adv_amount;
                    out = out.add(adv_amount);
                }
            }

            if len != 0 {
                #[cfg($HAVE_MASKED_READWRITE)]
                {
                    storechunk_masked(out, &mut chunk_load, len);
                    out = out.add(len);
                }
                #[cfg(not($HAVE_MASKED_READWRITE))]
                {
                    let chunk_p: *const u8 = &raw const chunk_load as *const u8;
                    /* Two overlapping copies cover every length in a size class */
                    if len >= 16 {
                        copy_nonoverlapping(chunk_p, out, 16);
                        copy_nonoverlapping(chunk_p.add(len - 16), out.add(len - 16), 16);
                    } else if len >= 8 {
                        copy_nonoverlapping(chunk_p, out, 8);
                        copy_nonoverlapping(chunk_p.add(len - 8), out.add(len - 8), 8);
                    } else if len >= 4 {
                        copy_nonoverlapping(chunk_p, out, 4);
                        copy_nonoverlapping(chunk_p.add(len - 4), out.add(len - 4), 4);
                    } else if len >= 2 {
                        copy_nonoverlapping(chunk_p, out, 2);
                        copy_nonoverlapping(chunk_p.add(len - 2), out.add(len - 2), 2);
                    } else {
                        *out = *chunk_p;
                    }
                    out = out.add(len);
                }
            }

            out
        }

        $(#[$target])*
        pub unsafe fn $CHUNKMEMSET_SAFE(mut out: *mut u8, mut from: *mut u8, mut len: usize, left: usize) -> *mut u8 {
            const align_mask: usize = if OPTIMAL_CMP < 32 { 7 } else { 3 };
            let mut left: usize = left;

            len = MIN!(len, left);

            if OPTIMAL_CMP < 64 {
                while out as usize & align_mask != 0 && len > 0 {
                    *out = *from;
                    out = out.add(1);
                    from = from.add(1);
                    len -= 1;
                    left -= 1;
                }
            }
            #[cfg(not($HAVE_MASKED_READWRITE))]
            if UNLIKELY(left < size_of::<chunk_t>()) {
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
        unsafe fn CHUNKCOPY_SAFE(mut out: *mut u8, mut from: *mut u8, mut len: usize, safe: *mut u8) -> *mut u8 {
            if out == from {
                return out.wrapping_add(len);
            }

            let safelen: usize = (safe as usize).wrapping_sub(out as usize);
            len = MIN!(len, safelen);

            #[cfg(not($HAVE_MASKED_READWRITE))]
            {
                let from_dist: usize = ABS!((safe as isize).wrapping_sub(from as isize)) as usize;
                if UNLIKELY(from_dist < size_of::<chunk_t>() || safelen < size_of::<chunk_t>()) {
                    while len != 0 {
                        len -= 1;
                        *out = *from;
                        out = out.add(1);
                        from = from.add(1);
                    }

                    return out;
                }
            }

            $CHUNKMEMSET(out, from, len)
        }
    };
}
pub(crate) use chunkset_tpl;
