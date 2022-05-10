/* crc32_braid.rs -- compute the CRC-32 of a data stream
 * Copyright (C) 1995-2006, 2010, 2011, 2012, 2016, 2018 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * This interleaved implementation of a CRC makes use of pipelined multiple
 * arithmetic-logic units, commonly found in modern CPU cores. It is due to
 * Kadatch and Jenkins (2010). See doc/crc-doc.1.0.pdf in this distribution.
 */

use crate::crc32_braid_p::*;
use crate::crc32_braid_tbl::crc_table;
use crate::functable::functable;
use core::ffi::c_uchar;
#[cfg(feature = "zlib_compat")]
use core::ffi::{c_uint, c_ulong};

/* ========================================================================= */

#[cfg_attr(feature = "zlib_compat", unsafe(export_name = SYMBOL!("get_crc_table")))]
#[cfg_attr(not(feature = "zlib_compat"), unsafe(export_name = SYMBOL!("zng_get_crc_table")))]
pub unsafe extern "C" fn get_crc_table() -> *const u32 {
    crc_table.as_ptr()
}

#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("crc32_z"))]
pub unsafe extern "C" fn crc32_z(crc: c_ulong, buf: *const c_uchar, len: usize) -> c_ulong {
    if buf.is_null() {
        return 0;
    }

    (functable.get().crc32)(crc as u32, buf, len as u64) as c_ulong
}
#[cfg(not(feature = "zlib_compat"))]
#[unsafe(export_name = SYMBOL!("zng_crc32_z"))]
pub unsafe extern "C" fn crc32_z(crc: u32, buf: *const c_uchar, len: usize) -> u32 {
    if buf.is_null() {
        return 0;
    }

    (functable.get().crc32)(crc, buf, len as u64)
}

#[cfg(feature = "zlib_compat")]
#[unsafe(export_name = SYMBOL!("crc32"))]
pub unsafe extern "C" fn crc32(crc: c_ulong, buf: *const c_uchar, len: c_uint) -> c_ulong {
    crc32_z(crc as u32 as c_ulong, buf, len as usize)
}
#[cfg(not(feature = "zlib_compat"))]
#[unsafe(export_name = SYMBOL!("zng_crc32"))]
pub unsafe extern "C" fn crc32(crc: u32, buf: *const c_uchar, len: u32) -> u32 {
    crc32_z(crc, buf, len as usize)
}

/* ========================================================================= */

/*
  A CRC of a message is computed on N braids of words in the message, where
  each word consists of W bytes (4 or 8). If N is 3, for example, then three
  running sparse CRCs are calculated respectively on each braid, at these
  indices in the array of words: 0, 3, 6, ..., 1, 4, 7, ..., and 2, 5, 8, ...
  This is done starting at a word boundary, and continues until as many blocks
  of N * W bytes as are available have been processed. The results are combined
  into a single CRC at the end. For this code, N must be in the range 1..6 and
  W must be 4 or 8. The upper limit on N can be increased if desired. In
  addition, crc32 tables would need to be regenerated, if the maximum N value
  is increased.

  N and W are chosen empirically by benchmarking the execution time on a given
  processor. The choices for N and W below were based on testing on Intel Kaby
  Lake i7, AMD Ryzen 7, ARM Cortex-A57, Sparc64-VII, PowerPC POWER9, and MIPS64
  Octeon II processors. The Intel, AMD, and ARM processors were all fastest
  with N=5, W=8. The Sparc, PowerPC, and MIPS64 were all fastest at N=5, W=4.
  They were all tested with either gcc or clang, all using the -O3 optimization
  level. Your mileage may vary.
*/

/* ========================================================================= */

