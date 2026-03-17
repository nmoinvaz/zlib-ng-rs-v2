/* s390_functions.rs -- s390 implementations for arch-specific functions.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub use crate::s390_natives::*;

#[cfg(feature = "s390_vx")]
pub use crate::crc32_vx::{crc32_copy_s390_vx, crc32_s390_vx};
#[cfg(feature = "s390_vx")]
pub use crate::slide_hash_vx::slide_hash_vx;

#[cfg(feature = "disable_runtime_cpu_detection")]
pub const native: crate::generic_functions::native_s = {
    #[allow(unused_mut)]
    let mut ft = crate::generic_functions::native;
    #[cfg(feature = "s390_vx")]
    if S390_VX_NATIVE {
        ft.crc32 = crc32_s390_vx;
        ft.crc32_copy = crc32_copy_s390_vx;
        ft.slide_hash = slide_hash_vx;
    }
    ft
};
