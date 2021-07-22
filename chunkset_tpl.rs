/* chunkset_tpl.rs -- inline functions to copy small data chunks.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

macro_rules! chunkset_tpl {
    ($(#[$target:meta])* $CHUNKSIZE:ident, $CHUNKCOPY:ident, $CHUNKCOPY_SAFE:ident, $CHUNKUNROLL:ident, $CHUNKMEMSET:ident, $CHUNKMEMSET_SAFE:ident,
     [$($dist:literal => $chunkmemset:ident),*]) => {
        /* Returns the chunk size */
        $(#[$target])*
        pub unsafe fn $CHUNKSIZE() -> u32 {
            size_of::<chunk_t>() as u32
        }

        /* Behave like memcpy, but assume that it's OK to overwrite at least
           chunk_t bytes of output even if the length is shorter than this,
           that the length is non-zero, and that `from` lags `out` by at least
           sizeof chunk_t bytes (or that they don't overlap at all or simply that
           the distance is less than the length of the copy).

           Aside from better memory bus utilisation, this means that short copies
           (chunk_t bytes or fewer) will fall straight through the loop
           without iteration, which will hopefully make the branch prediction more
           reliable. */
        $(#[$target])*
        pub unsafe fn $CHUNKCOPY(mut out: *mut u8, mut from: *const u8, mut len: c_uint) -> *mut u8 {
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

        /* Behave like chunkcopy, but avoid writing beyond of legal output. */
        $(#[$target])*
        pub unsafe fn $CHUNKCOPY_SAFE(mut out: *mut u8, mut from: *const u8, mut len: c_uint, safe: *mut u8) -> *mut u8 {
            let safelen: c_uint = (safe as isize).wrapping_sub(out as isize).wrapping_add(1) as c_uint;
            len = MIN!(len, safelen);
            if CHUNK_SIZE >= 32 {
                while len >= 32 {
                    copy_nonoverlapping(from, out, 32);
                    out = out.add(32);
                    from = from.add(32);
                    len -= 32;
                }
            }
            if CHUNK_SIZE >= 16 {
                while len >= 16 {
                    copy_nonoverlapping(from, out, 16);
                    out = out.add(16);
                    from = from.add(16);
                    len -= 16;
                }
            }
            if CHUNK_SIZE >= 8 {
                while len >= 8 {
                    copy_nonoverlapping(from, out, 8);
                    out = out.add(8);
                    from = from.add(8);
                    len -= 8;
                }
            }
            if len >= 4 {
                copy_nonoverlapping(from, out, 4);
                out = out.add(4);
                from = from.add(4);
                len -= 4;
            }
            if len >= 2 {
                copy_nonoverlapping(from, out, 2);
                out = out.add(2);
                from = from.add(2);
                len -= 2;
            }
            if len == 1 {
                *out = *from;
                out = out.add(1);
            }
            out
        }

        /* Perform short copies until distance can be rewritten as being at least
           sizeof chunk_t.

           This assumes that it's OK to overwrite at least the first
           2*sizeof(chunk_t) bytes of output even if the copy is shorter than this.
           This assumption holds because inflate_fast() starts every iteration with at
           least 258 bytes of output space available (258 being the maximum length
           output from a single token; see inflate_fast()'s assumptions below). */
        $(#[$target])*
        pub unsafe fn $CHUNKUNROLL(mut out: *mut u8, dist: &mut c_uint, len: &mut c_uint) -> *mut u8 {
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

        /* Copy DIST bytes from OUT - DIST into OUT + DIST * k, for 0 <= k < LEN/DIST.
           Return OUT + LEN. */
        $(#[$target])*
        pub unsafe fn $CHUNKMEMSET(mut out: *mut u8, mut dist: c_uint, mut len: c_uint) -> *mut u8 {
            /* Debug performance related issues when len < sizeof(uint64_t):
               Assert!(len >= size_of::<u64>() as c_uint, c"chunkmemset should be called on larger chunks"); */
            Assert!(dist > 0, c"chunkmemset cannot have a distance 0");

            let mut from: *mut c_uchar = out.wrapping_sub(dist as usize);
            let mut chunk: chunk_t = core::mem::zeroed();
            let sz: c_uint = size_of_val(&chunk) as c_uint;
            if len < sz {
                while len != 0 {
                    *out = *from;
                    out = out.add(1);
                    from = from.add(1);
                    len -= 1;
                }
                return out;
            }

            match dist {
                $($dist => $chunkmemset(from, &mut chunk),)*
                _ if dist == sz => loadchunk(from, &mut chunk),
                _ if dist < sz => {
                    let end: *mut c_uchar = out.add(len as usize - 1);
                    while len > dist {
                        out = $CHUNKCOPY_SAFE(out, from, dist, end);
                        len -= dist;
                    }
                    if len > 0 {
                        out = $CHUNKCOPY_SAFE(out, from, len, end);
                    }
                    return out;
                }
                _ => {
                    out = $CHUNKUNROLL(out, &mut dist, &mut len);
                    return $CHUNKCOPY(out, out.wrapping_sub(dist as usize), len);
                }
            }

            let rem: c_uint = len % sz;
            len -= rem;
            while len != 0 {
                storechunk(out, &mut chunk);
                out = out.add(sz as usize);
                len -= sz;
            }

            /* Last, deal with the case when LEN is not a multiple of SZ. */
            if rem != 0 {
                copy_nonoverlapping(from, out, rem as usize);
                out = out.add(rem as usize);
            }

            out
        }

        $(#[$target])*
        pub unsafe fn $CHUNKMEMSET_SAFE(mut out: *mut u8, dist: c_uint, mut len: c_uint, left: c_uint) -> *mut u8 {
            #[cfg(all(not(feature = "unaligned64_ok"), not(feature = "unaligned_ok")))]
            const align_mask: u32 = 7;
            #[cfg(all(not(feature = "unaligned64_ok"), feature = "unaligned_ok"))]
            const align_mask: u32 = 3;
            #[cfg(not(feature = "unaligned64_ok"))]
            let mut left: c_uint = left;

            len = MIN!(len, left);
            let mut from: *mut u8 = out.wrapping_sub(dist as usize);
            #[cfg(not(feature = "unaligned64_ok"))]
            while out as usize & align_mask as usize != 0 && len > 0 {
                *out = *from;
                out = out.add(1);
                from = from.add(1);
                len -= 1;
                left -= 1;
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
            $CHUNKMEMSET(out, dist, len)
        }
    };
}
pub(crate) use chunkset_tpl;
