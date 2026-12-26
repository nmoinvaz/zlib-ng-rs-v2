/* slide_hash.rs -- slide hash table C implementation
 *
 * Copyright (C) 1995-2024 Jean-loup Gailly and Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use crate::deflate::*;

/* WebAssembly has native 64-bit integer ops even on wasm32. */
#[cfg(any(target_pointer_width = "64", target_family = "wasm"))]
type slide_word_t = u64;
#[cfg(not(any(target_pointer_width = "64", target_family = "wasm")))]
type slide_word_t = u32;
const SLIDE_SWAR_MSB: slide_word_t = 0x8000800080008000_u64 as slide_word_t;
const SLIDE_SWAR_REP: slide_word_t = 0x0001000100010001_u64 as slide_word_t;
const SLIDE_WORD_ENTRIES: u32 = (size_of::<slide_word_t>() / size_of::<Pos>()) as u32;

#[inline(always)]
unsafe fn slide_load(ptr: *mut Pos) -> slide_word_t {
    *(HINT_ALIGNED!(ptr, size_of::<slide_word_t>()) as *mut slide_word_t)
}

#[inline(always)]
unsafe fn slide_store(ptr: *mut Pos, word: slide_word_t) {
    *(HINT_ALIGNED!(ptr, size_of::<slide_word_t>()) as *mut slide_word_t) = word;
}

/* Turn each entry's bit-15 flag (0x8000 or 0x0000) into a 15-bit mask (0x7FFF or 0x0000). */
#[inline(always)]
fn slide_mask_low15(flags: slide_word_t) -> slide_word_t {
    flags - (flags >> 15)
}

/* Subtract 32768 with unsigned saturation across all 16-bit entries in a word. */
#[inline(always)]
fn slide_swar_32k(word: slide_word_t) -> slide_word_t {
    let keep: slide_word_t = word & SLIDE_SWAR_MSB;
    word & slide_mask_low15(keep)
}

/* Subtract wsize < 32768 with unsigned saturation across all 16-bit entries in a word. */
#[inline(always)]
fn slide_swar_lt32k(word: slide_word_t, slide_word: slide_word_t) -> slide_word_t {
    let diff: slide_word_t = (word | SLIDE_SWAR_MSB) - slide_word;
    let keep: slide_word_t = (word | diff) & SLIDE_SWAR_MSB;
    let mask: slide_word_t = slide_mask_low15(keep) | (word & SLIDE_SWAR_MSB);
    diff & mask
}

/* Slide the hash table when sliding the window down, two words at a time.
 * Kept out of line so Clang does not duplicate the loops at all three call sites. */
#[inline(never)]
unsafe fn slide_hash_c_chain(mut table: *mut Pos, mut entries: u32, wsize: Pos) {
    Assert!(table as usize & (size_of::<slide_word_t>() - 1) == 0, c"table must be word aligned");
    Assert!(entries > 0 && entries % (2 * SLIDE_WORD_ENTRIES) == 0, c"hash table size err");
    Assert!(wsize <= 32768, c"slide_len should not exceed 32768");

    table = HINT_ALIGNED!(table, size_of::<slide_word_t>());
    if wsize == 32768 {
        loop {
            let word0: slide_word_t = slide_load(table);
            let word1: slide_word_t = slide_load(table.add(SLIDE_WORD_ENTRIES as usize));
            slide_store(table, slide_swar_32k(word0));
            slide_store(table.add(SLIDE_WORD_ENTRIES as usize), slide_swar_32k(word1));
            table = table.add(2 * SLIDE_WORD_ENTRIES as usize);
            entries -= 2 * SLIDE_WORD_ENTRIES;
            if entries == 0 {
                break;
            }
        }
    } else {
        let slide_word: slide_word_t = wsize as slide_word_t * SLIDE_SWAR_REP;
        loop {
            let word0: slide_word_t = slide_load(table);
            let word1: slide_word_t = slide_load(table.add(SLIDE_WORD_ENTRIES as usize));
            slide_store(table, slide_swar_lt32k(word0, slide_word));
            slide_store(table.add(SLIDE_WORD_ENTRIES as usize), slide_swar_lt32k(word1, slide_word));
            table = table.add(2 * SLIDE_WORD_ENTRIES as usize);
            entries -= 2 * SLIDE_WORD_ENTRIES;
            if entries == 0 {
                break;
            }
        }
    }
}

pub unsafe fn slide_hash_c(s: *mut deflate_state) {
    Assert!((*s).slide_len <= 32768, c"slide_len should not exceed 32768");
    let slide: Pos = (*s).slide_len as Pos;

    slide_hash_c_chain((*s).head, HASH_SIZE, slide);
    slide_hash_c_chain((*s).prev, (*s).w_size, slide);
}

pub unsafe fn slide_hash_head_c(s: *mut deflate_state) {
    Assert!((*s).slide_len <= 32768, c"slide_len should not exceed 32768");
    let slide: Pos = (*s).slide_len as Pos;

    slide_hash_c_chain((*s).head, HASH_SIZE, slide);
}
