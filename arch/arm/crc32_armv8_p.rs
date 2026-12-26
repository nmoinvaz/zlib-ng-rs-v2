/* crc32_armv8_p.rs -- Private shared inline ARMv8 CRC32 functions
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::acle_intrins::*;
use crate::crc32_hw_common_tpl::*;
use core::ptr::copy_nonoverlapping;

macro_rules! CRC32B {
    ($crc:expr, $val:expr) => {
        __crc32b($crc, $val)
    };
}
macro_rules! CRC32H {
    ($crc:expr, $val:expr) => {
        __crc32h($crc, $val)
    };
}
macro_rules! CRC32W {
    ($crc:expr, $val:expr) => {
        __crc32w($crc, $val)
    };
}
macro_rules! CRC32D {
    ($crc:expr, $val:expr) => {
        __crc32d($crc, $val)
    };
}
pub(crate) use {CRC32B, CRC32D};

crc32_hw_common_tpl!(#[cfg_attr(target_arch = "aarch64", target_feature(enable = "crc"))]);
