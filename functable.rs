/* functable.rs -- Struct containing function pointers to optimized functions
 * Copyright (C) 2017 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */
/* functable.rs -- Choose relevant optimized functions at runtime
 * Copyright (C) 2017 Hans Kristian Rosbach
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[allow(unused_imports)]
use crate::arch_functions::*;
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::cpu_features::*;
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::deflate::*;
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::inflate::inflate_state;
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::inflate_buffers::{inflate_input, inflate_output};
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::zlib::{Z_OK, z_stream};
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use core::ffi::c_int;
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use core::mem::MaybeUninit;
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use core::sync::atomic::{AtomicPtr, Ordering, fence};

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[derive(Clone, Copy)]
pub struct functable_s {
    pub force_init: unsafe fn() -> c_int,
    pub adler32: unsafe fn(adler: u32, buf: *const u8, len: usize) -> u32,
    pub adler32_copy: unsafe fn(adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32,
    pub chunkmemset_safe: unsafe fn(out: *mut u8, from: *mut u8, len: usize, left: usize) -> *mut u8,
    pub compare256: unsafe fn(src0: *const u8, src1: *const u8) -> u32,
    pub crc32: unsafe fn(crc: u32, buf: *const u8, len: usize) -> u32,
    pub crc32_copy: unsafe fn(crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32,
    pub inflate_fast: unsafe fn(strm: &mut z_stream, state: &mut inflate_state, input: &mut inflate_input, output: &mut inflate_output),
    pub inflate_fast_safe: unsafe fn(strm: &mut z_stream, state: &mut inflate_state, input: &mut inflate_input, output: &mut inflate_output),
    pub longest_match: unsafe fn(s: *mut deflate_state, cur_match: u32) -> u32,
    pub longest_match_slow_knuth: unsafe fn(s: *mut deflate_state, cur_match: u32) -> u32,
    pub longest_match_slow_roll: unsafe fn(s: *mut deflate_state, cur_match: u32) -> u32,
    pub slide_hash: unsafe fn(s: *mut deflate_state),
    pub slide_hash_head: unsafe fn(s: *mut deflate_state),
}

/* When compiling with native instructions it is not necessary to use functable.
 * Instead we use native indicating the best available variant of arch-specific
 * functions for the current platform.
 */
#[cfg(feature = "disable_runtime_cpu_detection")]
macro_rules! FUNCTABLE_INIT {
    () => {};
}
#[cfg(feature = "disable_runtime_cpu_detection")]
macro_rules! FUNCTABLE_CALL {
    ($name:ident) => { crate::arch_functions::native.$name };
}
#[cfg(feature = "disable_runtime_cpu_detection")]
macro_rules! FUNCTABLE_FPTR {
    ($name:ident) => { crate::arch_functions::native.$name };
}

/* Explicitly indicate functions are conditionally dispatched.
 */
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
macro_rules! FUNCTABLE_INIT {
    () => {
        if (crate::functable::functable.force_init)() != 0 {
            return crate::zlib::Z_VERSION_ERROR;
        }
    };
}
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
macro_rules! FUNCTABLE_CALL {
    ($name:ident) => { crate::functable::functable.$name };
}
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
macro_rules! FUNCTABLE_FPTR {
    ($name:ident) => { crate::functable::functable.$name };
}
pub(crate) use {FUNCTABLE_CALL, FUNCTABLE_FPTR, FUNCTABLE_INIT};

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
macro_rules! FUNCTABLE_ASSIGN {
    ($VAR:ident, $FUNC_NAME:ident) => {
        AtomicPtr::from_ptr(&raw mut functable.$FUNC_NAME as *mut *mut ())
            .store((&raw const $VAR.$FUNC_NAME as *const *mut ()).read(), Ordering::SeqCst)
    };
}
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
macro_rules! FUNCTABLE_BARRIER {
    () => {
        fence(Ordering::SeqCst)
    };
}

/* Verify all pointers are valid before assigning, return 1 on failure
 * This allows inflateinit/deflateinit functions to gracefully return Z_VERSION_ERROR
 * if functable initialization fails.
 */
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
macro_rules! FUNCTABLE_VERIFY_ASSIGN {
    ($VAR:ident, $FUNC_NAME:ident) => {
        if (&raw const $VAR.$FUNC_NAME as *const *mut ()).read().is_null() {
            eprintln!("Zlib-ng functable failed initialization!");
            return 1;
        }
        FUNCTABLE_ASSIGN!($VAR, $FUNC_NAME);
    };
}