#[cfg(target_endian = "little")]
macro_rules! ZSWAPWORD {
    ($word:expr) => { $word };
}
#[cfg(target_endian = "little")]
use crc_braid_table as BRAID_TABLE;
#[cfg(target_endian = "big")]
macro_rules! ZSWAPWORD {
    ($word:expr) => { z_word_t::swap_bytes($word) };
}
#[cfg(target_endian = "big")]
use crc_braid_big_table as BRAID_TABLE;
macro_rules! DO1 {
    ($c:ident, $buf:ident) => {
        $c = crc_table[(($c ^ *$buf as u32) & 0xff) as usize] ^ ($c >> 8);
        $buf = $buf.add(1);
    };
}
macro_rules! DO8 {
    ($c:ident, $buf:ident) => {
        DO1!($c, $buf); DO1!($c, $buf); DO1!($c, $buf); DO1!($c, $buf); DO1!($c, $buf); DO1!($c, $buf); DO1!($c, $buf); DO1!($c, $buf);
    };
}

/* ========================================================================= */
/*
  Return the CRC of the W bytes in the word_t data, taking the
  least-significant byte of the word as the first byte of data, without any pre
  or post conditioning. This is used to combine the CRCs of each braid.
 */
#[cfg(target_endian = "little")]
unsafe fn crc_word(mut data: z_word_t) -> u32 {
    for _ in 0..W {
        data = (data >> 8) ^ crc_table[(data & 0xff) as usize] as z_word_t;
    }
    data as u32
}
#[cfg(target_endian = "big")]
unsafe fn crc_word(mut data: z_word_t) -> z_word_t {
    for _ in 0..W {
        data = (data << 8) ^
            crc_big_table[((data >> ((W - 1) << 3)) & 0xff) as usize];
    }
    data
}

/* ========================================================================= */
pub unsafe fn crc32_braid(crc: u32, mut buf: *const c_uchar, mut len: u64) -> u32 {
    let mut c: u32;

    /* Pre-condition the CRC */
    c = !crc & 0xffffffff;

    /* If provided enough bytes, do a braided CRC calculation. */
    if len >= (N * W + W - 1) as u64 {
        let mut blks: u64;
        let mut words: *const z_word_t;

        /* Compute the CRC up to a z_word_t boundary. */
        while len != 0 && buf as usize & (W - 1) != 0 {
            len -= 1;
            DO1!(c, buf);
        }

        /* Compute the CRC on as many N z_word_t blocks as are available. */
        blks = len / (N * W) as u64;
        len -= blks * (N * W) as u64;
        words = buf as *const z_word_t;

        let mut crc: [z_word_t; N];
        let mut word: [z_word_t; N] = [0; N];
        let mut comb: z_word_t;
        /* Initialize the CRC for each braid. */
        crc = [0; N];
        crc[0] = ZSWAPWORD!(c as z_word_t);
        /* Process the first blks-1 blocks, computing the CRCs on each braid independently. */
        loop {
            blks -= 1;
            if blks == 0 {
                break;
            }
            /* Load the word for each braid into registers. */
            for n in 0..N {
                word[n] = crc[n] ^ *words.add(n);
            }
            words = words.add(N);

            /* Compute and update the CRC for each word. The loop should get unrolled. */
            for n in 0..N {
                crc[n] = BRAID_TABLE[0][(word[n] & 0xff) as usize] as z_word_t;
            }
            for k in 1..W {
                for n in 0..N {
                    crc[n] ^= BRAID_TABLE[k][((word[n] >> (k << 3)) & 0xff) as usize] as z_word_t;
                }
            }
        }

        /* Process the last block, combining the CRCs of the N braids at the same time. */
        comb = crc_word(crc[0] ^ *words) as z_word_t;
        for n in 1..N {
            comb = crc_word(crc[n] ^ *words.add(n) ^ comb) as z_word_t;
        }
        words = words.add(N);
        c = ZSWAPWORD!(comb) as u32;

        /* Update the pointer to the remaining bytes to process. */
        buf = words as *const c_uchar;
    }

    /* Complete the computation of the CRC on any remaining bytes. */
    while len >= 8 {
        len -= 8;
        DO8!(c, buf);
    }
    while len != 0 {
        len -= 1;
        DO1!(c, buf);
    }

    /* Return the CRC, post-conditioned. */
    c ^ 0xffffffff
}
