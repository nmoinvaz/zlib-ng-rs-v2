/* Optimized slide_hash for PowerPC processors
 * Copyright (C) 2017-2021 Mika T. Lindqvist <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

macro_rules! slide_ppc_tpl {
    ($SLIDE_PPC:ident, $SLIDE_PPC_HEAD:ident) => {
        #[repr(align(16))]
        struct aligned16<T>(T);

        #[inline]
        unsafe fn slide_hash_chain(table: *mut Pos, entries: u32, wsize: u16) {
            let vmx_wsize: aligned16<[u16; 8]> = aligned16([wsize; 8]);

            asm!(
                "lvx 1, 0, {vmx_wsize}",
                "mtctr {chunks}",
                "2:",
                /* Do the pointer arithmetic early to hopefully overlap the vector unit */
                "mr {q}, {p}",
                "addi {p}, {p}, 64",
                "lvx 0, 0, {q}",
                "lvx 2, {q}, {i16}",
                "lvx 3, {q}, {i32}",
                "lvx 4, {q}, {i48}",
                "vsubuhs 0, 0, 1",
                "vsubuhs 2, 2, 1",
                "vsubuhs 3, 3, 1",
                "vsubuhs 4, 4, 1",
                "stvx 0, 0, {q}",
                "stvx 2, {q}, {i16}",
                "stvx 3, {q}, {i32}",
                "stvx 4, {q}, {i48}",
                "bdnz 2b",
                vmx_wsize = in(reg) &raw const vmx_wsize,
                chunks = in(reg) entries as usize / 32,
                i16 = in(reg) 16_usize,
                i32 = in(reg) 32_usize,
                i48 = in(reg) 48_usize,
                p = inout(reg_nonzero) table => _,
                q = out(reg_nonzero) _,
                out("v0") _,
                out("v1") _,
                out("v2") _,
                out("v3") _,
                out("v4") _,
                out("ctr") _,
                options(nostack),
            );
        }

        pub unsafe fn $SLIDE_PPC(s: *mut deflate_state) {
            Assert!((*s).slide_len <= u16::MAX as u32, c"slide_len should fit in uint16_t");
            let slide: u16 = (*s).slide_len as u16;

            slide_hash_chain((*s).head, HASH_SIZE, slide);
            slide_hash_chain((*s).prev, (*s).w_size, slide);
        }

        pub unsafe fn $SLIDE_PPC_HEAD(s: *mut deflate_state) {
            Assert!((*s).slide_len <= u16::MAX as u32, c"slide_len should fit in uint16_t");
            let slide: u16 = (*s).slide_len as u16;
            slide_hash_chain((*s).head, HASH_SIZE, slide);
        }
    };
}
pub(crate) use slide_ppc_tpl;
