use crate::arch_functions::crc32_braid_internal;
use crate::crc32::*;
use crate::crc32_braid_p::{ZSWAPWORD, z_word_t};
use crate::crc32_braid_tbl::crc_table;
use crate::zbuild::OPTIMAL_CMP;
#[cfg(target_os = "emscripten")]
use crate::zutil_p::*;
use core::ptr::copy_nonoverlapping;

/* Implement Chorba algorithm from https://arxiv.org/abs/2412.16398 */
const bitbuffersizebytes: usize = 16 * 1024 * size_of::<z_word_t>();
const bitbuffersizezwords: usize = bitbuffersizebytes / size_of::<z_word_t>();
const bitbuffersizeqwords: usize = bitbuffersizebytes / size_of::<u64>();

#[repr(align(16))]
struct aligned16<T>(T);

/**
 * Implements the Chorba algorithm for CRC32 computation (https://arxiv.org/abs/2412.16398).
 *
 * This implementation processes data in three phases:
 * 1. Initial pass: Zeros out bitbuffer
 * 2. Intermediate pass: Processes half the values
 * 3. Main pass: Processes remaining data
 *
 * @param crc Initial CRC value
 * @param input Input data buffer
 * @param len Length of input data
 * @return Computed CRC32 value
 *
 * @note Requires minimum input size of 118960 + 512 bytes
 * @note Uses 128KB temporary buffer
 */
