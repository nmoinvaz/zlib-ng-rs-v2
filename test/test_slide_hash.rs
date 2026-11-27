/* test_slide_hash.rs - slide_hash unit tests
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use std::mem::MaybeUninit;
use z::arch_functions::*;
use z::deflate::*;
use z::zutil::*;

const MAX_TEST_WSIZE: u32 = 32768;

#[inline]
fn slide_ref(val: Pos, slide: Pos) -> Pos {
    if val >= slide { val - slide } else { 0 }
}

unsafe fn slide_hash_run(func: slide_hash_func, wsize: u32, slide: u32, head_only: bool) {
    let head: *mut Pos = zng_alloc_aligned(HASH_SIZE * size_of::<Pos>() as u32, 64) as *mut Pos;
    let prev: *mut Pos = zng_alloc_aligned(MAX_TEST_WSIZE * size_of::<Pos>() as u32, 64) as *mut Pos;
    assert!(!head.is_null());
    assert!(!prev.is_null());

    for i in 0..HASH_SIZE {
        *head.add(i as usize) = i.wrapping_mul(40503) as Pos;
    }
    for i in 0..wsize {
        *prev.add(i as usize) = if head_only { 0xA55A } else { (i.wrapping_mul(25173) ^ 0x9E37) as Pos };
    }

    let mut state: MaybeUninit<deflate_state> = MaybeUninit::zeroed();
    let s: *mut deflate_state = state.as_mut_ptr();
    (*s).head = head;
    (*s).prev = prev;
    (*s).w_size = wsize;
    (*s).slide_len = slide;
    func(s);

    for i in 0..HASH_SIZE {
        assert_eq!(*head.add(i as usize), slide_ref(i.wrapping_mul(40503) as Pos, slide as Pos));
    }
    for i in 0..wsize {
        let expect: Pos = if head_only { 0xA55A } else { slide_ref((i.wrapping_mul(25173) ^ 0x9E37) as Pos, slide as Pos) };
        assert_eq!(*prev.add(i as usize), expect);
    }

    zng_free_aligned(head as *mut _);
    zng_free_aligned(prev as *mut _);
}

unsafe fn slide_hash_check(func: slide_hash_func, head_func: Option<slide_hash_func>) {
    static wsizes: [u32; 3] = [512, 4096, MAX_TEST_WSIZE];
    for wsize in wsizes {
        slide_hash_run(func, wsize, wsize, false);
        if let Some(head_func) = head_func {
            slide_hash_run(head_func, wsize, wsize, true);
        }
    }
}

macro_rules! TEST_SLIDE_HASH {
    ($name:ident, $func:expr, $head_func:expr, $support_flag:expr) => {
        #[test]
        fn $name() {
            unsafe {
                if $support_flag == 0 {
                    return;
                }
                slide_hash_check($func, $head_func);
            }
        }
    };
}

TEST_SLIDE_HASH!(c, slide_hash_c, Some(slide_hash_head_c), SLIDE_HASH_FALLBACK as i32);

#[test]
fn c_edge_cases() {
    if !SLIDE_HASH_FALLBACK {
        return;
    }
    static slides: [u32; 7] = [0, 1, 511, 28672, 32256, 32767, 32768];
    for slide in slides {
        unsafe {
            slide_hash_run(slide_hash_c, 512, slide, false);
            slide_hash_run(slide_hash_head_c, 512, slide, true);
        }
    }
}

#[cfg(feature = "disable_runtime_cpu_detection")]
TEST_SLIDE_HASH!(native, z::arch_functions::native.slide_hash, Some(z::arch_functions::native.slide_hash_head), 1);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_simd")]
TEST_SLIDE_HASH!(armv6, slide_hash_armv6, Some(slide_hash_head_armv6), test_cpu_features.arm.has_simd);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_neon")]
TEST_SLIDE_HASH!(neon, slide_hash_neon, Some(slide_hash_head_neon), test_cpu_features.arm.has_neon);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "mips_msa")]
TEST_SLIDE_HASH!(msa, slide_hash_msa, None, test_cpu_features.mips.has_msa);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "power8_vsx")]
TEST_SLIDE_HASH!(power8, slide_hash_power8, Some(slide_hash_head_power8), test_cpu_features.power.has_arch_2_07);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "ppc_vmx")]
TEST_SLIDE_HASH!(vmx, slide_hash_vmx, Some(slide_hash_head_vmx), test_cpu_features.power.has_altivec);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "s390_vx")]
TEST_SLIDE_HASH!(vx, slide_hash_vx, Some(slide_hash_head_vx), test_cpu_features.s390.has_vx);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "riscv_rvv")]
TEST_SLIDE_HASH!(rvv, slide_hash_rvv, Some(slide_hash_head_rvv), test_cpu_features.riscv.has_rvv);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_sse2")]
TEST_SLIDE_HASH!(sse2, slide_hash_sse2, Some(slide_hash_head_sse2), test_cpu_features.x86.has_sse2);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_avx2")]
TEST_SLIDE_HASH!(avx2, slide_hash_avx2, Some(slide_hash_head_avx2), test_cpu_features.x86.has_avx2);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_lsx")]
TEST_SLIDE_HASH!(lsx, slide_hash_lsx, Some(slide_hash_head_lsx), test_cpu_features.loongarch.has_lsx);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_lasx")]
TEST_SLIDE_HASH!(lasx, slide_hash_lasx, Some(slide_hash_head_lasx), test_cpu_features.loongarch.has_lasx);
