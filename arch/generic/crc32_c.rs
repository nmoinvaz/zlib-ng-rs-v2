#[cfg(not(feature = "without_chorba"))]
use crate::arch_functions::{crc32_chorba_118960_nondestructive, crc32_chorba_32768_nondestructive, crc32_chorba_small_nondestructive, crc32_chorba_small_nondestructive_32bit};
use crate::arch_functions::crc32_braid_internal;
#[cfg(not(feature = "without_chorba"))]
use crate::crc32::*;
#[cfg(not(feature = "without_chorba"))]
use crate::crc32_braid_p::z_word_t;
#[cfg(not(feature = "without_chorba"))]
use crate::zbuild::OPTIMAL_CMP;

pub unsafe fn crc32_c(crc: u32, buf: *const u8, len: usize) -> u32 {
    let mut c: u32;
    #[cfg(not(feature = "without_chorba"))]
    let aligned_buf: *const u64;
    #[cfg(not(feature = "without_chorba"))]
    let aligned_len: usize;

    c = !crc & 0xffffffff;
    #[cfg(not(feature = "without_chorba"))]
    {
        let algn_diff: usize = 8_usize.wrapping_sub(buf as usize & 0xF) & 0xF;
        if algn_diff < len {
            if algn_diff != 0 {
                c = crc32_braid_internal(c, buf, algn_diff);
            }
            aligned_buf = buf.add(algn_diff) as *const u64;
            aligned_len = len - algn_diff;
            if aligned_len > CHORBA_LARGE_THRESHOLD {
                c = crc32_chorba_118960_nondestructive(c, aligned_buf as *const z_word_t, aligned_len);
            } else if OPTIMAL_CMP == 64 && aligned_len > CHORBA_MEDIUM_LOWER_THRESHOLD && aligned_len <= CHORBA_MEDIUM_UPPER_THRESHOLD {
                c = crc32_chorba_32768_nondestructive(c, aligned_buf, aligned_len);
            } else if OPTIMAL_CMP == 64 && aligned_len > CHORBA_SMALL_THRESHOLD_64BIT {
                c = crc32_chorba_small_nondestructive(c, aligned_buf, aligned_len);
            } else if OPTIMAL_CMP != 64 && aligned_len > CHORBA_SMALL_THRESHOLD_32BIT {
                c = crc32_chorba_small_nondestructive_32bit(c, aligned_buf as *const u32, aligned_len);
            } else {
                c = crc32_braid_internal(c, aligned_buf as *const u8, aligned_len);
            }
        } else {
            c = crc32_braid_internal(c, buf, len);
        }
    }
    #[cfg(feature = "without_chorba")]
    {
        c = crc32_braid_internal(c, buf, len);
    }

    /* Return the CRC, post-conditioned. */
    c ^ 0xffffffff
}
