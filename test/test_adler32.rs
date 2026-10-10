/* test_adler32.rs -- unit test for adler32 in the zlib compression library
 * Copyright (C) 2020 IBM Corporation
 * Author: Rogerio Alves <rcardoso@linux.ibm.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::hash_test_strings_p::*;
#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use z::adler32_p::{BASE, NMAX};
use z::arch_functions::*;

unsafe fn hash(param: &hash_test, adler32: adler32_func) {
    let adler: u32 = adler32(param.initial_adler, param.buf, param.len as usize);
    assert_eq!(adler, param.expect_adler);
}

/* Bytewise reference that reduces after every byte */
unsafe fn adler32_ref(mut adler: u32, buf: *const u8, len: usize) -> u32 {
    let mut sum2: u32 = (adler >> 16) & 0xffff;
    adler &= 0xffff;
    for i in 0..len {
        adler = (adler + *buf.add(i) as u32) % BASE;
        sum2 = (sum2 + adler) % BASE;
    }
    adler | (sum2 << 16)
}

/* The largest sums before a reduction must not overflow at any source alignment */
unsafe fn adler32_unaligned(adler32: adler32_func) {
    #[repr(align(64))]
    struct aligned([u8; NMAX as usize + 128]);
    static data: aligned = aligned([0xff; NMAX as usize + 128]);
    let buf: *const u8 = data.0.as_ptr();
    for len in NMAX as usize - 8..=NMAX as usize + 40 {
        let expect: u32 = adler32_ref(0xfff0fff0, buf, len);
        for offset in 0..32 {
            assert_eq!(adler32(0xfff0fff0, buf.add(offset), len), expect, "offset {offset} len {len}");
        }
    }
}

macro_rules! TEST_ADLER32 {
    ($name:ident, $func:expr, $support_flag:expr) => {
        #[test]
        fn $name() {
            unsafe {
                if $support_flag == 0 {
                    return;
                }
                for param in hash_tests {
                    hash(param, $func);
                }
                adler32_unaligned($func);
            }
        }
    };
}

TEST_ADLER32!(c, adler32_c, ADLER32_FALLBACK as i32);

#[cfg(feature = "disable_runtime_cpu_detection")]
TEST_ADLER32!(native, z::arch_functions::native.adler32, 1);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_neon")]
TEST_ADLER32!(neon, adler32_neon, test_cpu_features.arm.has_neon);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_neon_dotprod")]
TEST_ADLER32!(neon_dotprod, adler32_neon_dotprod, (test_cpu_features.arm.has_neon != 0 && test_cpu_features.arm.has_dotprod != 0) as i32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "power8_vsx")]
TEST_ADLER32!(power8, adler32_power8, test_cpu_features.power.has_arch_2_07);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "ppc_vmx", not(feature = "power8_vsx")))]
TEST_ADLER32!(vmx, adler32_vmx, test_cpu_features.power.has_altivec);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "riscv_rvv", not(any(feature = "power8_vsx", feature = "ppc_vmx"))))]
TEST_ADLER32!(rvv, adler32_rvv, test_cpu_features.riscv.has_rvv);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_ssse3")]
TEST_ADLER32!(ssse3, adler32_ssse3, test_cpu_features.x86.has_ssse3);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_avx2")]
TEST_ADLER32!(avx2, adler32_avx2, test_cpu_features.x86.has_avx2);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_avx2vnni")]
TEST_ADLER32!(avx2_vnni, adler32_avx2_vnni, test_cpu_features.x86.has_avx2vnni);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_avx512")]
TEST_ADLER32!(avx512, adler32_avx512, test_cpu_features.x86.has_avx512_common);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_avx512vnni")]
TEST_ADLER32!(avx512_vnni, adler32_avx512_vnni, test_cpu_features.x86.has_avx512vnni);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_lsx")]
TEST_ADLER32!(lsx, adler32_lsx, test_cpu_features.loongarch.has_lsx);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_lasx")]
TEST_ADLER32!(lasx, adler32_lasx, test_cpu_features.loongarch.has_lasx);
