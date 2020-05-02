/*
 * The deflate_quick deflate strategy, designed to be used when cycles are
 * at a premium.
 *
 * Copyright (C) 2013 Intel Corporation. All rights reserved.
 * Authors:
 *  Wajdi Feghali   <wajdi.k.feghali@intel.com>
 *  Jim Guilford    <james.guilford@intel.com>
 *  Vinodh Gopal    <vinodh.gopal@intel.com>
 *     Erdinc Ozturk   <erdinc.ozturk@intel.com>
 *  Jim Kukunas     <james.t.kukunas@linux.intel.com>
 *
 * Portions are Copyright (C) 2016 12Sided Technology, LLC.
 * Author:
 *  Phil Vachon     <pvachon@12sidedtech.com>
 *
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::block_state::*;
use crate::deflate::*;
use crate::functable::*;
use crate::trees::*;
use crate::trees_emit::*;
use crate::zutil::*;
use core::arch::asm;
use core::ffi::{c_int, c_uchar, c_uint, c_ulong};

macro_rules! compare258_asm {
    ($ax:tt, $cx:tt, $dx:tt, $src0:expr, $src1:expr) => {{
        let mut ax: isize = 16;
        asm!(
            "2:",
            concat!("movdqu {xmm_src0}, [{src0} + ", $ax, " - 16]"),
            concat!("pcmpestri {xmm_src0}, [{src1} + ", $ax, " - 16], 0x18"),
            "jc 3f",
            concat!("add ", $ax, ", 16"),

            concat!("movdqu {xmm_src0}, [{src0} + ", $ax, " - 16]"),
            concat!("pcmpestri {xmm_src0}, [{src1} + ", $ax, " - 16], 0x18"),
            "jc 3f",
            concat!("add ", $ax, ", 16"),

            concat!("cmp ", $ax, ", 256 + 16"),
            "jb 2b",

            concat!("movzx ", $dx, ", word ptr [{src0} + ", $ax, " - 16]"),
            concat!("xor dx, [{src1} + ", $ax, " - 16]"),
            "jnz 4f",

            concat!("add ", $ax, ", 2"),
            "jmp 5f",
            "4:",
            concat!("rep bsf ", $cx, ", ", $dx),
            concat!("shr ", $cx, ", 3"),
            "3:",
            concat!("add ", $ax, ", ", $cx),
            "5:",
            src0 = in(reg) $src0,
            src1 = in(reg) $src1,
            xmm_src0 = out(xmm_reg) _,
            inout($ax) ax,
            inout($dx) 16_isize => _,
            out($cx) _,
            options(nostack, readonly),
        );
        ax - 16
    }};
}

unsafe fn compare258(src0: *const c_uchar, src1: *const c_uchar) -> isize {
    #[cfg(target_arch = "x86")]
    return compare258_asm!("eax", "ecx", "edx", src0, src1);
    #[cfg(target_arch = "x86_64")]
    return compare258_asm!("rax", "rcx", "rdx", src0, src1);
}

pub unsafe fn deflate_quick(s: *mut deflate_state, flush: c_int) -> block_state {
    let mut hash_head: IPos;
    let (mut dist, mut match_len): (c_uint, c_uint);
    let mut last: c_int;

    if (*s).block_open == 0 {
        last = if flush == Z_FINISH { 1 } else { 0 };
        zng_tr_emit_tree(s, STATIC_TREES, last);
    }

    'main: loop {
        'next: {
            if (*s).pending as c_ulong + 4 >= (*s).pending_buf_size {
                flush_pending((*s).strm);
                if (*(*s).strm).avail_in == 0 && flush != Z_FINISH {
                    return need_more;
                }
            }

            if (*s).lookahead < MIN_LOOKAHEAD {
                fill_window(s);
                if (*s).lookahead < MIN_LOOKAHEAD && flush == Z_NO_FLUSH {
                    zng_tr_emit_end_block(s, &raw const static_ltree as *const ct_data, 0);
                    (*s).block_start = (*s).strstart as core::ffi::c_long;
                    flush_pending((*s).strm);
                    return need_more;
                }
                if (*s).lookahead == 0 {
                    break 'main;
                }
            }

            if (*s).lookahead >= MIN_MATCH {
                hash_head = (functable.get().quick_insert_string)(s, (*s).strstart as Pos) as IPos;
                dist = (*s).strstart.wrapping_sub(hash_head);

                if dist > 0 && dist - 1 < (*s).w_size - 1 {
                    match_len = compare258((*s).window.add((*s).strstart as usize),
                                           (*s).window.add(hash_head as usize)) as c_uint;

                    if match_len >= MIN_MATCH {
                        if match_len > (*s).lookahead {
                            match_len = (*s).lookahead;
                        }

                        if match_len > MAX_MATCH {
                            match_len = MAX_MATCH;
                        }

                        zng_tr_emit_dist(s, &raw const static_ltree as *const ct_data, &raw const static_dtree as *const ct_data,
                                         match_len - MIN_MATCH, dist);
                        (*s).lookahead -= match_len;
                        (*s).strstart += match_len;
                        break 'next;
                    }
                }
            }

            zng_tr_emit_lit(s, &raw const static_ltree as *const ct_data, *(*s).window.add((*s).strstart as usize) as c_uint);
            (*s).strstart += 1;
            (*s).lookahead -= 1;
        }
        if (*(*s).strm).avail_out == 0 {
            break;
        }
    }

    if (*(*s).strm).avail_out == 0 && flush != Z_FINISH {
        return need_more;
    }

    (*s).insert = if (*s).strstart < MIN_MATCH - 1 { (*s).strstart } else { MIN_MATCH - 1 };

    last = if flush == Z_FINISH { 1 } else { 0 };
    zng_tr_emit_end_block(s, &raw const static_ltree as *const ct_data, last);
    (*s).block_start = (*s).strstart as core::ffi::c_long;
    flush_pending((*s).strm);

    if last != 0 {
        if (*(*s).strm).avail_out == 0 {
            return if (*(*s).strm).avail_in == 0 { finish_started } else { need_more };
        } else {
            return finish_done;
        }
    }

    block_done
}
