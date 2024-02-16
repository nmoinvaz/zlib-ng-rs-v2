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
            let mut cpy_dist: u32;
            let mut bytes_remaining: u32 = size_of::<chunk_t>() as u32;
            let mut chunk_load: chunk_t = core::mem::zeroed();
            let mut cur_chunk: *mut u8 = &raw mut chunk_load as *mut u8;
            while bytes_remaining != 0 {
                cpy_dist = MIN!(dist, bytes_remaining);
                copy_nonoverlapping(buf, cur_chunk, cpy_dist as usize);
                bytes_remaining -= cpy_dist;
                cur_chunk = cur_chunk.add(cpy_dist as usize);
                /* This allows us to bypass an expensive integer division since we're effectively
                 * counting in this loop, anyway */
                *chunk_rem = cpy_dist;
            }

            chunk_load
        }
    };
}
pub(crate) use get_chunk_mag_tpl;

macro_rules! chunkset_tpl {
    ($(#[$target:meta])* $CHUNKSIZE:ident, $CHUNKCOPY:ident, $CHUNKMEMSET:ident, $CHUNKMEMSET_SAFE:ident,
     [$($dist:literal => $chunkmemset:ident),*]) => {
        /* Returns the chunk size */
        $(#[$target])*
        pub unsafe fn $CHUNKSIZE() -> u32 {
            size_of::<chunk_t>() as u32
        }

        /* Copy DIST bytes from OUT - DIST into OUT + DIST * k, for 0 <= k < LEN/DIST.
           Return OUT + LEN. */
        $(#[$target])*
        pub unsafe fn $CHUNKMEMSET(mut out: *mut u8, dist: c_uint, mut len: c_uint) -> *mut u8 {
            /* Debug performance related issues when len < sizeof(uint64_t):
               Assert!(len >= size_of::<u64>() as c_uint, c"chunkmemset should be called on larger chunks"); */
            Assert!(dist > 0, c"chunkmemset cannot have a distance 0");
            /* Only AVX2 */
            #[cfg(feature = "x86_ssse3")]
            if CHUNK_SIZE == 32 && len <= 16 {
                return crate::chunkset_ssse3::chunkmemset_ssse3(out, dist, len);
            }

            let from: *mut u8 = out.wrapping_sub(dist as usize);

            if dist == 1 {
                out.write_bytes(*from, len as usize);
                return out.add(len as usize);
            } else if dist as usize > size_of::<chunk_t>() {
                return $CHUNKCOPY(out, out.wrapping_sub(dist as usize), len);
            }

            let mut chunk_load: chunk_t = core::mem::zeroed();
            let mut chunk_mod: u32 = 0;

            /* TODO: possibly build up a permutation table for this if not an even modulus */
            match dist {
                $($dist => $chunkmemset(from, &mut chunk_load),)*
                _ if dist as usize == size_of::<chunk_t>() => loadchunk(from, &mut chunk_load),
                _ => chunk_load = GET_CHUNK_MAG(from, &mut chunk_mod, dist),
            }

            /* If we're lucky enough and dist happens to be an even modulus of our vector length,
             * we can do two stores per loop iteration, which for most ISAs, especially x86, is beneficial */
            if chunk_mod == 0 {
                while len as usize >= 2 * size_of::<chunk_t>() {
                    storechunk(out, &mut chunk_load);
                    storechunk(out.add(size_of::<chunk_t>()), &mut chunk_load);
                    out = out.add(2 * size_of::<chunk_t>());
                    len -= 2 * size_of::<chunk_t>() as c_uint;
                }
            }

            /* If we don't have a "dist" length that divides evenly into a vector
             * register, we can write the whole vector register but we need only
             * advance by the amount of the whole string that fits in our chunk_t.
             * If we do divide evenly into the vector length, adv_amount = chunk_t size*/
            let adv_amount: u32 = size_of::<chunk_t>() as u32 - chunk_mod;
            while len as usize >= size_of::<chunk_t>() {
                storechunk(out, &mut chunk_load);
                len -= adv_amount;
                out = out.add(adv_amount as usize);
            }

            if len != 0 {
                copy_nonoverlapping(&raw const chunk_load as *const u8, out, len as usize);
                out = out.add(len as usize);
            }

            out
        }

        $(#[$target])*
        pub unsafe fn $CHUNKMEMSET_SAFE(mut out: *mut u8, dist: c_uint, mut len: c_uint, left: c_uint) -> *mut u8 {
            const align_mask: u32 = if !UNALIGNED_OK { 7 } else { 3 };
            let mut left: c_uint = left;

            len = MIN!(len, left);
            let mut from: *mut u8 = out.wrapping_sub(dist as usize);
            if !UNALIGNED64_OK {
                while out as usize & align_mask as usize != 0 && len > 0 {
                    *out = *from;
                    out = out.add(1);
                    from = from.add(1);
                    len -= 1;
                    left -= 1;
                }
            }
            if left < (3 * size_of::<chunk_t>()) as c_uint {
                while len > 0 {
                    *out = *from;
                    out = out.add(1);
                    from = from.add(1);
                    len -= 1;
                }
                return out;
            }
            if len != 0 {
                return $CHUNKMEMSET(out, dist, len);
            }

            out
        }
    };
}
pub(crate) use chunkset_tpl;