/* Functable init & abort on failure.
 * Abort is needed because some stub functions are reachable without first
 * calling any inflateinit/deflateinit functions, and have no error propagation.
 */
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
macro_rules! FUNCTABLE_INIT_ABORT {
    () => {
        if init_functable() != 0 {
            eprintln!("Zlib-ng functable failed initialization!");
            std::process::abort();
        }
    };
}

// Empty stub, used when functable has already been initialized
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
fn force_init_empty() -> c_int {
    0
}

/* Functable initialization.
 * Selects the best available optimized functions appropriate for the runtime cpu.
 */
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
unsafe fn init_functable() -> c_int {
    let mut ft: MaybeUninit<functable_s> = MaybeUninit::zeroed();
    let ft = &mut *ft.as_mut_ptr();
    let mut cf: cpu_features = core::mem::zeroed();

    cpu_check_features(&mut cf);
    ft.force_init = force_init_empty;

    // Only use necessary generic functions when no suitable simd versions are available.
    if ADLER32_FALLBACK {
        ft.adler32 = adler32_c;
        ft.adler32_copy = adler32_copy_c;
    }
    if CHUNKSET_FALLBACK {
        ft.chunkmemset_safe = chunkmemset_safe_c;
        ft.inflate_fast = inflate_fast_c;
        ft.inflate_fast_safe = inflate_fast_safe_c;
    }
    if COMPARE256_FALLBACK {
        ft.compare256 = compare256_c;
        ft.longest_match = longest_match_c;
        ft.longest_match_slow_knuth = longest_match_slow_knuth_c;
        ft.longest_match_slow_roll = longest_match_slow_roll_c;
    }
    if CRC32_BRAID_FALLBACK {
        ft.crc32 = crc32_braid;
        ft.crc32_copy = crc32_copy_braid;
    }
    if SLIDE_HASH_FALLBACK {
        ft.slide_hash = slide_hash_c;
        ft.slide_hash_head = slide_hash_head_c;
    }

    // Select arch-optimized functions
    #[cfg(feature = "with_optim")]
    {
    // Chorba generic fallback
    #[cfg(not(feature = "without_chorba"))]
    if CRC32_CHORBA_FALLBACK {
        ft.crc32 = crc32_chorba;
        ft.crc32_copy = crc32_copy_chorba;
    }

    // X86 - SSE2
    #[cfg(feature = "x86_sse2")]
    if X86_SSE2_NATIVE || cf.x86.has_sse2 != 0 {
        if !X86_AVX2_NATIVE {
            ft.chunkmemset_safe = chunkmemset_safe_sse2;
            ft.compare256 = compare256_sse2;
            ft.inflate_fast = inflate_fast_sse2;
            ft.inflate_fast_safe = inflate_fast_safe_sse2;
            ft.longest_match = longest_match_sse2;
            ft.longest_match_slow_knuth = longest_match_slow_knuth_sse2;
            ft.longest_match_slow_roll = longest_match_slow_roll_sse2;
            ft.slide_hash = slide_hash_sse2;
            ft.slide_hash_head = slide_hash_head_sse2;
        }
        if CRC32_CHORBA_SSE_FALLBACK && !X86_SSE41_NATIVE && !X86_PCLMULQDQ_NATIVE {
            ft.crc32 = crc32_chorba_sse2;
            ft.crc32_copy = crc32_copy_chorba_sse2;
        }
    }
    // X86 - SSSE3
    #[cfg(feature = "x86_ssse3")]
    if X86_SSSE3_NATIVE || cf.x86.has_ssse3 != 0 {
        ft.adler32 = adler32_ssse3;
        ft.adler32_copy = adler32_copy_ssse3;
        if !X86_AVX2_NATIVE {
            ft.chunkmemset_safe = chunkmemset_safe_ssse3;
            ft.inflate_fast = inflate_fast_ssse3;
            ft.inflate_fast_safe = inflate_fast_safe_ssse3;
        }
    }

    // X86 - SSE4.1
    #[cfg(feature = "x86_sse41")]
    if !X86_PCLMULQDQ_NATIVE && (X86_SSE41_NATIVE || cf.x86.has_sse41 != 0) {
        if CRC32_CHORBA_SSE_FALLBACK {
            ft.crc32 = crc32_chorba_sse41;
            ft.crc32_copy = crc32_copy_chorba_sse41;
        }
    }

    // X86 - SSE4.2
    #[cfg(feature = "x86_sse42")]
    if !X86_AVX512_NATIVE && (X86_SSE42_NATIVE || cf.x86.has_sse42 != 0) {
        ft.adler32_copy = adler32_copy_sse42;
    }
    // X86 - PCLMUL
    #[cfg(feature = "x86_pclmulqdq_crc")]
    if X86_PCLMULQDQ_NATIVE || cf.x86.has_pclmulqdq != 0 {
        ft.crc32 = crc32_pclmulqdq;
        ft.crc32_copy = crc32_copy_pclmulqdq;
    }
    // X86 - AVX2
    /* BMI2 support is all but implicit with AVX2 but let's sanity check this just in case. Enabling BMI2 allows for
     * flagless shifts, resulting in fewer flag stalls for the pipeline, and allows us to set destination registers
     * for the shift results as an operand, eliminating several register-register moves when the original value needs
     * to remain intact. They also allow for a count operand that isn't the CL register, avoiding contention there */
    #[cfg(feature = "x86_avx2")]
    if X86_AVX2_NATIVE || (cf.x86.has_avx2 != 0 && cf.x86.has_bmi2 != 0) {
        if !X86_AVX512_NATIVE {
            ft.adler32 = adler32_avx2;
            ft.adler32_copy = adler32_copy_avx2;
            ft.chunkmemset_safe = chunkmemset_safe_avx2;
            ft.compare256 = compare256_avx2;
            ft.inflate_fast = inflate_fast_avx2;
            ft.inflate_fast_safe = inflate_fast_safe_avx2;
            ft.longest_match = longest_match_avx2;
            ft.longest_match_slow_knuth = longest_match_slow_knuth_avx2;
            ft.longest_match_slow_roll = longest_match_slow_roll_avx2;
        }
        ft.slide_hash = slide_hash_avx2;
        ft.slide_hash_head = slide_hash_head_avx2;
    }
    #[cfg(feature = "x86_avx2vnni")]
    if cf.x86.has_avx2vnni != 0 {
        ft.adler32 = adler32_avx2_vnni;
        //ft.adler32_copy = adler32_copy_avx2_vnni;
    }
    // X86 - AVX512 (F,DQ,BW,Vl)
    #[cfg(feature = "x86_avx512")]
    if X86_AVX512_NATIVE || cf.x86.has_avx512_common != 0 {
        if !X86_AVX512VNNI_NATIVE {
            ft.adler32 = adler32_avx512;
            ft.adler32_copy = adler32_copy_avx512;
        }
        ft.chunkmemset_safe = chunkmemset_safe_avx512;
        ft.compare256 = compare256_avx512;
        ft.inflate_fast = inflate_fast_avx512;
        ft.inflate_fast_safe = inflate_fast_safe_avx512;
        ft.longest_match = longest_match_avx512;
        ft.longest_match_slow_knuth = longest_match_slow_knuth_avx512;
        ft.longest_match_slow_roll = longest_match_slow_roll_avx512;
    }
    #[cfg(feature = "x86_avx512vnni")]
    if X86_AVX512VNNI_NATIVE || cf.x86.has_avx512vnni != 0 {
        ft.adler32 = adler32_avx512_vnni;
        ft.adler32_copy = adler32_copy_avx512_vnni;
    }
    // X86 - VPCLMULQDQ (AVX2)
    #[cfg(feature = "x86_vpclmulqdq_avx2")]
    if X86_VPCLMULQDQ_AVX2_NATIVE || (cf.x86.has_pclmulqdq != 0 && cf.x86.has_avx2 != 0 && cf.x86.has_vpclmulqdq != 0) {
        ft.crc32 = crc32_vpclmulqdq_avx2;
        ft.crc32_copy = crc32_copy_vpclmulqdq_avx2;
    }
    // X86 - VPCLMULQDQ (AVX-512)
    #[cfg(feature = "x86_vpclmulqdq_avx512")]
    if X86_VPCLMULQDQ_AVX512_NATIVE || (cf.x86.has_pclmulqdq != 0 && cf.x86.has_avx512_common != 0 && cf.x86.has_vpclmulqdq != 0) {
        ft.crc32 = crc32_vpclmulqdq_avx512;
        ft.crc32_copy = crc32_copy_vpclmulqdq_avx512;
    }

    // ARM - SIMD
    #[cfg(feature = "arm_simd")]
    if !ARM_NEON_NATIVE && (ARM_SIMD_NATIVE || cf.arm.has_simd != 0) {
        ft.slide_hash = slide_hash_armv6;
        ft.slide_hash_head = slide_hash_head_armv6;
    }
    // ARM - NEON
    #[cfg(feature = "arm_neon")]
    if ARM_NEON_NATIVE || cf.arm.has_neon != 0 {
        ft.adler32 = adler32_neon;
        ft.adler32_copy = adler32_copy_neon;
        ft.chunkmemset_safe = chunkmemset_safe_neon;
        ft.compare256 = compare256_neon;
        ft.inflate_fast = inflate_fast_neon;
        ft.inflate_fast_safe = inflate_fast_safe_neon;
        ft.longest_match = longest_match_neon;
        ft.longest_match_slow_knuth = longest_match_slow_knuth_neon;
        ft.longest_match_slow_roll = longest_match_slow_roll_neon;
        ft.slide_hash = slide_hash_neon;
        ft.slide_hash_head = slide_hash_head_neon;
    }
    // ARM - NEON DotProd
    #[cfg(feature = "arm_neon_dotprod")]
    if ARM_NEON_DOTPROD_NATIVE || (cf.arm.has_neon != 0 && cf.arm.has_dotprod != 0) {
        ft.adler32 = adler32_neon_dotprod;
        ft.adler32_copy = adler32_copy_neon_dotprod;
    }
    // ARM - CRC32
    #[cfg(feature = "arm_crc32")]
    if !ARM_PMULL_EOR3_NATIVE && (ARM_CRC32_NATIVE || cf.arm.has_crc32 != 0) {
        ft.crc32 = crc32_armv8;
        ft.crc32_copy = crc32_copy_armv8;
    }
    // ARM - PMULL EOR3
    #[cfg(feature = "arm_pmull_eor3")]
    if ARM_PMULL_EOR3_NATIVE || (cf.arm.has_crc32 != 0 && cf.arm.has_pmull != 0 && cf.arm.has_eor3 != 0 && cf.arm.has_fast_pmull != 0) {
        ft.crc32 = crc32_armv8_pmull_eor3;
        ft.crc32_copy = crc32_copy_armv8_pmull_eor3;
    }

    // MIPS - MSA
    #[cfg(feature = "mips_msa")]
    if MIPS_MSA_NATIVE || cf.mips.has_msa != 0 {
        ft.adler32 = adler32_msa;
        ft.adler32_copy = adler32_copy_msa;
        ft.slide_hash = slide_hash_msa;
    }

    // Power - VMX
    #[cfg(feature = "ppc_vmx")]
    if PPC_VMX_NATIVE || cf.power.has_altivec != 0 {
        ft.adler32 = adler32_vmx;
        ft.adler32_copy = adler32_copy_vmx;
        ft.slide_hash = slide_hash_vmx;
        ft.slide_hash_head = slide_hash_head_vmx;
    }
    // Power8 - VSX
    #[cfg(feature = "power8_vsx")]
    if POWER8_VSX_NATIVE || cf.power.has_arch_2_07 != 0 {
        ft.adler32 = adler32_power8;
        ft.adler32_copy = adler32_copy_power8;
        ft.chunkmemset_safe = chunkmemset_safe_power8;
        ft.inflate_fast = inflate_fast_power8;
        ft.inflate_fast_safe = inflate_fast_safe_power8;
        ft.slide_hash = slide_hash_power8;
        ft.slide_hash_head = slide_hash_head_power8;
    }
    #[cfg(feature = "power8_vsx_crc32")]
    if POWER8_VSX_CRC32_NATIVE || cf.power.has_arch_2_07 != 0 {
        ft.crc32 = crc32_power8;
        ft.crc32_copy = crc32_copy_power8;
    }
    // Power9
    #[cfg(feature = "power9")]
    if POWER9_NATIVE || cf.power.has_arch_3_00 != 0 {
        ft.compare256 = compare256_power9;
        ft.longest_match = longest_match_power9;
        ft.longest_match_slow_knuth = longest_match_slow_knuth_power9;
        ft.longest_match_slow_roll = longest_match_slow_roll_power9;
    }

    // RISCV - RVV
    #[cfg(feature = "riscv_rvv")]
    if RISCV_RVV_NATIVE || cf.riscv.has_rvv != 0 {
        ft.adler32 = adler32_rvv;
        ft.adler32_copy = adler32_copy_rvv;
        ft.chunkmemset_safe = chunkmemset_safe_rvv;
        ft.compare256 = compare256_rvv;
        ft.inflate_fast = inflate_fast_rvv;
        ft.inflate_fast_safe = inflate_fast_safe_rvv;
        ft.longest_match = longest_match_rvv;
        ft.longest_match_slow_knuth = longest_match_slow_knuth_rvv;
        ft.longest_match_slow_roll = longest_match_slow_roll_rvv;
        ft.slide_hash = slide_hash_rvv;
        ft.slide_hash_head = slide_hash_head_rvv;
    }

    // RISCV - ZBC
    #[cfg(feature = "riscv_crc32_zbc")]
    if RISCV_ZBC_NATIVE || cf.riscv.has_zbc != 0 {
        ft.crc32 = crc32_riscv64_zbc;
        ft.crc32_copy = crc32_copy_riscv64_zbc;
    }

    // S390
    #[cfg(feature = "s390_vx")]
    if S390_VX_NATIVE || cf.s390.has_vx != 0 {
        ft.crc32 = crc32_s390_vx;
        ft.crc32_copy = crc32_copy_s390_vx;
        ft.slide_hash = slide_hash_vx;
        ft.slide_hash_head = slide_hash_head_vx;
    }

    // LOONGARCH
    #[cfg(feature = "loongarch_crc")]
    if LOONGARCH_CRC_NATIVE || cf.loongarch.has_crc != 0 {
        ft.crc32 = crc32_loongarch64;
        ft.crc32_copy = crc32_copy_loongarch64;
    }
    #[cfg(feature = "loongarch_lsx")]
    if !LOONGARCH_LASX_NATIVE && (LOONGARCH_LSX_NATIVE || cf.loongarch.has_lsx != 0) {
        ft.adler32 = adler32_lsx;
        ft.adler32_copy = adler32_copy_lsx;
        ft.chunkmemset_safe = chunkmemset_safe_lsx;
        ft.compare256 = compare256_lsx;
        ft.inflate_fast = inflate_fast_lsx;
        ft.inflate_fast_safe = inflate_fast_safe_lsx;
        ft.longest_match = longest_match_lsx;
        ft.longest_match_slow_knuth = longest_match_slow_knuth_lsx;
        ft.longest_match_slow_roll = longest_match_slow_roll_lsx;
        ft.slide_hash = slide_hash_lsx;
        ft.slide_hash_head = slide_hash_head_lsx;
    }
    #[cfg(feature = "loongarch_lasx")]
    if LOONGARCH_LASX_NATIVE || cf.loongarch.has_lasx != 0 {
        ft.adler32 = adler32_lasx;
        ft.adler32_copy = adler32_copy_lasx;
        ft.chunkmemset_safe = chunkmemset_safe_lasx;
        ft.compare256 = compare256_lasx;
        ft.inflate_fast = inflate_fast_lasx;
        ft.inflate_fast_safe = inflate_fast_safe_lasx;
        ft.longest_match = longest_match_lasx;
        ft.longest_match_slow_knuth = longest_match_slow_knuth_lasx;
        ft.longest_match_slow_roll = longest_match_slow_roll_lasx;
        ft.slide_hash = slide_hash_lasx;
        ft.slide_hash_head = slide_hash_head_lasx;
    }

    } // with_optim

    // Assign function pointers individually for atomic operation
    FUNCTABLE_ASSIGN!(ft, force_init);
    FUNCTABLE_VERIFY_ASSIGN!(ft, adler32);
    FUNCTABLE_VERIFY_ASSIGN!(ft, adler32_copy);
    FUNCTABLE_VERIFY_ASSIGN!(ft, chunkmemset_safe);
    FUNCTABLE_VERIFY_ASSIGN!(ft, compare256);
    FUNCTABLE_VERIFY_ASSIGN!(ft, crc32);
    FUNCTABLE_VERIFY_ASSIGN!(ft, crc32_copy);
    FUNCTABLE_VERIFY_ASSIGN!(ft, inflate_fast);
    FUNCTABLE_VERIFY_ASSIGN!(ft, inflate_fast_safe);
    FUNCTABLE_VERIFY_ASSIGN!(ft, longest_match);
    FUNCTABLE_VERIFY_ASSIGN!(ft, longest_match_slow_knuth);
    FUNCTABLE_VERIFY_ASSIGN!(ft, longest_match_slow_roll);
    FUNCTABLE_VERIFY_ASSIGN!(ft, slide_hash);
    FUNCTABLE_VERIFY_ASSIGN!(ft, slide_hash_head);

    // Memory barrier for weak memory order CPUs
    FUNCTABLE_BARRIER!();

    Z_OK
}

