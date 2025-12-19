/* s390_functions.rs -- s390 implementations for arch-specific functions.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(feature = "s390_crc32_vx")]
pub use crate::crc32_vx::{crc32_copy_s390_vx, crc32_s390_vx};

#[cfg(feature = "disable_runtime_cpu_detection")]
pub const native: crate::generic_functions::native_s = {
    #[allow(unused_mut)]
    let mut ft = crate::generic_functions::native;
    #[cfg(all(feature = "s390_crc32_vx", target_feature = "vector"))]
    {
        ft.crc32 = crc32_s390_vx;
        ft.crc32_copy = crc32_copy_s390_vx;
    }
    ft
};
