/* Optimized slide_hash for PowerPC processors
 * Copyright (C) 2017-2021 Mika T. Lindqvist <postmaster@raasu.org>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

macro_rules! slide_ppc_tpl {
    ($SLIDE_PPC:ident) => {
        #[repr(align(16))]
        struct aligned16<T>(T);

        #[inline]
        unsafe fn slide_hash_chain(table: *mut Pos, entries: u32, wsize: u16) {
            let vmx_wsize: aligned16<[u16; 8]> = aligned16([wsize; 8]);

            asm!(
                "lvx 1, 0, {vmx_wsize}",
                "mtctr {chunks}",
                "2:",
                "lvx 0, 0, {p}",
                "vsubuhs 0, 0, 1",
                "stvx 0, 0, {p}",
                "addi {p}, {p}, 16",
                "bdnz 2b",
                vmx_wsize = in(reg) &raw const vmx_wsize,
                chunks = in(reg) entries as usize / 8,
                p = inout(reg_nonzero) table => _,
                out("v0") _,
                out("v1") _,
                out("ctr") _,
                options(nostack),
            );
        }

        pub unsafe fn $SLIDE_PPC(s: *mut deflate_state) {
            Assert!((*s).w_size <= u16::MAX as u32, c"w_size should fit in uint16_t");
            let wsize: u16 = (*s).w_size as u16;

            slide_hash_chain((*s).head, HASH_SIZE, wsize);
            slide_hash_chain((*s).prev, wsize as u32, wsize);
        }
    };
}
pub(crate) use slide_ppc_tpl;