#[cfg(all(not(windows), not(feature = "disable_runtime_cpu_detection")))]
unsafe extern "C" fn functable_constructor() {
    FUNCTABLE_INIT_ABORT!();
}
#[cfg(all(not(windows), not(target_vendor = "apple"), not(feature = "disable_runtime_cpu_detection")))]
#[used]
#[unsafe(link_section = ".init_array")]
static functable_constructor_ptr: unsafe extern "C" fn() = functable_constructor;
/* The address sanitizer would pad a static, and the linker refuses the padding */
#[cfg(all(target_vendor = "apple", not(feature = "disable_runtime_cpu_detection")))]
core::arch::global_asm!(
    ".section __DATA,__mod_init_func,mod_init_funcs", ".p2align 3", ".quad {}", ".text",
    sym functable_constructor
);

/* stub functions */
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
unsafe fn force_init_stub() -> c_int {
    init_functable()
}

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
unsafe fn adler32_stub(adler: u32, buf: *const u8, len: usize) -> u32 {
    FUNCTABLE_INIT_ABORT!();
    (functable.adler32)(adler, buf, len)
}

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
unsafe fn adler32_copy_stub(adler: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    FUNCTABLE_INIT_ABORT!();
    (functable.adler32_copy)(adler, dst, src, len)
}

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
unsafe fn chunkmemset_safe_stub(out: *mut u8, from: *mut u8, len: usize, left: usize) -> *mut u8 {
    FUNCTABLE_INIT_ABORT!();
    (functable.chunkmemset_safe)(out, from, len, left)
}

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
unsafe fn compare256_stub(src0: *const u8, src1: *const u8) -> u32 {
    FUNCTABLE_INIT_ABORT!();
    (functable.compare256)(src0, src1)
}

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
unsafe fn crc32_stub(crc: u32, buf: *const u8, len: usize) -> u32 {
    FUNCTABLE_INIT_ABORT!();
    (functable.crc32)(crc, buf, len)
}

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
unsafe fn crc32_copy_stub(crc: u32, dst: *mut u8, src: *const u8, len: usize) -> u32 {
    FUNCTABLE_INIT_ABORT!();
    (functable.crc32_copy)(crc, dst, src, len)
}

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
unsafe fn inflate_fast_stub(strm: &mut z_stream, state: &mut inflate_state, input: &mut inflate_input, output: &mut inflate_output) {
    FUNCTABLE_INIT_ABORT!();
    (functable.inflate_fast)(strm, state, input, output)
}

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
unsafe fn inflate_fast_safe_stub(strm: &mut z_stream, state: &mut inflate_state, input: &mut inflate_input, output: &mut inflate_output) {
    FUNCTABLE_INIT_ABORT!();
    (functable.inflate_fast_safe)(strm, state, input, output)
}

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
unsafe fn longest_match_stub(s: *mut deflate_state, cur_match: u32) -> u32 {
    FUNCTABLE_INIT_ABORT!();
    (functable.longest_match)(s, cur_match)
}

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
unsafe fn longest_match_slow_knuth_stub(s: *mut deflate_state, cur_match: u32) -> u32 {
    FUNCTABLE_INIT_ABORT!();
    (functable.longest_match_slow_knuth)(s, cur_match)
}

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
unsafe fn longest_match_slow_roll_stub(s: *mut deflate_state, cur_match: u32) -> u32 {
    FUNCTABLE_INIT_ABORT!();
    (functable.longest_match_slow_roll)(s, cur_match)
}

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
unsafe fn slide_hash_stub(s: *mut deflate_state) {
    FUNCTABLE_INIT_ABORT!();
    (functable.slide_hash)(s)
}

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
unsafe fn slide_hash_head_stub(s: *mut deflate_state) {
    FUNCTABLE_INIT_ABORT!();
    (functable.slide_hash_head)(s)
}

/* functable init */
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
const functable_init: functable_s = functable_s {
    force_init: force_init_stub,
    adler32: adler32_stub,
    adler32_copy: adler32_copy_stub,
    chunkmemset_safe: chunkmemset_safe_stub,
    compare256: compare256_stub,
    crc32: crc32_stub,
    crc32_copy: crc32_copy_stub,
    inflate_fast: inflate_fast_stub,
    inflate_fast_safe: inflate_fast_safe_stub,
    longest_match: longest_match_stub,
    longest_match_slow_knuth: longest_match_slow_knuth_stub,
    longest_match_slow_roll: longest_match_slow_roll_stub,
    slide_hash: slide_hash_stub,
    slide_hash_head: slide_hash_head_stub,
};

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
pub static mut functable: functable_s = functable_init;