pub unsafe fn crc32_chorba_118960_nondestructive(mut crc: u32, input: *const z_word_t, len: usize) -> u32 {
    #[cfg(target_os = "emscripten")]
    let bitbuffer = &mut *(zng_alloc(bitbuffersizebytes) as *mut [z_word_t; bitbuffersizezwords]);
    #[cfg(not(target_os = "emscripten"))]
    let bitbuffer = &mut aligned16([0 as z_word_t; bitbuffersizezwords]).0;

    let mut i: usize = 0;

    let mut next1: z_word_t = if cfg!(target_endian = "little") { crc as z_word_t } else { ZSWAPWORD!(crc as z_word_t) };

    let mut next2: z_word_t = 0;
    let mut next3: z_word_t = 0;
    let mut next4: z_word_t = 0;
    let mut next5: z_word_t = 0;
    let mut next6: z_word_t = 0;
    let mut next7: z_word_t = 0;
    let mut next8: z_word_t = 0;
    let mut next9: z_word_t = 0;
    let mut next10: z_word_t = 0;
    let mut next11: z_word_t = 0;
    let mut next12: z_word_t = 0;
    let mut next13: z_word_t = 0;
    let mut next14: z_word_t = 0;
    let mut next15: z_word_t = 0;
    let mut next16: z_word_t = 0;
    let mut next17: z_word_t = 0;
    let mut next18: z_word_t = 0;
    let mut next19: z_word_t = 0;
    let mut next20: z_word_t = 0;
    let mut next21: z_word_t = 0;
    let mut next22: z_word_t = 0;
    crc = 0;

    // do a first pass to zero out bitbuffer
    while i < (14848 * size_of::<z_word_t>()) {
        let (in1, in2, in3, in4, in5, in6, in7, in8);
        let (in9, in10, in11, in12, in13, in14, in15, in16);
        let (in17, in18, in19, in20, in21, in22, in23, in24);
        let (in25, in26, in27, in28, in29, in30, in31, in32);
        let outoffset1: usize = ((i / size_of::<z_word_t>()) + 14848) % bitbuffersizezwords;
        let outoffset2: usize = ((i / size_of::<z_word_t>()) + 14880) % bitbuffersizezwords;

        in1 = *input.add(i / size_of::<z_word_t>() + 0) ^ next1;
        in2 = *input.add(i / size_of::<z_word_t>() + 1) ^ next2;
        in3 = *input.add(i / size_of::<z_word_t>() + 2) ^ next3;
        in4 = *input.add(i / size_of::<z_word_t>() + 3) ^ next4;
        in5 = *input.add(i / size_of::<z_word_t>() + 4) ^ next5;
        in6 = *input.add(i / size_of::<z_word_t>() + 5) ^ next6;
        in7 = *input.add(i / size_of::<z_word_t>() + 6) ^ next7;
        in8 = *input.add(i / size_of::<z_word_t>() + 7) ^ next8 ^ in1;
        in9 = *input.add(i / size_of::<z_word_t>() + 8) ^ next9 ^ in2;
        in10 = *input.add(i / size_of::<z_word_t>() + 9) ^ next10 ^ in3;
        in11 = *input.add(i / size_of::<z_word_t>() + 10) ^ next11 ^ in4;
        in12 = *input.add(i / size_of::<z_word_t>() + 11) ^ next12 ^ in1 ^ in5;
        in13 = *input.add(i / size_of::<z_word_t>() + 12) ^ next13 ^ in2 ^ in6;
        in14 = *input.add(i / size_of::<z_word_t>() + 13) ^ next14 ^ in3 ^ in7;
        in15 = *input.add(i / size_of::<z_word_t>() + 14) ^ next15 ^ in4 ^ in8;
        in16 = *input.add(i / size_of::<z_word_t>() + 15) ^ next16 ^ in5 ^ in9;
        in17 = *input.add(i / size_of::<z_word_t>() + 16) ^ next17 ^ in6 ^ in10;
        in18 = *input.add(i / size_of::<z_word_t>() + 17) ^ next18 ^ in7 ^ in11;
        in19 = *input.add(i / size_of::<z_word_t>() + 18) ^ next19 ^ in8 ^ in12;
        in20 = *input.add(i / size_of::<z_word_t>() + 19) ^ next20 ^ in9 ^ in13;
        in21 = *input.add(i / size_of::<z_word_t>() + 20) ^ next21 ^ in10 ^ in14;
        in22 = *input.add(i / size_of::<z_word_t>() + 21) ^ next22 ^ in11 ^ in15;
        in23 = *input.add(i / size_of::<z_word_t>() + 22) ^ in1 ^ in12 ^ in16;
        in24 = *input.add(i / size_of::<z_word_t>() + 23) ^ in2 ^ in13 ^ in17;
        in25 = *input.add(i / size_of::<z_word_t>() + 24) ^ in3 ^ in14 ^ in18;
        in26 = *input.add(i / size_of::<z_word_t>() + 25) ^ in4 ^ in15 ^ in19;
        in27 = *input.add(i / size_of::<z_word_t>() + 26) ^ in5 ^ in16 ^ in20;
        in28 = *input.add(i / size_of::<z_word_t>() + 27) ^ in6 ^ in17 ^ in21;
        in29 = *input.add(i / size_of::<z_word_t>() + 28) ^ in7 ^ in18 ^ in22;
        in30 = *input.add(i / size_of::<z_word_t>() + 29) ^ in8 ^ in19 ^ in23;
        in31 = *input.add(i / size_of::<z_word_t>() + 30) ^ in9 ^ in20 ^ in24;
        in32 = *input.add(i / size_of::<z_word_t>() + 31) ^ in10 ^ in21 ^ in25;

        next1 = in11 ^ in22 ^ in26;
        next2 = in12 ^ in23 ^ in27;
        next3 = in13 ^ in24 ^ in28;
        next4 = in14 ^ in25 ^ in29;
        next5 = in15 ^ in26 ^ in30;
        next6 = in16 ^ in27 ^ in31;
        next7 = in17 ^ in28 ^ in32;
        next8 = in18 ^ in29;
        next9 = in19 ^ in30;
        next10 = in20 ^ in31;
        next11 = in21 ^ in32;
        next12 = in22;
        next13 = in23;
        next14 = in24;
        next15 = in25;
        next16 = in26;
        next17 = in27;
        next18 = in28;
        next19 = in29;
        next20 = in30;
        next21 = in31;
        next22 = in32;

        bitbuffer[outoffset1 + 22] = in1;
        bitbuffer[outoffset1 + 23] = in2;
        bitbuffer[outoffset1 + 24] = in3;
        bitbuffer[outoffset1 + 25] = in4;
        bitbuffer[outoffset1 + 26] = in5;
        bitbuffer[outoffset1 + 27] = in6;
        bitbuffer[outoffset1 + 28] = in7;
        bitbuffer[outoffset1 + 29] = in8;
        bitbuffer[outoffset1 + 30] = in9;
        bitbuffer[outoffset1 + 31] = in10;
        bitbuffer[outoffset2 + 0] = in11;
        bitbuffer[outoffset2 + 1] = in12;
        bitbuffer[outoffset2 + 2] = in13;
        bitbuffer[outoffset2 + 3] = in14;
        bitbuffer[outoffset2 + 4] = in15;
        bitbuffer[outoffset2 + 5] = in16;
        bitbuffer[outoffset2 + 6] = in17;
        bitbuffer[outoffset2 + 7] = in18;
        bitbuffer[outoffset2 + 8] = in19;
        bitbuffer[outoffset2 + 9] = in20;
        bitbuffer[outoffset2 + 10] = in21;
        bitbuffer[outoffset2 + 11] = in22;
        bitbuffer[outoffset2 + 12] = in23;
        bitbuffer[outoffset2 + 13] = in24;
        bitbuffer[outoffset2 + 14] = in25;
        bitbuffer[outoffset2 + 15] = in26;
        bitbuffer[outoffset2 + 16] = in27;
        bitbuffer[outoffset2 + 17] = in28;
        bitbuffer[outoffset2 + 18] = in29;
        bitbuffer[outoffset2 + 19] = in30;
        bitbuffer[outoffset2 + 20] = in31;
        bitbuffer[outoffset2 + 21] = in32;
        i += 32 * size_of::<z_word_t>();
    }

    // one intermediate pass where we pull half the values
    while i < (14880 * size_of::<z_word_t>()) {
        let (in1, in2, in3, in4, in5, in6, in7, in8);
        let (in9, in10, in11, in12, in13, in14, in15, in16);
        let (in17, in18, in19, in20, in21, in22, in23, in24);
        let (in25, in26, in27, in28, in29, in30, in31, in32);
        let inoffset: usize = (i / size_of::<z_word_t>()) % bitbuffersizezwords;
        let outoffset1: usize = ((i / size_of::<z_word_t>()) + 14848) % bitbuffersizezwords;
        let outoffset2: usize = ((i / size_of::<z_word_t>()) + 14880) % bitbuffersizezwords;

        in1 = *input.add(i / size_of::<z_word_t>() + 0) ^ next1;
        in2 = *input.add(i / size_of::<z_word_t>() + 1) ^ next2;
        in3 = *input.add(i / size_of::<z_word_t>() + 2) ^ next3;
        in4 = *input.add(i / size_of::<z_word_t>() + 3) ^ next4;
        in5 = *input.add(i / size_of::<z_word_t>() + 4) ^ next5;
        in6 = *input.add(i / size_of::<z_word_t>() + 5) ^ next6;
        in7 = *input.add(i / size_of::<z_word_t>() + 6) ^ next7;
        in8 = *input.add(i / size_of::<z_word_t>() + 7) ^ next8 ^ in1;
        in9 = *input.add(i / size_of::<z_word_t>() + 8) ^ next9 ^ in2;
        in10 = *input.add(i / size_of::<z_word_t>() + 9) ^ next10 ^ in3;
        in11 = *input.add(i / size_of::<z_word_t>() + 10) ^ next11 ^ in4;
        in12 = *input.add(i / size_of::<z_word_t>() + 11) ^ next12 ^ in1 ^ in5;
        in13 = *input.add(i / size_of::<z_word_t>() + 12) ^ next13 ^ in2 ^ in6;
        in14 = *input.add(i / size_of::<z_word_t>() + 13) ^ next14 ^ in3 ^ in7;
        in15 = *input.add(i / size_of::<z_word_t>() + 14) ^ next15 ^ in4 ^ in8;
        in16 = *input.add(i / size_of::<z_word_t>() + 15) ^ next16 ^ in5 ^ in9;
        in17 = *input.add(i / size_of::<z_word_t>() + 16) ^ next17 ^ in6 ^ in10;
        in18 = *input.add(i / size_of::<z_word_t>() + 17) ^ next18 ^ in7 ^ in11;
        in19 = *input.add(i / size_of::<z_word_t>() + 18) ^ next19 ^ in8 ^ in12;
        in20 = *input.add(i / size_of::<z_word_t>() + 19) ^ next20 ^ in9 ^ in13;
        in21 = *input.add(i / size_of::<z_word_t>() + 20) ^ next21 ^ in10 ^ in14;
        in22 = *input.add(i / size_of::<z_word_t>() + 21) ^ next22 ^ in11 ^ in15;
        in23 = *input.add(i / size_of::<z_word_t>() + 22) ^ in1 ^ in12 ^ in16 ^ bitbuffer[inoffset + 22];
        in24 = *input.add(i / size_of::<z_word_t>() + 23) ^ in2 ^ in13 ^ in17 ^ bitbuffer[inoffset + 23];
        in25 = *input.add(i / size_of::<z_word_t>() + 24) ^ in3 ^ in14 ^ in18 ^ bitbuffer[inoffset + 24];
        in26 = *input.add(i / size_of::<z_word_t>() + 25) ^ in4 ^ in15 ^ in19 ^ bitbuffer[inoffset + 25];
        in27 = *input.add(i / size_of::<z_word_t>() + 26) ^ in5 ^ in16 ^ in20 ^ bitbuffer[inoffset + 26];
        in28 = *input.add(i / size_of::<z_word_t>() + 27) ^ in6 ^ in17 ^ in21 ^ bitbuffer[inoffset + 27];
        in29 = *input.add(i / size_of::<z_word_t>() + 28) ^ in7 ^ in18 ^ in22 ^ bitbuffer[inoffset + 28];
        in30 = *input.add(i / size_of::<z_word_t>() + 29) ^ in8 ^ in19 ^ in23 ^ bitbuffer[inoffset + 29];
        in31 = *input.add(i / size_of::<z_word_t>() + 30) ^ in9 ^ in20 ^ in24 ^ bitbuffer[inoffset + 30];
        in32 = *input.add(i / size_of::<z_word_t>() + 31) ^ in10 ^ in21 ^ in25 ^ bitbuffer[inoffset + 31];

        next1 = in11 ^ in22 ^ in26;
        next2 = in12 ^ in23 ^ in27;
        next3 = in13 ^ in24 ^ in28;
        next4 = in14 ^ in25 ^ in29;
        next5 = in15 ^ in26 ^ in30;
        next6 = in16 ^ in27 ^ in31;
        next7 = in17 ^ in28 ^ in32;
        next8 = in18 ^ in29;
        next9 = in19 ^ in30;
        next10 = in20 ^ in31;
        next11 = in21 ^ in32;
        next12 = in22;
        next13 = in23;
        next14 = in24;
        next15 = in25;
        next16 = in26;
        next17 = in27;
        next18 = in28;
        next19 = in29;
        next20 = in30;
        next21 = in31;
        next22 = in32;

        bitbuffer[outoffset1 + 22] = in1;
        bitbuffer[outoffset1 + 23] = in2;
        bitbuffer[outoffset1 + 24] = in3;
        bitbuffer[outoffset1 + 25] = in4;
        bitbuffer[outoffset1 + 26] = in5;
        bitbuffer[outoffset1 + 27] = in6;
        bitbuffer[outoffset1 + 28] = in7;
        bitbuffer[outoffset1 + 29] = in8;
        bitbuffer[outoffset1 + 30] = in9;
        bitbuffer[outoffset1 + 31] = in10;
        bitbuffer[outoffset2 + 0] = in11;
        bitbuffer[outoffset2 + 1] = in12;
        bitbuffer[outoffset2 + 2] = in13;
        bitbuffer[outoffset2 + 3] = in14;
        bitbuffer[outoffset2 + 4] = in15;
        bitbuffer[outoffset2 + 5] = in16;
        bitbuffer[outoffset2 + 6] = in17;
        bitbuffer[outoffset2 + 7] = in18;
        bitbuffer[outoffset2 + 8] = in19;
        bitbuffer[outoffset2 + 9] = in20;
        bitbuffer[outoffset2 + 10] = in21;
        bitbuffer[outoffset2 + 11] = in22;
        bitbuffer[outoffset2 + 12] = in23;
        bitbuffer[outoffset2 + 13] = in24;
        bitbuffer[outoffset2 + 14] = in25;
        bitbuffer[outoffset2 + 15] = in26;
        bitbuffer[outoffset2 + 16] = in27;
        bitbuffer[outoffset2 + 17] = in28;
        bitbuffer[outoffset2 + 18] = in29;
        bitbuffer[outoffset2 + 19] = in30;
        bitbuffer[outoffset2 + 20] = in31;
        bitbuffer[outoffset2 + 21] = in32;
        i += 32 * size_of::<z_word_t>();
    }

    while (i + (14870 + 64) * size_of::<z_word_t>()) < len {
        let (in1, in2, in3, in4, in5, in6, in7, in8);
        let (in9, in10, in11, in12, in13, in14, in15, in16);
        let (in17, in18, in19, in20, in21, in22, in23, in24);
        let (in25, in26, in27, in28, in29, in30, in31, in32);
        let inoffset: usize = (i / size_of::<z_word_t>()) % bitbuffersizezwords;
        let outoffset1: usize = ((i / size_of::<z_word_t>()) + 14848) % bitbuffersizezwords;
        let outoffset2: usize = ((i / size_of::<z_word_t>()) + 14880) % bitbuffersizezwords;

        in1 = *input.add(i / size_of::<z_word_t>() + 0) ^ next1 ^ bitbuffer[inoffset + 0];
        in2 = *input.add(i / size_of::<z_word_t>() + 1) ^ next2 ^ bitbuffer[inoffset + 1];
        in3 = *input.add(i / size_of::<z_word_t>() + 2) ^ next3 ^ bitbuffer[inoffset + 2];
        in4 = *input.add(i / size_of::<z_word_t>() + 3) ^ next4 ^ bitbuffer[inoffset + 3];
        in5 = *input.add(i / size_of::<z_word_t>() + 4) ^ next5 ^ bitbuffer[inoffset + 4];
        in6 = *input.add(i / size_of::<z_word_t>() + 5) ^ next6 ^ bitbuffer[inoffset + 5];
        in7 = *input.add(i / size_of::<z_word_t>() + 6) ^ next7 ^ bitbuffer[inoffset + 6];
        in8 = *input.add(i / size_of::<z_word_t>() + 7) ^ next8 ^ in1 ^ bitbuffer[inoffset + 7];
        in9 = *input.add(i / size_of::<z_word_t>() + 8) ^ next9 ^ in2 ^ bitbuffer[inoffset + 8];
        in10 = *input.add(i / size_of::<z_word_t>() + 9) ^ next10 ^ in3 ^ bitbuffer[inoffset + 9];
        in11 = *input.add(i / size_of::<z_word_t>() + 10) ^ next11 ^ in4 ^ bitbuffer[inoffset + 10];
        in12 = *input.add(i / size_of::<z_word_t>() + 11) ^ next12 ^ in1 ^ in5 ^ bitbuffer[inoffset + 11];
        in13 = *input.add(i / size_of::<z_word_t>() + 12) ^ next13 ^ in2 ^ in6 ^ bitbuffer[inoffset + 12];
        in14 = *input.add(i / size_of::<z_word_t>() + 13) ^ next14 ^ in3 ^ in7 ^ bitbuffer[inoffset + 13];
        in15 = *input.add(i / size_of::<z_word_t>() + 14) ^ next15 ^ in4 ^ in8 ^ bitbuffer[inoffset + 14];
        in16 = *input.add(i / size_of::<z_word_t>() + 15) ^ next16 ^ in5 ^ in9 ^ bitbuffer[inoffset + 15];
        in17 = *input.add(i / size_of::<z_word_t>() + 16) ^ next17 ^ in6 ^ in10 ^ bitbuffer[inoffset + 16];
        in18 = *input.add(i / size_of::<z_word_t>() + 17) ^ next18 ^ in7 ^ in11 ^ bitbuffer[inoffset + 17];
        in19 = *input.add(i / size_of::<z_word_t>() + 18) ^ next19 ^ in8 ^ in12 ^ bitbuffer[inoffset + 18];
        in20 = *input.add(i / size_of::<z_word_t>() + 19) ^ next20 ^ in9 ^ in13 ^ bitbuffer[inoffset + 19];
        in21 = *input.add(i / size_of::<z_word_t>() + 20) ^ next21 ^ in10 ^ in14 ^ bitbuffer[inoffset + 20];
        in22 = *input.add(i / size_of::<z_word_t>() + 21) ^ next22 ^ in11 ^ in15 ^ bitbuffer[inoffset + 21];
        in23 = *input.add(i / size_of::<z_word_t>() + 22) ^ in1 ^ in12 ^ in16 ^ bitbuffer[inoffset + 22];
        in24 = *input.add(i / size_of::<z_word_t>() + 23) ^ in2 ^ in13 ^ in17 ^ bitbuffer[inoffset + 23];
        in25 = *input.add(i / size_of::<z_word_t>() + 24) ^ in3 ^ in14 ^ in18 ^ bitbuffer[inoffset + 24];
        in26 = *input.add(i / size_of::<z_word_t>() + 25) ^ in4 ^ in15 ^ in19 ^ bitbuffer[inoffset + 25];
        in27 = *input.add(i / size_of::<z_word_t>() + 26) ^ in5 ^ in16 ^ in20 ^ bitbuffer[inoffset + 26];
        in28 = *input.add(i / size_of::<z_word_t>() + 27) ^ in6 ^ in17 ^ in21 ^ bitbuffer[inoffset + 27];
        in29 = *input.add(i / size_of::<z_word_t>() + 28) ^ in7 ^ in18 ^ in22 ^ bitbuffer[inoffset + 28];
        in30 = *input.add(i / size_of::<z_word_t>() + 29) ^ in8 ^ in19 ^ in23 ^ bitbuffer[inoffset + 29];
        in31 = *input.add(i / size_of::<z_word_t>() + 30) ^ in9 ^ in20 ^ in24 ^ bitbuffer[inoffset + 30];
        in32 = *input.add(i / size_of::<z_word_t>() + 31) ^ in10 ^ in21 ^ in25 ^ bitbuffer[inoffset + 31];

        next1 = in11 ^ in22 ^ in26;
        next2 = in12 ^ in23 ^ in27;
        next3 = in13 ^ in24 ^ in28;
        next4 = in14 ^ in25 ^ in29;
        next5 = in15 ^ in26 ^ in30;
        next6 = in16 ^ in27 ^ in31;
        next7 = in17 ^ in28 ^ in32;
        next8 = in18 ^ in29;
        next9 = in19 ^ in30;
        next10 = in20 ^ in31;
        next11 = in21 ^ in32;
        next12 = in22;
        next13 = in23;
        next14 = in24;
        next15 = in25;
        next16 = in26;
        next17 = in27;
        next18 = in28;
        next19 = in29;
        next20 = in30;
        next21 = in31;
        next22 = in32;

        bitbuffer[outoffset1 + 22] = in1;
        bitbuffer[outoffset1 + 23] = in2;
        bitbuffer[outoffset1 + 24] = in3;
        bitbuffer[outoffset1 + 25] = in4;
        bitbuffer[outoffset1 + 26] = in5;
        bitbuffer[outoffset1 + 27] = in6;
        bitbuffer[outoffset1 + 28] = in7;
        bitbuffer[outoffset1 + 29] = in8;
        bitbuffer[outoffset1 + 30] = in9;
        bitbuffer[outoffset1 + 31] = in10;
        bitbuffer[outoffset2 + 0] = in11;
        bitbuffer[outoffset2 + 1] = in12;
        bitbuffer[outoffset2 + 2] = in13;
        bitbuffer[outoffset2 + 3] = in14;
        bitbuffer[outoffset2 + 4] = in15;
        bitbuffer[outoffset2 + 5] = in16;
        bitbuffer[outoffset2 + 6] = in17;
        bitbuffer[outoffset2 + 7] = in18;
        bitbuffer[outoffset2 + 8] = in19;
        bitbuffer[outoffset2 + 9] = in20;
        bitbuffer[outoffset2 + 10] = in21;
        bitbuffer[outoffset2 + 11] = in22;
        bitbuffer[outoffset2 + 12] = in23;
        bitbuffer[outoffset2 + 13] = in24;
        bitbuffer[outoffset2 + 14] = in25;
        bitbuffer[outoffset2 + 15] = in26;
        bitbuffer[outoffset2 + 16] = in27;
        bitbuffer[outoffset2 + 17] = in28;
        bitbuffer[outoffset2 + 18] = in29;
        bitbuffer[outoffset2 + 19] = in30;
        bitbuffer[outoffset2 + 20] = in31;
        bitbuffer[outoffset2 + 21] = in32;
        i += 32 * size_of::<z_word_t>();
    }

    bitbuffer[(i / size_of::<z_word_t>() + 0) % bitbuffersizezwords] ^= next1;
    bitbuffer[(i / size_of::<z_word_t>() + 1) % bitbuffersizezwords] ^= next2;
    bitbuffer[(i / size_of::<z_word_t>() + 2) % bitbuffersizezwords] ^= next3;
    bitbuffer[(i / size_of::<z_word_t>() + 3) % bitbuffersizezwords] ^= next4;
    bitbuffer[(i / size_of::<z_word_t>() + 4) % bitbuffersizezwords] ^= next5;
    bitbuffer[(i / size_of::<z_word_t>() + 5) % bitbuffersizezwords] ^= next6;
    bitbuffer[(i / size_of::<z_word_t>() + 6) % bitbuffersizezwords] ^= next7;
    bitbuffer[(i / size_of::<z_word_t>() + 7) % bitbuffersizezwords] ^= next8;
    bitbuffer[(i / size_of::<z_word_t>() + 8) % bitbuffersizezwords] ^= next9;
    bitbuffer[(i / size_of::<z_word_t>() + 9) % bitbuffersizezwords] ^= next10;
    bitbuffer[(i / size_of::<z_word_t>() + 10) % bitbuffersizezwords] ^= next11;
    bitbuffer[(i / size_of::<z_word_t>() + 11) % bitbuffersizezwords] ^= next12;
    bitbuffer[(i / size_of::<z_word_t>() + 12) % bitbuffersizezwords] ^= next13;
    bitbuffer[(i / size_of::<z_word_t>() + 13) % bitbuffersizezwords] ^= next14;
    bitbuffer[(i / size_of::<z_word_t>() + 14) % bitbuffersizezwords] ^= next15;
    bitbuffer[(i / size_of::<z_word_t>() + 15) % bitbuffersizezwords] ^= next16;
    bitbuffer[(i / size_of::<z_word_t>() + 16) % bitbuffersizezwords] ^= next17;
    bitbuffer[(i / size_of::<z_word_t>() + 17) % bitbuffersizezwords] ^= next18;
    bitbuffer[(i / size_of::<z_word_t>() + 18) % bitbuffersizezwords] ^= next19;
    bitbuffer[(i / size_of::<z_word_t>() + 19) % bitbuffersizezwords] ^= next20;
    bitbuffer[(i / size_of::<z_word_t>() + 20) % bitbuffersizezwords] ^= next21;
    bitbuffer[(i / size_of::<z_word_t>() + 21) % bitbuffersizezwords] ^= next22;

    for j in 14870..14870 + 60 {
        bitbuffer[(j + (i / size_of::<z_word_t>())) % bitbuffersizezwords] = 0;
    }

    let mut next1_64: u64 = 0;
    let mut next2_64: u64 = 0;
    let mut next3_64: u64 = 0;
    let mut next4_64: u64 = 0;
    let mut next5_64: u64 = 0;
    let mut r#final: [u64; 9] = [0; 9];

    let bitbufferqwords: *const u64 = bitbuffer.as_ptr() as *const u64;
    let inputqwords: *const u64 = input as *const u64;

    while i + 72 < len {
        let mut in1: u64;
        let mut in2: u64;
        let mut in3: u64;
        let mut in4: u64;
        let (a1, a2, a3, a4);
        let (b1, b2, b3, b4);
        let (c1, c2, c3, c4);
        let (d1, d2, d3, d4);

        let out1: u64;
        let out2: u64;
        let out3: u64;
        let out4: u64;
        let out5: u64;

        in1 = *inputqwords.add(i / size_of::<u64>()) ^ *bitbufferqwords.add((i / size_of::<u64>()) % bitbuffersizeqwords);
        in2 = *inputqwords.add(i / size_of::<u64>() + 1) ^ *bitbufferqwords.add((i / size_of::<u64>() + 1) % bitbuffersizeqwords);
        if cfg!(target_endian = "big") {
            in1 = ZSWAP64!(in1);
            in2 = ZSWAP64!(in2);
        }
        in1 ^= next1_64;
        in2 ^= next2_64;

        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = in1 >> 20;

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = in2 >> 20;

        in3 = *inputqwords.add(i / size_of::<u64>() + 2) ^ *bitbufferqwords.add((i / size_of::<u64>() + 2) % bitbuffersizeqwords);
        in4 = *inputqwords.add(i / size_of::<u64>() + 3) ^ *bitbufferqwords.add((i / size_of::<u64>() + 3) % bitbuffersizeqwords);
        if cfg!(target_endian = "big") {
            in3 = ZSWAP64!(in3);
            in4 = ZSWAP64!(in4);
        }
        in3 ^= next3_64 ^ a1;
        in4 ^= next4_64 ^ a2 ^ b1;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = in3 >> 20;

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = in4 >> 20;

        out1 = a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1_64 = next5_64 ^ out1;
        next2_64 = out2;
        next3_64 = out3;
        next4_64 = out4;
        next5_64 = out5;
        i += 32;
    }

    if cfg!(target_endian = "big") {
        next1_64 = ZSWAP64!(next1_64);
        next2_64 = ZSWAP64!(next2_64);
        next3_64 = ZSWAP64!(next3_64);
        next4_64 = ZSWAP64!(next4_64);
        next5_64 = ZSWAP64!(next5_64);
    }

    copy_nonoverlapping(inputqwords.add(i / size_of::<u64>()) as *const u8, r#final.as_mut_ptr() as *mut u8, len - i);
    r#final[0] ^= next1_64;
    r#final[1] ^= next2_64;
    r#final[2] ^= next3_64;
    r#final[3] ^= next4_64;
    r#final[4] ^= next5_64;

    let final_bytes: *const u8 = r#final.as_ptr() as *const u8;
    let bitbufferbytes: *const u8 = bitbuffer.as_ptr() as *const u8;

    for j in 0..len - i {
        crc = crc_table[((crc ^ *final_bytes.add(j) as u32 ^ *bitbufferbytes.add((j + i) % bitbuffersizebytes) as u32) & 0xff) as usize] ^ (crc >> 8);
    }

    #[cfg(target_os = "emscripten")]
    zng_free(bitbuffer.as_mut_ptr() as _);
    crc
}

/* Implement Chorba algorithm from https://arxiv.org/abs/2412.16398 */
pub unsafe fn crc32_chorba_32768_nondestructive(mut crc: u32, buf: *const u64, len: usize) -> u32 {
    let input: *const u64 = buf;
    let mut bitbuffer: [u64; 32768 / size_of::<u64>()] = [0; 32768 / size_of::<u64>()];
    bitbuffer[0] = if cfg!(target_endian = "little") { crc as u64 } else { ZSWAP64!(crc as u64) };

    crc = 0;

    let mut i: usize = 0;

    while i + 300 * 8 + 64 < len {
        let (in1, in2, in3, in4);
        let (in5, in6, in7, in8);
        let inoffset: usize = i / 8;

        in1 = *input.add(i / size_of::<u64>() + 0) ^ bitbuffer[inoffset + 0];
        in2 = *input.add(i / size_of::<u64>() + 1) ^ bitbuffer[inoffset + 1];
        in3 = *input.add(i / size_of::<u64>() + 2) ^ bitbuffer[inoffset + 2];
        in4 = *input.add(i / size_of::<u64>() + 3) ^ bitbuffer[inoffset + 3];
        in5 = *input.add(i / size_of::<u64>() + 4) ^ bitbuffer[inoffset + 4];
        in6 = *input.add(i / size_of::<u64>() + 5) ^ bitbuffer[inoffset + 5];
        in7 = *input.add(i / size_of::<u64>() + 6) ^ bitbuffer[inoffset + 6];
        in8 = *input.add(i / size_of::<u64>() + 7) ^ bitbuffer[inoffset + 7];

        // [0, 145, 183, 211]

        bitbuffer[i / 8 + 0 + 145] ^= in1;
        bitbuffer[i / 8 + 1 + 145] ^= in2;
        bitbuffer[i / 8 + 2 + 145] ^= in3;
        bitbuffer[i / 8 + 3 + 145] ^= in4;
        bitbuffer[i / 8 + 4 + 145] ^= in5;
        bitbuffer[i / 8 + 5 + 145] ^= in6;
        bitbuffer[i / 8 + 6 + 145] ^= in7;
        bitbuffer[i / 8 + 7 + 145] ^= in8;

        bitbuffer[i / 8 + 0 + 183] ^= in1;
        bitbuffer[i / 8 + 1 + 183] ^= in2;
        bitbuffer[i / 8 + 2 + 183] ^= in3;
        bitbuffer[i / 8 + 3 + 183] ^= in4;
        bitbuffer[i / 8 + 4 + 183] ^= in5;
        bitbuffer[i / 8 + 5 + 183] ^= in6;
        bitbuffer[i / 8 + 6 + 183] ^= in7;
        bitbuffer[i / 8 + 7 + 183] ^= in8;

        bitbuffer[i / 8 + 0 + 211] ^= in1;
        bitbuffer[i / 8 + 1 + 211] ^= in2;
        bitbuffer[i / 8 + 2 + 211] ^= in3;
        bitbuffer[i / 8 + 3 + 211] ^= in4;
        bitbuffer[i / 8 + 4 + 211] ^= in5;
        bitbuffer[i / 8 + 5 + 211] ^= in6;
        bitbuffer[i / 8 + 6 + 211] ^= in7;
        bitbuffer[i / 8 + 7 + 211] ^= in8;

        bitbuffer[i / 8 + 0 + 300] = in1;
        bitbuffer[i / 8 + 1 + 300] = in2;
        bitbuffer[i / 8 + 2 + 300] = in3;
        bitbuffer[i / 8 + 3 + 300] = in4;
        bitbuffer[i / 8 + 4 + 300] = in5;
        bitbuffer[i / 8 + 5 + 300] = in6;
        bitbuffer[i / 8 + 6 + 300] = in7;
        bitbuffer[i / 8 + 7 + 300] = in8;
        i += 64;
    }

    let mut next1_64: u64 = 0;
    let mut next2_64: u64 = 0;
    let mut next3_64: u64 = 0;
    let mut next4_64: u64 = 0;
    let mut next5_64: u64 = 0;
    let mut r#final: [u64; 9] = [0; 9];

    while i + 72 < len {
        let mut in1: u64;
        let mut in2: u64;
        let mut in3: u64;
        let mut in4: u64;
        let (a1, a2, a3, a4);
        let (b1, b2, b3, b4);
        let (c1, c2, c3, c4);
        let (d1, d2, d3, d4);

        let out1: u64;
        let out2: u64;
        let out3: u64;
        let out4: u64;
        let out5: u64;

        in1 = *input.add(i / size_of::<z_word_t>()) ^ bitbuffer[i / size_of::<u64>()];
        in2 = *input.add((i + 8) / size_of::<z_word_t>()) ^ bitbuffer[i / size_of::<u64>() + 1];
        if cfg!(target_endian = "big") {
            in1 = ZSWAP64!(in1);
            in2 = ZSWAP64!(in2);
        }
        in1 ^= next1_64;
        in2 ^= next2_64;

        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = in1 >> 20;

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = in2 >> 20;

        in3 = *input.add((i + 16) / size_of::<z_word_t>()) ^ bitbuffer[i / size_of::<u64>() + 2];
        in4 = *input.add((i + 24) / size_of::<z_word_t>()) ^ bitbuffer[i / size_of::<u64>() + 3];
        if cfg!(target_endian = "big") {
            in3 = ZSWAP64!(in3);
            in4 = ZSWAP64!(in4);
        }
        in3 ^= next3_64 ^ a1;
        in4 ^= next4_64 ^ a2 ^ b1;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = in3 >> 20;

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = in4 >> 20;

        out1 = a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1_64 = next5_64 ^ out1;
        next2_64 = out2;
        next3_64 = out3;
        next4_64 = out4;
        next5_64 = out5;
        i += 32;
    }

    if cfg!(target_endian = "big") {
        next1_64 = ZSWAP64!(next1_64);
        next2_64 = ZSWAP64!(next2_64);
        next3_64 = ZSWAP64!(next3_64);
        next4_64 = ZSWAP64!(next4_64);
        next5_64 = ZSWAP64!(next5_64);
    }

    copy_nonoverlapping(input.add(i / size_of::<u64>()) as *const u8, r#final.as_mut_ptr() as *mut u8, len - i);
    r#final[0] ^= next1_64;
    r#final[1] ^= next2_64;
    r#final[2] ^= next3_64;
    r#final[3] ^= next4_64;
    r#final[4] ^= next5_64;

    let final_bytes: *const u8 = r#final.as_ptr() as *const u8;
    let bitbufferbytes: *const u8 = bitbuffer.as_ptr() as *const u8;

    for j in 0..len - i {
        crc = crc_table[((crc ^ *final_bytes.add(j) as u32 ^ *bitbufferbytes.add(j + i) as u32) & 0xff) as usize] ^ (crc >> 8);
    }

    crc
}

/* Implement Chorba algorithm from https://arxiv.org/abs/2412.16398 */
pub unsafe fn crc32_chorba_small_nondestructive(mut crc: u32, buf: *const u64, len: usize) -> u32 {
    let input: *const u64 = buf;
    let mut r#final: [u64; 9] = [0; 9];
    let mut next1: u64 = crc as u64;
    crc = 0;
    let mut next2: u64 = 0;
    let mut next3: u64 = 0;
    let mut next4: u64 = 0;
    let mut next5: u64 = 0;

    let mut i: usize = 0;

    /* This is weird, doing for vs while drops 10% off the exec time */
    while (i + 256 + 40 + 32 + 32) < len {
        let mut in1: u64;
        let mut in2: u64;
        let mut in3: u64;
        let mut in4: u64;
        let (mut a1, mut a2, mut a3, mut a4);
        let (mut b1, mut b2, mut b3, mut b4);
        let (mut c1, mut c2, mut c3, mut c4);
        let (mut d1, mut d2, mut d3, mut d4);

        let mut out1: u64;
        let mut out2: u64;
        let mut out3: u64;
        let mut out4: u64;
        let mut out5: u64;

        let mut chorba1: u64 = *input.add(i / size_of::<u64>());
        let mut chorba2: u64 = *input.add(i / size_of::<u64>() + 1);
        let mut chorba3: u64 = *input.add(i / size_of::<u64>() + 2);
        let mut chorba4: u64 = *input.add(i / size_of::<u64>() + 3);
        let mut chorba5: u64 = *input.add(i / size_of::<u64>() + 4);
        let mut chorba6: u64 = *input.add(i / size_of::<u64>() + 5);
        let mut chorba7: u64 = *input.add(i / size_of::<u64>() + 6);
        let mut chorba8: u64 = *input.add(i / size_of::<u64>() + 7);
        if cfg!(target_endian = "big") {
            chorba1 = ZSWAP64!(chorba1);
            chorba2 = ZSWAP64!(chorba2);
            chorba3 = ZSWAP64!(chorba3);
            chorba4 = ZSWAP64!(chorba4);
            chorba5 = ZSWAP64!(chorba5);
            chorba6 = ZSWAP64!(chorba6);
            chorba7 = ZSWAP64!(chorba7);
            chorba8 = ZSWAP64!(chorba8);
        }
        chorba1 ^= next1;
        chorba2 ^= next2;
        chorba3 ^= next3;
        chorba4 ^= next4;
        chorba5 ^= next5;
        chorba7 ^= chorba1;
        chorba8 ^= chorba2;
        i += 8 * 8;

        /* 0-3 */
        in1 = *input.add(i / size_of::<u64>());
        in2 = *input.add(i / size_of::<u64>() + 1);
        if cfg!(target_endian = "big") {
            in1 = ZSWAP64!(in1);
            in2 = ZSWAP64!(in2);
        }
        in1 ^= chorba3;
        in2 ^= chorba4 ^ chorba1;

        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = in1 >> 20;

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = in2 >> 20;

        in3 = *input.add(i / size_of::<u64>() + 2);
        in4 = *input.add(i / size_of::<u64>() + 3);
        if cfg!(target_endian = "big") {
            in3 = ZSWAP64!(in3);
            in4 = ZSWAP64!(in4);
        }
        in3 ^= a1 ^ chorba5 ^ chorba2 ^ chorba1;
        in4 ^= a2 ^ b1 ^ chorba6 ^ chorba3 ^ chorba2;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = in3 >> 20;

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = in4 >> 20;

        out1 = a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;

        i += 32;

        /* 4-7 */
        in1 = *input.add(i / size_of::<u64>());
        in2 = *input.add(i / size_of::<u64>() + 1);
        if cfg!(target_endian = "big") {
            in1 = ZSWAP64!(in1);
            in2 = ZSWAP64!(in2);
        }
        in1 ^= next1 ^ chorba7 ^ chorba4 ^ chorba3;
        in2 ^= next2 ^ chorba8 ^ chorba5 ^ chorba4;

        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = in1 >> 20;

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = in2 >> 20;

        in3 = *input.add(i / size_of::<u64>() + 2);
        in4 = *input.add(i / size_of::<u64>() + 3);
        if cfg!(target_endian = "big") {
            in3 = ZSWAP64!(in3);
            in4 = ZSWAP64!(in4);
        }
        in3 ^= next3 ^ a1 ^ chorba6 ^ chorba5;
        in4 ^= next4 ^ a2 ^ b1 ^ chorba7 ^ chorba6;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = in3 >> 20;

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = in4 >> 20;

        out1 = a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;

        i += 32;

        /* 8-11 */
        in1 = *input.add(i / size_of::<u64>());
        in2 = *input.add(i / size_of::<u64>() + 1);
        if cfg!(target_endian = "big") {
            in1 = ZSWAP64!(in1);
            in2 = ZSWAP64!(in2);
        }
        in1 ^= next1 ^ chorba8 ^ chorba7 ^ chorba1;
        in2 ^= next2 ^ chorba8 ^ chorba2;

        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = in1 >> 20;

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = in2 >> 20;

        in3 = *input.add(i / size_of::<u64>() + 2);
        in4 = *input.add(i / size_of::<u64>() + 3);
        if cfg!(target_endian = "big") {
            in3 = ZSWAP64!(in3);
            in4 = ZSWAP64!(in4);
        }
        in3 ^= next3 ^ a1 ^ chorba3;
        in4 ^= next4 ^ a2 ^ b1 ^ chorba4;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = in3 >> 20;

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = in4 >> 20;

        out1 = a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;

        i += 32;

        /* 12-15 */
        in1 = *input.add(i / size_of::<u64>());
        in2 = *input.add(i / size_of::<u64>() + 1);
        if cfg!(target_endian = "big") {
            in1 = ZSWAP64!(in1);
            in2 = ZSWAP64!(in2);
        }
        in1 ^= next1 ^ chorba5 ^ chorba1;
        in2 ^= next2 ^ chorba6 ^ chorba2 ^ chorba1;

        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = in1 >> 20;

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = in2 >> 20;

        in3 = *input.add(i / size_of::<u64>() + 2);
        in4 = *input.add(i / size_of::<u64>() + 3);
        if cfg!(target_endian = "big") {
            in3 = ZSWAP64!(in3);
            in4 = ZSWAP64!(in4);
        }
        in3 ^= next3 ^ a1 ^ chorba7 ^ chorba3 ^ chorba2 ^ chorba1;
        in4 ^= next4 ^ a2 ^ b1 ^ chorba8 ^ chorba4 ^ chorba3 ^ chorba2;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = in3 >> 20;

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = in4 >> 20;

        out1 = a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;

        i += 32;

        /* 16-19 */
        in1 = *input.add(i / size_of::<u64>());
        in2 = *input.add(i / size_of::<u64>() + 1);
        if cfg!(target_endian = "big") {
            in1 = ZSWAP64!(in1);
            in2 = ZSWAP64!(in2);
        }
        in1 ^= next1 ^ chorba5 ^ chorba4 ^ chorba3 ^ chorba1;
        in2 ^= next2 ^ chorba6 ^ chorba5 ^ chorba4 ^ chorba1 ^ chorba2;

        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = in1 >> 20;

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = in2 >> 20;

        in3 = *input.add(i / size_of::<u64>() + 2);
        in4 = *input.add(i / size_of::<u64>() + 3);
        if cfg!(target_endian = "big") {
            in3 = ZSWAP64!(in3);
            in4 = ZSWAP64!(in4);
        }
        in3 ^= next3 ^ a1 ^ chorba7 ^ chorba6 ^ chorba5 ^ chorba2 ^ chorba3;
        in4 ^= next4 ^ a2 ^ b1 ^ chorba8 ^ chorba7 ^ chorba6 ^ chorba3 ^ chorba4 ^ chorba1;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = in3 >> 20;

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = in4 >> 20;

        out1 = a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;

        i += 32;

        /* 20-23 */
        in1 = *input.add(i / size_of::<u64>());
        in2 = *input.add(i / size_of::<u64>() + 1);
        if cfg!(target_endian = "big") {
            in1 = ZSWAP64!(in1);
            in2 = ZSWAP64!(in2);
        }
        in1 ^= next1 ^ chorba8 ^ chorba7 ^ chorba4 ^ chorba5 ^ chorba2 ^ chorba1;
        in2 ^= next2 ^ chorba8 ^ chorba5 ^ chorba6 ^ chorba3 ^ chorba2;

        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = in1 >> 20;

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = in2 >> 20;

        in3 = *input.add(i / size_of::<u64>() + 2);
        in4 = *input.add(i / size_of::<u64>() + 3);
        if cfg!(target_endian = "big") {
            in3 = ZSWAP64!(in3);
            in4 = ZSWAP64!(in4);
        }
        in3 ^= next3 ^ a1 ^ chorba7 ^ chorba6 ^ chorba4 ^ chorba3 ^ chorba1;
        in4 ^= next4 ^ a2 ^ b1 ^ chorba8 ^ chorba7 ^ chorba5 ^ chorba4 ^ chorba2 ^ chorba1;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = in3 >> 20;

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = in4 >> 20;

        out1 = a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;

        i += 32;

        /* 24-27 */
        in1 = *input.add(i / size_of::<u64>());
        in2 = *input.add(i / size_of::<u64>() + 1);
        if cfg!(target_endian = "big") {
            in1 = ZSWAP64!(in1);
            in2 = ZSWAP64!(in2);
        }
        in1 ^= next1 ^ chorba8 ^ chorba6 ^ chorba5 ^ chorba3 ^ chorba2 ^ chorba1;
        in2 ^= next2 ^ chorba7 ^ chorba6 ^ chorba4 ^ chorba3 ^ chorba2;

        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = in1 >> 20;

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = in2 >> 20;

        in3 = *input.add(i / size_of::<u64>() + 2);
        in4 = *input.add(i / size_of::<u64>() + 3);
        if cfg!(target_endian = "big") {
            in3 = ZSWAP64!(in3);
            in4 = ZSWAP64!(in4);
        }
        in3 ^= next3 ^ a1 ^ chorba8 ^ chorba7 ^ chorba5 ^ chorba4 ^ chorba3;
        in4 ^= next4 ^ a2 ^ b1 ^ chorba8 ^ chorba6 ^ chorba5 ^ chorba4;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = in3 >> 20;

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = in4 >> 20;

        out1 = a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;

        i += 32;

        /* 28-31 */
        in1 = *input.add(i / size_of::<u64>());
        in2 = *input.add(i / size_of::<u64>() + 1);
        if cfg!(target_endian = "big") {
            in1 = ZSWAP64!(in1);
            in2 = ZSWAP64!(in2);
        }
        in1 ^= next1 ^ chorba7 ^ chorba6 ^ chorba5;
        in2 ^= next2 ^ chorba8 ^ chorba7 ^ chorba6;

        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = in1 >> 20;

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = in2 >> 20;

        in3 = *input.add(i / size_of::<u64>() + 2);
        in4 = *input.add(i / size_of::<u64>() + 3);
        if cfg!(target_endian = "big") {
            in3 = ZSWAP64!(in3);
            in4 = ZSWAP64!(in4);
        }
        in3 ^= next3 ^ a1 ^ chorba8 ^ chorba7;
        in4 ^= next4 ^ a2 ^ b1 ^ chorba8;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = in3 >> 20;

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = in4 >> 20;

        out1 = a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;
        i += 32;
    }

    while (i + 40 + 32) < len {
        let mut in1: u64;
        let mut in2: u64;
        let mut in3: u64;
        let mut in4: u64;
        let (a1, a2, a3, a4);
        let (b1, b2, b3, b4);
        let (c1, c2, c3, c4);
        let (d1, d2, d3, d4);

        let out1: u64;
        let out2: u64;
        let out3: u64;
        let out4: u64;
        let out5: u64;

        in1 = *input.add(i / size_of::<u64>());
        in2 = *input.add(i / size_of::<u64>() + 1);
        if cfg!(target_endian = "big") {
            in1 = ZSWAP64!(in1);
            in2 = ZSWAP64!(in2);
        }
        in1 ^= next1;
        in2 ^= next2;

        a1 = (in1 << 17) ^ (in1 << 55);
        a2 = (in1 >> 47) ^ (in1 >> 9) ^ (in1 << 19);
        a3 = (in1 >> 45) ^ (in1 << 44);
        a4 = in1 >> 20;

        b1 = (in2 << 17) ^ (in2 << 55);
        b2 = (in2 >> 47) ^ (in2 >> 9) ^ (in2 << 19);
        b3 = (in2 >> 45) ^ (in2 << 44);
        b4 = in2 >> 20;

        in3 = *input.add(i / size_of::<u64>() + 2);
        in4 = *input.add(i / size_of::<u64>() + 3);
        if cfg!(target_endian = "big") {
            in3 = ZSWAP64!(in3);
            in4 = ZSWAP64!(in4);
        }
        in3 ^= next3 ^ a1;
        in4 ^= next4 ^ a2 ^ b1;

        c1 = (in3 << 17) ^ (in3 << 55);
        c2 = (in3 >> 47) ^ (in3 >> 9) ^ (in3 << 19);
        c3 = (in3 >> 45) ^ (in3 << 44);
        c4 = in3 >> 20;

        d1 = (in4 << 17) ^ (in4 << 55);
        d2 = (in4 >> 47) ^ (in4 >> 9) ^ (in4 << 19);
        d3 = (in4 >> 45) ^ (in4 << 44);
        d4 = in4 >> 20;

        out1 = a3 ^ b2 ^ c1;
        out2 = a4 ^ b3 ^ c2 ^ d1;
        out3 = b4 ^ c3 ^ d2;
        out4 = c4 ^ d3;
        out5 = d4;

        next1 = next5 ^ out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;
        i += 32;
    }

    if cfg!(target_endian = "big") {
        next1 = ZSWAP64!(next1);
        next2 = ZSWAP64!(next2);
        next3 = ZSWAP64!(next3);
        next4 = ZSWAP64!(next4);
        next5 = ZSWAP64!(next5);
    }

    copy_nonoverlapping(input.add(i / size_of::<u64>()) as *const u8, r#final.as_mut_ptr() as *mut u8, len - i);
    r#final[0] ^= next1;
    r#final[1] ^= next2;
    r#final[2] ^= next3;
    r#final[3] ^= next4;
    r#final[4] ^= next5;

    crc = crc32_braid_internal(crc, r#final.as_ptr() as *const u8, len - i);

    crc
}

pub unsafe fn crc32_chorba_small_nondestructive_32bit(mut crc: u32, buf: *const u32, len: usize) -> u32 {
    let input: *const u32 = buf;
    let mut r#final: [u32; 20] = [0; 20];

    let mut next1: u32 = crc;
    crc = 0;
    let mut next2: u32 = 0;
    let mut next3: u32 = 0;
    let mut next4: u32 = 0;
    let mut next5: u32 = 0;
    let mut next6: u32 = 0;
    let mut next7: u32 = 0;
    let mut next8: u32 = 0;
    let mut next9: u32 = 0;
    let mut next10: u32 = 0;

    let mut i: usize = 0;
    while i + 80 < len {
        let mut in1: u32;
        let mut in2: u32;
        let mut in3: u32;
        let mut in4: u32;
        let mut in5: u32;
        let mut in6: u32;
        let mut in7: u32;
        let mut in8: u32;
        let mut in9: u32;
        let mut in10: u32;

        let (a1, a2, a3, a4, a6, a7);
        let (b1, b2, b3, b4, b6, b7);
        let (c1, c2, c3, c4, c6, c7);
        let (d1, d2, d3, d4, d6, d7);
        let (e1, e2, e3, e4, e6, e7);
        let (f1, f2, f3, f4, f6, f7);
        let (g1, g2, g3, g4, g6, g7);
        let (h1, h2, h3, h4, h6, h7);
        let (i1, i2, i3, i4, i6, i7);
        let (j1, j2, j3, j4, j6, j7);

        let out1: u32;
        let out2: u32;
        let out3: u32;
        let out4: u32;
        let out5: u32;
        let out6: u32;
        let out7: u32;
        let out8: u32;
        let out9: u32;
        let out10: u32;

        in1 = *input.add(i / size_of::<u32>() + 0);
        in2 = *input.add(i / size_of::<u32>() + 1);
        in3 = *input.add(i / size_of::<u32>() + 2);
        in4 = *input.add(i / size_of::<u32>() + 3);
        if cfg!(target_endian = "big") {
            in1 = ZSWAP32!(in1);
            in2 = ZSWAP32!(in2);
            in3 = ZSWAP32!(in3);
            in4 = ZSWAP32!(in4);
        }
        in1 ^= next1;
        in2 ^= next2;
        in3 ^= next3;
        in4 ^= next4;

        a1 = in1 << 17;
        a2 = (in1 >> 15) ^ (in1 << 23);
        a3 = (in1 >> 9) ^ (in1 << 19);
        a4 = in1 >> 13;
        a6 = in1 << 12;
        a7 = in1 >> 20;

        b1 = in2 << 17;
        b2 = (in2 >> 15) ^ (in2 << 23);
        b3 = (in2 >> 9) ^ (in2 << 19);
        b4 = in2 >> 13;
        b6 = in2 << 12;
        b7 = in2 >> 20;

        c1 = in3 << 17;
        c2 = (in3 >> 15) ^ (in3 << 23);
        c3 = (in3 >> 9) ^ (in3 << 19);
        c4 = in3 >> 13;
        c6 = in3 << 12;
        c7 = in3 >> 20;

        d1 = in4 << 17;
        d2 = (in4 >> 15) ^ (in4 << 23);
        d3 = (in4 >> 9) ^ (in4 << 19);
        d4 = in4 >> 13;
        d6 = in4 << 12;
        d7 = in4 >> 20;

        in5 = *input.add(i / size_of::<u32>() + 4);
        in6 = *input.add(i / size_of::<u32>() + 5);
        in7 = *input.add(i / size_of::<u32>() + 6);
        in8 = *input.add(i / size_of::<u32>() + 7);
        if cfg!(target_endian = "big") {
            in5 = ZSWAP32!(in5);
            in6 = ZSWAP32!(in6);
            in7 = ZSWAP32!(in7);
            in8 = ZSWAP32!(in8);
        }
        in5 ^= next5 ^ a1;
        in6 ^= next6 ^ a2 ^ b1;
        in7 ^= next7 ^ a3 ^ b2 ^ c1;
        in8 ^= next8 ^ a4 ^ b3 ^ c2 ^ d1;

        e1 = in5 << 17;
        e2 = (in5 >> 15) ^ (in5 << 23);
        e3 = (in5 >> 9) ^ (in5 << 19);
        e4 = in5 >> 13;
        e6 = in5 << 12;
        e7 = in5 >> 20;

        f1 = in6 << 17;
        f2 = (in6 >> 15) ^ (in6 << 23);
        f3 = (in6 >> 9) ^ (in6 << 19);
        f4 = in6 >> 13;
        f6 = in6 << 12;
        f7 = in6 >> 20;

        g1 = in7 << 17;
        g2 = (in7 >> 15) ^ (in7 << 23);
        g3 = (in7 >> 9) ^ (in7 << 19);
        g4 = in7 >> 13;
        g6 = in7 << 12;
        g7 = in7 >> 20;

        h1 = in8 << 17;
        h2 = (in8 >> 15) ^ (in8 << 23);
        h3 = (in8 >> 9) ^ (in8 << 19);
        h4 = in8 >> 13;
        h6 = in8 << 12;
        h7 = in8 >> 20;

        in9 = *input.add(i / size_of::<u32>() + 8);
        in10 = *input.add(i / size_of::<u32>() + 9);
        if cfg!(target_endian = "big") {
            in9 = ZSWAP32!(in9);
            in10 = ZSWAP32!(in10);
        }
        in9 ^= next9 ^ b4 ^ c3 ^ d2 ^ e1;
        in10 ^= next10 ^ a6 ^ c4 ^ d3 ^ e2 ^ f1;

        i1 = in9 << 17;
        i2 = (in9 >> 15) ^ (in9 << 23);
        i3 = (in9 >> 9) ^ (in9 << 19);
        i4 = in9 >> 13;
        i6 = in9 << 12;
        i7 = in9 >> 20;

        j1 = in10 << 17;
        j2 = (in10 >> 15) ^ (in10 << 23);
        j3 = (in10 >> 9) ^ (in10 << 19);
        j4 = in10 >> 13;
        j6 = in10 << 12;
        j7 = in10 >> 20;

        out1 = a7 ^ b6 ^ d4 ^ e3 ^ f2 ^ g1;
        out2 = b7 ^ c6 ^ e4 ^ f3 ^ g2 ^ h1;
        out3 = c7 ^ d6 ^ f4 ^ g3 ^ h2 ^ i1;
        out4 = d7 ^ e6 ^ g4 ^ h3 ^ i2 ^ j1;
        out5 = e7 ^ f6 ^ h4 ^ i3 ^ j2;
        out6 = f7 ^ g6 ^ i4 ^ j3;
        out7 = g7 ^ h6 ^ j4;
        out8 = h7 ^ i6;
        out9 = i7 ^ j6;
        out10 = j7;

        next1 = out1;
        next2 = out2;
        next3 = out3;
        next4 = out4;
        next5 = out5;
        next6 = out6;
        next7 = out7;
        next8 = out8;
        next9 = out9;
        next10 = out10;
        i += 40;
    }
    if cfg!(target_endian = "big") {
        next1 = ZSWAP32!(next1);
        next2 = ZSWAP32!(next2);
        next3 = ZSWAP32!(next3);
        next4 = ZSWAP32!(next4);
        next5 = ZSWAP32!(next5);
        next6 = ZSWAP32!(next6);
        next7 = ZSWAP32!(next7);
        next8 = ZSWAP32!(next8);
        next9 = ZSWAP32!(next9);
        next10 = ZSWAP32!(next10);
    }

    copy_nonoverlapping(input.add(i / size_of::<u32>()) as *const u8, r#final.as_mut_ptr() as *mut u8, len - i);
    r#final[0] ^= next1;
    r#final[1] ^= next2;
    r#final[2] ^= next3;
    r#final[3] ^= next4;
    r#final[4] ^= next5;
    r#final[5] ^= next6;
    r#final[6] ^= next7;
    r#final[7] ^= next8;
    r#final[8] ^= next9;
    r#final[9] ^= next10;

    crc = crc32_braid_internal(crc, r#final.as_ptr() as *const u8, len - i);

    crc
}

pub unsafe fn crc32_chorba(crc: u32, buf: *const u8, len: usize) -> u32 {
    let mut c: u32 = !crc & 0xffffffff;

    let aligned_buf: *const u64;
    let aligned_len: usize;
    let algn_diff: usize = 8_usize.wrapping_sub(buf as usize & 0xF) & 0xF;
    if algn_diff < len {
        if algn_diff != 0 {
            c = crc32_braid_internal(c, buf, algn_diff);
        }
        aligned_buf = buf.add(algn_diff) as *const u64;
        aligned_len = len - algn_diff;
        if aligned_len > CHORBA_LARGE_THRESHOLD {
            c = crc32_chorba_118960_nondestructive(c, aligned_buf as *const z_word_t, aligned_len);
        } else if OPTIMAL_CMP == 64 && aligned_len > CHORBA_MEDIUM_LOWER_THRESHOLD && aligned_len <= CHORBA_MEDIUM_UPPER_THRESHOLD {
            c = crc32_chorba_32768_nondestructive(c, aligned_buf, aligned_len);
        } else if OPTIMAL_CMP == 64 && aligned_len > CHORBA_SMALL_THRESHOLD_64BIT {
            c = crc32_chorba_small_nondestructive(c, aligned_buf, aligned_len);
        } else if OPTIMAL_CMP != 64 && aligned_len > CHORBA_SMALL_THRESHOLD_32BIT {
            c = crc32_chorba_small_nondestructive_32bit(c, aligned_buf as *const u32, aligned_len);
        } else {
            c = crc32_braid_internal(c, aligned_buf as *const u8, aligned_len);
        }
    } else {
        c = crc32_braid_internal(c, buf, len);
    }

    /* Return the CRC, post-conditioned. */
    c ^ 0xffffffff
}
