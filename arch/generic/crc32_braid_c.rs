/* crc32_braid.rs -- compute the CRC-32 of a data stream
 * Copyright (C) 1995-2022 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 *
 * This interleaved implementation of a CRC makes use of pipelined multiple
 * arithmetic-logic units, commonly found in modern CPU cores. It is due to
 * Kadatch and Jenkins (2010). See doc/crc-doc.1.0.pdf in this distribution.
 */

use crate::crc32_braid_p::*;
use crate::crc32_braid_tbl::crc_table;
use core::ffi::c_uchar;
use core::ptr::copy_nonoverlapping;

/*
  A CRC of a message is computed on BRAID_N braids of words in the message, where
  each word consists of BRAID_W bytes (4 or 8). If BRAID_N is 3, for example, then
  three running sparse CRCs are calculated respectively on each braid, at these
  indices in the array of words: 0, 3, 6, ..., 1, 4, 7, ..., and 2, 5, 8, ...
  This is done starting at a word boundary, and continues until as many blocks of
  BRAID_N * BRAID_W bytes as are available have been processed. The results are
  combined into a single CRC at the end. For this code, BRAID_N must be in the
  range 1..6 and BRAID_W must be 4 or 8. The upper limit on BRAID_N can be increased
  if desired by adding more #if blocks, extending the patterns apparent in the code.
  In addition, crc32 tables would need to be regenerated, if the maximum BRAID_N
  value is increased.

  BRAID_N and BRAID_W are chosen empirically by benchmarking the execution time
  on a given processor. The choices for BRAID_N and BRAID_W below were based on
  testing on Intel Kaby Lake i7, AMD Ryzen 7, ARM Cortex-A57, Sparc64-VII, PowerPC
  POWER9, and MIPS64 Octeon II processors.
  The Intel, AMD, and ARM processors were all fastest with BRAID_N=5, BRAID_W=8.
  The Sparc, PowerPC, and MIPS64 were all fastest at BRAID_N=5, BRAID_W=4.
  They were all tested with either gcc or clang, all using the -O3 optimization
  level. Your mileage may vary.
*/

/* ========================================================================= */
/*
  Return the CRC of the BRAID_W bytes in the word_t data, taking the
  least-significant byte of the word as the first byte of data, without any pre
  or post conditioning. This is used to combine the CRCs of each braid.
 */
#[cfg(target_endian = "little")]
unsafe fn crc_word(mut data: z_word_t) -> u32 {
    for _ in 0..BRAID_W {
        data = (data >> 8) ^ crc_table[(data & 0xff) as usize] as z_word_t;
    }
    data as u32
}
#[cfg(target_endian = "big")]
unsafe fn crc_word(mut data: z_word_t) -> z_word_t {
    for _ in 0..BRAID_W {
        data = (data << 8) ^
            crc_big_table[((data >> ((BRAID_W - 1) << 3)) & 0xff) as usize];
    }
    data
}

/* ========================================================================= */
pub unsafe fn crc32_braid_internal(mut c: u32, mut buf: *const u8, mut len: usize) -> u32 {
    /* If provided enough bytes, do a braided CRC calculation. */
    if len >= BRAID_N * BRAID_W + BRAID_W - 1 {
        let mut blks: usize;
        let mut words: *const z_word_t;

        /* Compute the CRC up to a z_word_t boundary. */
        let mut align_diff: usize = MIN!(ALIGN_DIFF!(buf, BRAID_W), len);
        len -= align_diff;
        while align_diff != 0 {
            align_diff -= 1;
            CRC_DO1!(c, buf);
        }

        /* Compute the CRC on as many BRAID_N z_word_t blocks as are available. */
        blks = len / (BRAID_N * BRAID_W);
        len -= blks * (BRAID_N * BRAID_W);
        words = buf as *const z_word_t;

        let mut crc: [z_word_t; BRAID_N];
        let mut word: [z_word_t; BRAID_N] = [0; BRAID_N];
        let mut comb: z_word_t;
        /* Initialize the CRC for each braid. */
        crc = [0; BRAID_N];
        crc[0] = ZSWAPWORD!(c as z_word_t);
        /* Process the first blks-1 blocks, computing the CRCs on each braid independently. */
        loop {
            blks -= 1;
            if blks == 0 {
                break;
            }
            /* Load the word for each braid into registers. */
            for n in 0..BRAID_N {
                word[n] = crc[n] ^ *words.add(n);
            }
            words = words.add(BRAID_N);

            /* Compute and update the CRC for each word. The loop should get unrolled. */
            for n in 0..BRAID_N {
                crc[n] = BRAID_TABLE[0][(word[n] & 0xff) as usize] as z_word_t;
            }
            for k in 1..BRAID_W {
                for n in 0..BRAID_N {
                    crc[n] ^= BRAID_TABLE[k][((word[n] >> (k << 3)) & 0xff) as usize] as z_word_t;
                }
            }
        }

        /* Process the last block, combining the CRCs of the BRAID_N braids at the same time. */
        comb = crc_word(crc[0] ^ *words) as z_word_t;
        for n in 1..BRAID_N {
            comb = crc_word(crc[n] ^ *words.add(n) ^ comb) as z_word_t;
        }
        words = words.add(BRAID_N);
        Assert!(comb as u64 <= u32::MAX as u64, c"comb should fit in uint32_t");
        c = ZSWAPWORD!(comb) as u32;

        /* Update the pointer to the remaining bytes to process. */
        buf = words as *const c_uchar;
    }

    /* Complete the computation of the CRC on any remaining bytes. */
    while len >= 8 {
        len -= 8;
        CRC_DO8!(c, buf);
    }
    while len != 0 {
        len -= 1;
        CRC_DO1!(c, buf);
    }

    /* Return the CRC, post-conditioned. */
    c
}

pub unsafe fn crc32_braid(mut crc: u32, buf: *const u8, len: usize) -> u32 {
    crc = !crc & 0xffffffff;

    crc = crc32_braid_internal(crc, buf, len);

    /* Return the CRC, post-conditioned. */
    crc ^ 0xffffffff
}

pub unsafe fn crc32_copy_braid(mut crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    crc = crc32_braid(crc, src, len);
    copy_nonoverlapping(src, dst, len);
    crc
}
