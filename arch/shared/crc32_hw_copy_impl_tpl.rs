/* crc32_hw_copy_impl_tpl.rs -- compute the CRC-32 of a data stream for CPU with native crc instructions
 * Copyright (C) 1995-2006, 2010, 2011, 2012 Mark Adler
 * Copyright (C) 2016 Yang Zhang
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

macro_rules! crc32_hw_copy_impl_tpl {
    ($(#[$Z_TARGET_CRC:meta])*) => {
        #[inline]
        $(#[$Z_TARGET_CRC])*
        unsafe fn crc32_hw_copy_impl<const COPY: bool>(crc: u32, mut dst: *mut u8, mut src: *const u8, mut len: usize) -> u32 {
            let mut c: u32 = !crc;

            if UNLIKELY(len == 1) {
                if COPY {
                    *dst = *src;
                }
                c = CRC32B!(c, *src);
                return !c;
            }

            /* Align to 8-byte boundary for tail processing */
            let align_diff: usize = ALIGN_DIFF!(src, 8);
            if align_diff != 0 {
                c = crc32_hw_align::<COPY>(c, &mut dst, &mut src, &mut len, align_diff);
            }

            while len >= 64 {
                let d0: u64 = *(src as *const u64);
                let d1: u64 = *(src.add(8) as *const u64);
                let d2: u64 = *(src.add(16) as *const u64);
                let d3: u64 = *(src.add(24) as *const u64);
                let d4: u64 = *(src.add(32) as *const u64);
                let d5: u64 = *(src.add(40) as *const u64);
                let d6: u64 = *(src.add(48) as *const u64);
                let d7: u64 = *(src.add(56) as *const u64);

                if COPY {
                    copy_nonoverlapping(&raw const d0 as *const u8, dst, 8);
                    copy_nonoverlapping(&raw const d1 as *const u8, dst.add(8), 8);
                    copy_nonoverlapping(&raw const d2 as *const u8, dst.add(16), 8);
                    copy_nonoverlapping(&raw const d3 as *const u8, dst.add(24), 8);
                    copy_nonoverlapping(&raw const d4 as *const u8, dst.add(32), 8);
                    copy_nonoverlapping(&raw const d5 as *const u8, dst.add(40), 8);
                    copy_nonoverlapping(&raw const d6 as *const u8, dst.add(48), 8);
                    copy_nonoverlapping(&raw const d7 as *const u8, dst.add(56), 8);
                    dst = dst.add(64);
                }

                c = CRC32D!(c, d0);
                c = CRC32D!(c, d1);
                c = CRC32D!(c, d2);
                c = CRC32D!(c, d3);
                c = CRC32D!(c, d4);
                c = CRC32D!(c, d5);
                c = CRC32D!(c, d6);
                c = CRC32D!(c, d7);

                src = src.add(64);
                len -= 64;
            }

            crc32_hw_tail::<COPY>(c, dst, src, len)
        }
    };
}
pub(crate) use crc32_hw_copy_impl_tpl;
