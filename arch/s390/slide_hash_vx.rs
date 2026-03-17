/* slide_hash_vx.rs - VX version of slide_hash for S390 processors
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use core::arch::asm;

/* The intrinsics of core::arch::s390x are not stable yet. A vector is the number that its register holds. */
type vector = u128;

#[inline]
#[target_feature(enable = "vector")]
unsafe fn vec_min(a: vector, b: vector) -> vector {
    let r: vector;
    asm!("vmnlh {r}, {a}, {b}", r = lateout(vreg) r, a = in(vreg) a, b = in(vreg) b, options(pure, nomem, nostack));
    r
}

#[inline]
#[target_feature(enable = "vector")]
unsafe fn vec_sub(a: vector, b: vector) -> vector {
    let r: vector;
    asm!("vsh {r}, {a}, {b}", r = lateout(vreg) r, a = in(vreg) a, b = in(vreg) b, options(pure, nomem, nostack));
    r
}

#[inline]
#[target_feature(enable = "vector")]
unsafe fn slide_hash_chain(table: *mut Pos, mut entries: u32, wsize: u16) {
    let vmx_wsize: vector = wsize as vector * 0x00010001000100010001000100010001;
    let mut p: *mut Pos = table;

    loop {
        let (value, result): (vector, vector);

        value = (p as *const vector).read_unaligned();
        result = vec_sub(value, vec_min(value, vmx_wsize));
        (p as *mut vector).write_unaligned(result);

        p = p.add(8);
        entries -= 8;
        if entries == 0 {
            break;
        }
    }
}

pub unsafe fn slide_hash_vx(s: *mut deflate_state) {
    Assert!((*s).w_size <= u16::MAX as u32, c"w_size should fit in uint16_t");
    let wsize: u16 = (*s).w_size as u16;

    slide_hash_chain((*s).head, HASH_SIZE, wsize);
    slide_hash_chain((*s).prev, wsize as u32, wsize);
}
