use core::arch::asm;

/* The intrinsics of core::arch::s390x are not stable yet. A vector is the number that its register holds. */
pub type uv16qi = u128;
pub type uv8hi = u128;
pub type uv4si = u128;
pub type uv2di = u128;

pub const fn uv2di(a: u64, b: u64) -> uv2di {
    (a as u128) << 64 | b as u128
}

#[inline]
#[target_feature(enable = "vector")]
pub unsafe fn vec_gfmsum_128(a: uv2di, b: uv2di) -> uv16qi {
    let r: uv16qi;
    asm!("vgfmg {r}, {a}, {b}", r = lateout(vreg) r, a = in(vreg) a, b = in(vreg) b, options(pure, nomem, nostack));
    r
}

#[inline]
#[target_feature(enable = "vector")]
pub unsafe fn vec_gfmsum_accum_128(a: uv2di, b: uv2di, c: uv16qi) -> uv16qi {
    let r: uv16qi;
    asm!("vgfmag {r}, {a}, {b}, {c}", r = lateout(vreg) r, a = in(vreg) a, b = in(vreg) b, c = in(vreg) c, options(pure, nomem, nostack));
    r
}

/* Zero-extend the two rightmost words. */
#[inline]
pub fn vec_unpackl(a: uv4si) -> uv2di {
    uv2di((a >> 32) as u32 as u64, a as u32 as u64)
}

#[inline]
#[target_feature(enable = "vector")]
pub unsafe fn vec_min(a: uv8hi, b: uv8hi) -> uv8hi {
    let r: uv8hi;
    asm!("vmnlh {r}, {a}, {b}", r = lateout(vreg) r, a = in(vreg) a, b = in(vreg) b, options(pure, nomem, nostack));
    r
}

#[inline]
#[target_feature(enable = "vector")]
pub unsafe fn vec_sub(a: uv8hi, b: uv8hi) -> uv8hi {
    let r: uv8hi;
    asm!("vsh {r}, {a}, {b}", r = lateout(vreg) r, a = in(vreg) a, b = in(vreg) b, options(pure, nomem, nostack));
    r
}

#[allow(dead_code)]
#[inline]
#[target_feature(enable = "vector")]
pub unsafe fn vec_subs(a: uv8hi, b: uv8hi) -> uv8hi {
    vec_sub(a, vec_min(a, b))
}
