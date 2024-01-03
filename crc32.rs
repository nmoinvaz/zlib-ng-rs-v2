/* crc32.rs -- crc32 folding interface
 * Copyright (C) 2021 Nathan Moinvaziri
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub const CRC32_FOLD_BUFFER_SIZE: usize = 16 * 4;
/* size_of::<__m128i>() * (4 folds) */

#[repr(C)]
#[derive(Clone, Copy)]
pub struct crc32_fold {
    pub fold: [u8; CRC32_FOLD_BUFFER_SIZE],
    pub value: u32,
}

/* a field of this type aligns the field after it to 16 bytes */
#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct align16;
