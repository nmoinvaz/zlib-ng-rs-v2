/* slide_hash_vx.rs - VX version of slide_hash for S390 processors
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;
use crate::vx_intrins::*;

#[inline]
#[target_feature(enable = "vector")]
unsafe fn slide_hash_chain(table: *mut Pos, mut entries: u32, wsize: u16) {
    let vmx_wsize: uv8hi = wsize as uv8hi * 0x00010001000100010001000100010001;
    let mut p: *mut Pos = table;

    loop {
        let (value, result): (uv8hi, uv8hi);

        value = (p as *const uv8hi).read_unaligned();
        result = vec_sub(value, vec_min(value, vmx_wsize));
        (p as *mut uv8hi).write_unaligned(result);

        p = p.add(8);
        entries -= 8;
        if entries == 0 {
            break;
        }
    }
}

pub unsafe fn slide_hash_vx(s: *mut deflate_state) {
    Assert!((*s).slide_len <= u16::MAX as u32, c"slide_len should fit in uint16_t");
    let slide: u16 = (*s).slide_len as u16;

    slide_hash_chain((*s).head, HASH_SIZE, slide);
    slide_hash_chain((*s).prev, (*s).w_size, slide);
}

pub unsafe fn slide_hash_head_vx(s: *mut deflate_state) {
    Assert!((*s).slide_len <= u16::MAX as u32, c"slide_len should fit in uint16_t");
    let slide: u16 = (*s).slide_len as u16;

    slide_hash_chain((*s).head, HASH_SIZE, slide);
}
