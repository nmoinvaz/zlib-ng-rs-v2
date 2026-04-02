use core::arch::asm;

/* The intrinsics of core::arch::s390x are not stable yet. A vector is the number that its register holds. */
pub type vector = u128;

#[inline]
#[target_feature(enable = "vector")]
pub unsafe fn vec_gfmsum_128(a: vector, b: vector) -> vector {
    let r: vector;
    asm!("vgfmg {r}, {a}, {b}", r = lateout(vreg) r, a = in(vreg) a, b = in(vreg) b, options(pure, nomem, nostack));
    r
}

#[inline]
#[target_feature(enable = "vector")]
pub unsafe fn vec_gfmsum_accum_128(a: vector, b: vector, c: vector) -> vector {
    let r: vector;
    asm!("vgfmag {r}, {a}, {b}, {c}", r = lateout(vreg) r, a = in(vreg) a, b = in(vreg) b, c = in(vreg) c, options(pure, nomem, nostack));
    r
}

/* Zero-extend the two rightmost words. */
#[inline]
pub fn vec_unpackl(a: vector) -> vector {
    (a >> 32 & 0xffffffff) << 64 | a & 0xffffffff
}

#[inline]
#[target_feature(enable = "vector")]
pub unsafe fn vec_min(a: vector, b: vector) -> vector {
    let r: vector;
    asm!("vmnlh {r}, {a}, {b}", r = lateout(vreg) r, a = in(vreg) a, b = in(vreg) b, options(pure, nomem, nostack));
    r
}

#[inline]
#[target_feature(enable = "vector")]
pub unsafe fn vec_sub(a: vector, b: vector) -> vector {
    let r: vector;
    asm!("vsh {r}, {a}, {b}", r = lateout(vreg) r, a = in(vreg) a, b = in(vreg) b, options(pure, nomem, nostack));
    r
}

#[allow(dead_code)]
#[inline]
#[target_feature(enable = "vector")]
pub unsafe fn vec_subs(a: vector, b: vector) -> vector {
    vec_sub(a, vec_min(a, b))
}
