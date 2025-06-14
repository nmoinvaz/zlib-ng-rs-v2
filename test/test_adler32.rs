/* test_adler32.rs -- unit test for adler32 in the zlib compression library
 * Copyright (C) 2020 IBM Corporation
 * Author: Rogerio Alves <rcardoso@linux.ibm.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use std::ptr::null;
use z::arch_functions::*;

struct adler32_test {
    adler: u32,
    buf: *const u8,
    len: u32,
    expect: u32,
}

static long_string: [u8; 5552] = [
    b'q',b'j',b'd',b'w',b'q',b'4',b'8',b'm',b'B',b'u',b'k',b'J',b'V',b'U',b'z',b'V',b'V',b'f',b'M',b'j',b'i',b'q',b'S',b'W',b'L',b'5',b'G',b'n',b'F',b'S',b'P',b'Q',
    b'Q',b'D',b'i',b'6',b'm',b'E',b'9',b'Z',b'a',b'A',b'P',b'h',b'9',b'd',b'r',b'b',b'5',b't',b'X',b'U',b'U',b'L',b'w',b'q',b'e',b'k',b'E',b'H',b'6',b'W',b'7',b'k',
    b'A',b'x',b'N',b'Q',b'R',b'k',b'd',b'V',b'5',b'y',b'n',b'U',b'N',b'W',b'Q',b'Y',b'i',b'W',b'5',b'9',b'R',b'p',b'D',b'C',b'x',b'p',b'u',b'h',b'C',b'a',b'm',b'r',
    b'z',b'n',b'z',b'A',b'd',b'J',b'6',b'u',b'N',b'e',b'r',b'x',b'7',b'Q',b'3',b'v',b'V',b'h',b'H',b'S',b'H',b'S',b'f',b'K',b'f',b'e',b'E',b'T',b'9',b'J',b'f',b'K',
    b'w',b't',b'x',b'J',b'2',b'y',b'7',b'B',b'x',b'X',b'X',b'p',b'G',b'b',b'T',b'g',b'3',b'k',b'U',b'6',b'E',b'Z',b'M',b't',b'J',b'q',b'v',b'n',b'S',b'T',b'6',b'x',
    b'5',b'x',b'4',b'P',b'z',b'p',b'M',b'F',b'V',b'b',b'd',b'm',b'f',b'G',b'n',b'J',b'm',b'w',b'z',b'K',b'8',b'a',b'q',b'E',b'D',b'e',b'b',b'3',b'h',b'B',b'V',b'g',
    b'y',b'3',b'P',b'L',b'5',b'8',b'r',b'z',b'X',b'b',b'Q',b'g',b'H',b'7',b'L',b'c',b'Z',b'B',b'3',b'C',b'4',b'y',b't',b'u',b'k',b'z',b'h',b'v',b'C',b'Y',b'p',b'p',
    b'8',b'H',b'v',b'5',b'X',b'w',b'4',b'L',b'R',b'V',b'V',b'4',b'U',b'C',b'8',b'4',b'T',b'E',b'a',b'N',b'Z',b'S',b'7',b'U',b'u',b'z',b'f',b'H',b'p',b'P',b'J',b'u',
    b'Y',b'Z',b'h',b'T',b'6',b'e',b'v',b'z',b'V',b'F',b'h',b'u',b'y',b'H',b'b',b'k',b'J',b'M',b'f',b'3',b'6',b'g',b'y',b'L',b'E',b'W',b't',b'B',b'B',b'd',b'd',b'9',
    b'u',b'M',b'Z',b'k',b'F',b'G',b'f',b'h',b'q',b'k',b'5',b'k',b'f',b'r',b'M',b'7',b'c',b'M',b'7',b'y',b'n',b'u',b'8',b'b',b'd',b'7',b'Q',b'f',b'E',b'm',b'F',b'K',
    b'x',b'W',b'f',b'B',b'2',b'F',b'8',b'5',b'q',b'z',b'y',b'3',b'R',b'i',b'U',b'm',b'X',b'k',b'h',b'N',b'J',b'y',b'B',b'C',b'h',b'u',b'x',b'4',b'f',b'k',b'J',b'5',
    b'6',b'X',b'T',b'W',b'h',b'8',b'J',b'4',b'm',b'K',b'p',b'N',b'3',b'g',b'C',b'g',b'A',b'E',b'e',b'Z',b'x',b'A',b'P',b'2',b'E',b'4',b't',b'Q',b'5',b'X',b'Y',b'j',
    b'6',b'm',b'b',b'h',b'G',b'a',b'v',b'6',b't',b'v',b'6',b'C',b'M',b'G',b'P',b'u',b'B',b'C',b'A',b'V',b'b',b'2',b'9',b'd',b'2',b'c',b'5',b'a',b'b',b'X',b'w',b'V',
    b'G',b'6',b'a',b'7',b'c',b'8',b'G',b'6',b'K',b'U',b'Q',b'm',b'w',b'P',b'V',b'5',b'N',b'x',b'b',b'v',b'x',b'E',b'N',b'C',b'A',b'N',b't',b'v',b'N',b'B',b'z',b'X',
    b'B',b'R',b'q',b'U',b'n',b'i',b'A',b'Q',b'd',b'm',b'a',b'D',b'7',b'Y',b'f',b'3',b'J',b'8',b'Y',b'm',b'w',b'Z',b'b',b'w',b'r',b'H',b'q',b'E',b'j',b'c',b'u',b'E',
    b'i',b'i',b'S',b'b',b'n',b'G',b'P',b'a',b'F',b'j',b'c',b'R',b'D',b'D',b'G',b'F',b'v',b'i',b'a',b'i',b'M',b'7',b'B',b'e',b'w',b'm',b'L',b'E',b'F',b'2',b'Y',b'4',
    b'4',b'7',b'Y',b'C',b't',b'y',b'q',b'7',b'2',b'V',b'G',b'm',b'm',b'E',b'e',b'V',b'u',b'm',b'L',b'p',b'R',b'X',b'W',b'z',b'V',b'K',b'E',b'k',b'p',b'V',b'r',b'J',
    b'd',b'N',b'3',b't',b'i',b'u',b'S',b'V',b'w',b'2',b'w',b'U',b'Q',b'3',b'F',b'q',b'4',b'h',b'q',b'k',b'B',b'7',b'R',b'X',b'B',b'F',b'Q',b'Z',b'b',b'b',b'4',b'E',
    b'K',b'v',b'T',b'B',b'w',b'k',b'V',b'C',b'x',b'd',b'K',b'g',b'N',b'S',b'u',b'k',b'p',b'9',b'z',b'w',b'c',b'y',b'U',b'M',b'V',b'E',b'2',b'Y',b'P',b'F',b'h',b'9',
    b'T',b'y',b'h',b'w',b'b',b'9',b'P',b'w',b'G',b'c',b'W',b'W',b'k',b'j',b'J',b'Q',b'N',b'B',b'U',b'G',b'6',b'9',b'U',b'b',b'v',b'a',b'N',b'9',b'N',b'C',b'G',b'n',
    b'x',b'R',b'6',b'9',b'Q',b'C',b'h',b'e',b'j',b'P',b'U',b'h',b'U',b'R',b'i',b'4',b'T',b'B',b'W',b'5',b'w',b'm',b'J',b'p',b'e',b'7',b'r',b'9',b't',b'c',b'9',b'Z',
    b'j',b'p',b'r',b'F',b'C',b'e',b'U',b'P',b'x',b'T',b'A',b'N',b'7',b'6',b'a',b'i',b'y',b'e',b'w',b'F',b'C',b'X',b'H',b'Y',b'G',b'C',b'q',b'q',b'm',b'A',b't',b'7',
    b'z',b'u',b'D',b'S',b'L',b'U',b'C',b'f',b'7',b'e',b't',b'G',b'V',b'F',b'u',b'c',b'x',b'5',b'M',b'7',b'N',b'i',b'M',b'6',b'h',b'2',b'n',b'H',b'S',b'h',b'K',b'M',
    b'd',b'T',b'z',b'X',b'd',b'x',b'x',b'4',b'q',b'z',b'd',b'D',b'a',b'2',b'X',b'r',b'p',b'r',b'R',b'm',b'U',b'U',b'y',b'S',b'H',b'c',b'a',b'F',b'e',b'Z',b'a',b'U',
    b'P',b'9',b'V',b'J',b'e',b'q',b'j',b'Y',b'M',b'x',b'e',b'v',b'K',b'7',b'M',b'P',b'N',b'2',b'b',b'6',b'f',b'P',b'h',b'H',b'4',b'U',b'X',b'k',b'n',b'f',b'Q',b'M',
    b'9',b'9',b'a',b'J',b'N',b'e',b'w',b'y',b'f',b'F',b'P',b'p',b'a',b'F',b'Y',b'a',b'M',b'L',b'W',b'i',b'T',b'M',b'B',b'3',b'U',b'v',b'X',b'v',b'G',b'p',b'7',b'a',
    b'f',b'u',b'4',b'S',b'y',b'X',b'9',b'g',b'g',b'b',b'B',b'G',b'c',b'i',b'M',b'U',b'n',b'm',b'a',b'7',b'q',b'f',b'9',b'n',b'Q',b'2',b'V',b'L',b'6',b'e',b'T',b'R',
    b'2',b'4',b'9',b'd',b'6',b'Q',b'B',b'Y',b'q',b'2',b'4',b'9',b'G',b'Q',b'E',b'b',b'Y',b'5',b'u',b'2',b'T',b'Q',b'G',b'L',b'5',b'n',b'4',b'Y',b'2',b'y',b'G',b'F',
    b'j',b'c',b'8',b'M',b'G',b'L',b'e',b'3',b'a',b'N',b'v',b'A',b'A',b'W',b't',b'R',b'S',b'2',b'i',b'D',b'R',b'8',b'j',b'd',b'Q',b'3',b'6',b'C',b'V',b'M',b'e',b'w',
    b'j',b'U',b'Z',b'w',b'M',b'4',b'b',b'm',b'8',b'J',b'P',b'Q',b'L',b'P',b'R',b'c',b'r',b'b',b'V',b'C',b'3',b'N',b'8',b'K',b'4',b'd',b'W',b'D',b'N',b'U',b'A',b'A',
    b'2',b'J',b'p',b'b',b'D',b'd',b'p',b'j',b'N',b'C',b'k',b'A',b'j',b'B',b'a',b'c',b'u',b'v',b'L',b'X',b'U',b'B',b'4',b'U',b'X',b'W',b'e',b'C',b'b',b'C',b'u',b'd',
    b'A',b'v',b'U',b'z',b'P',b't',b'D',b'e',b'5',b'y',b'Y',b'c',b'x',b'K',b'4',b'7',b'j',b'e',b'e',b'D',b'M',b'5',b'K',b'B',b'Q',b'6',b'd',b'p',b'T',b'T',b'R',b'j',
    b'M',b'E',b'E',b'M',b'r',b'N',b'6',b'8',b'7',b'q',b'x',b'F',b'S',b'x',b'E',b'U',b'4',b'd',b'B',b'6',b'5',b'W',b'C',b'e',b'm',b'J',b'e',b'5',b'j',b'w',b'V',b'J',
    b'w',b'v',b'd',b'7',b'v',b'f',b'K',b'u',b'm',b'8',b'h',b'W',b'T',b'e',b'Q',b'j',b'M',b'8',b'R',b'Y',b'd',b'B',b'R',b'2',b'r',b'F',b'j',b'7',b'd',b'E',b'q',b'V',
    b'k',b'e',b'j',b'P',b'9',b'3',b'X',b'R',b'p',b'R',b'b',b'A',b'v',b'7',b'4',b'A',b'M',b'2',b'k',b'r',b'E',b'7',b'X',b'3',b'7',b'k',b'5',b'c',b'B',b'7',b'W',b'5',
    b'u',b'J',b'B',b'Q',b'R',b'2',b'V',b'7',b'h',b'Q',b'h',b'9',b'g',b'G',b'y',b'c',b'c',b'x',b'M',b'z',b'7',b'G',b'2',b'J',b'w',b'v',b'j',b'5',b'9',b'E',b'b',b'k',
    b'z',b'W',b'T',b'C',b'b',b'4',b'K',b'R',b'X',b'T',b'k',b'V',b'S',b'G',b'2',b'j',b'd',b'6',b'y',b'E',b'4',b'P',b'H',b'K',b'w',b'a',b'm',b'F',b'Z',b'x',b'9',b'j',
    b'i',b'2',b'd',b'X',b'u',b'a',b'4',b'a',b'M',b'z',b'8',b'p',b'p',b'z',b'g',b't',b'H',b'5',b'Y',b'L',b'Q',b'c',b'R',b'F',b'm',b'E',b'n',b'G',b'X',b'd',b'f',b'7',
    b'x',b'8',b'j',b'g',b'J',b'z',b'D',b'S',b'a',b'S',b'h',b'y',b'5',b'h',b'Y',b'N',b'p',b'w',b'Y',b'W',b'h',b'E',b'N',b'v',b'8',b'Q',b'D',b'W',b'Z',b'k',b'f',b'e',
    b'r',b'Z',b'D',b'7',b'R',b'D',b'T',b'2',b'H',b'X',b'z',b'G',b'X',b'f',b'v',b'E',b'z',b'P',b'v',b'U',b'H',b'e',b'4',b'R',b'W',b'U',b'x',b't',b't',b'4',b'w',b'p',
    b'r',b'z',b'K',b'9',b'f',b'g',b'h',b'P',b'r',b'f',b'v',b'k',b'h',b'c',b'e',b'5',b'8',b'a',b'L',b'F',b'J',b'M',b'G',b'R',b'a',b'N',b'q',b'S',b'g',b'W',b'e',b'7',
    b'R',b'K',b'R',b'A',b'B',b'z',b'6',b'v',b'S',b'p',b'w',b'n',b'e',b'x',b'k',b'E',b'r',b'j',b'f',b'Y',b'x',b'8',b'9',b'z',b'e',b'T',b'6',b'E',b'G',b'v',b'9',b'f',
    b'D',b'A',b'N',b'v',b'y',b'U',b'7',b'D',b'M',b'2',b'E',b'5',b'W',b'G',b'6',b'b',b'9',b'q',b'g',b'Y',b'F',b'f',b'k',b'q',b'Q',b'E',b'x',b'Y',b'C',b'R',b'G',b'6',
    b'R',b'h',b'4',b'J',b'd',b'U',b'D',b'b',b'9',b'b',b'8',b'r',b'f',b'V',b'd',b'g',b'b',b'2',b'z',b'Z',b'd',b'm',b'X',b'v',b'j',b'Y',b'd',b'w',b'K',b'8',b'G',b'r',
    b'v',b'j',b'N',b'y',b'c',b'h',b'u',b'5',b'z',b'g',b'J',b'H',b'a',b'Z',b'b',b'z',b'G',b'C',b'r',b'P',b'f',b'y',b'P',b'6',b'F',b'P',b'h',b'7',b'9',b'w',b'7',b'y',
    b'R',b'3',b'n',b'E',b'h',b'G',b'D',b'4',b'm',b'Y',b'E',b'q',b'k',b'a',b'f',b'a',b'R',b'B',b'q',b't',b'W',b'E',b'T',b'p',b'H',b'7',b'k',b'X',b'2',b'd',b'X',b'6',
    b'W',b'n',b'H',b'm',b'w',b'M',b'i',b'Y',b'M',b'E',b'F',b'5',b'R',b'p',b'p',b'y',b'c',b'b',b'q',b'R',b'9',b'Y',b't',b'T',b'7',b'w',b'u',b'K',b'M',b'Q',b'z',b'n',
    b'P',b'7',b'g',b'x',b'6',b'R',b'4',b'x',b'N',b'v',b'w',b'M',b'6',b'j',b'K',b'v',b'7',b'a',b'Y',b'4',b'a',b'M',b'6',b'n',b'z',b'3',b'E',b'2',b'V',b'N',b'4',b'i',
    b'E',b'f',b'u',b'W',b'J',b'W',b'e',b'8',b'3',b'Q',b'e',b'a',b'F',b'P',b'c',b'3',b'P',b'k',b'i',b'z',b'd',b'q',b'm',b'q',b'M',b'a',b'd',b'8',b'D',b'3',b'F',b'M',
    b'e',b'd',b'E',b'j',b'z',b'V',b'e',b'd',b'z',b'H',b'D',b'J',b'8',b'X',b'g',b'E',b'i',b'u',b'c',b'7',b'A',b'w',b'S',b'J',b'2',b'A',b'e',b'8',b'r',b'q',b'C',b'm',
    b'9',b'9',b'a',b'g',b'2',b'y',b'y',b'P',b'M',b'e',b'8',b'3',b'T',b'r',b'm',b'8',b'j',b'v',b'r',b'p',b'M',b'Z',b'Y',b'g',b'a',b'9',b'2',b'd',b'H',b'B',b'm',b'9',
    b'4',b'6',b'a',b'Z',b'V',b'u',b'S',b'H',b'g',b'3',b'X',b'h',b'i',b'N',b'3',b'B',b'S',b'E',b'k',b'9',b'k',b'2',b'9',b'R',b'A',b'i',b'3',b'L',b'X',b'M',b'B',b'S',
    b'4',b'S',b'F',b'F',b'F',b'w',b'u',b'd',b'M',b'T',b'9',b'K',b'B',b'7',b'R',b'U',b'R',b'8',b'D',b'8',b'T',b'5',b'U',b't',b'E',b'R',b'x',b'n',b'x',b'h',b'v',b'k',
    b'B',b'N',b'k',b'E',b'U',b'T',b't',b'p',b'r',b'u',b'Z',b'h',b't',b'E',b'4',b'i',b'P',b'z',b'f',b'z',b'q',b'M',b'p',b'f',b'A',b'K',b'2',b'D',b't',b'j',b'f',b'c',
    b'Y',b'E',b'N',b'M',b'x',b'k',b'g',b'7',b'T',b'U',b'2',b'c',b'd',b'V',b'g',b'2',b'z',b'L',b'i',b'j',b'Y',b'q',b'b',b'T',b'A',b'y',b'v',b'a',b't',b'N',b'5',b't',
    b'Z',b'5',b'n',b'D',b'a',b'y',b'G',b'n',b'P',b'x',b'V',b'k',b'M',b'8',b't',b'J',b'Z',b'G',b'g',b'5',b'9',b'R',b'h',b'P',b'P',b'J',b'N',b'X',b'p',b'G',b'J',b'p',
    b'2',b'y',b'A',b'v',b'd',b'G',b'U',b'z',b'3',b'V',b'M',b'y',b'q',b'U',b'N',b'M',b'Y',b'p',b'B',b'Z',b'U',b'h',b'j',b'q',b'z',b'q',b'x',b'w',b'7',b'd',b'J',b'Q',
    b'u',b'F',b'q',b'3',b'm',b'9',b'c',b'Q',b'W',b'd',b'6',b'7',b'b',b'V',b'M',b'7',b'P',b'j',b'r',b'k',b'9',b'h',b'R',b'z',b'm',b'b',b'i',b'B',b'u',b'E',b'L',b'9',
    b'k',b'v',b'h',b'h',b'W',b'2',b'K',b'e',b'M',b'U',b'Q',b'p',b'A',b'Q',b'Y',b'J',b'G',b'E',b'T',b'U',b'L',b'f',b'q',b'G',b'4',b'z',b'K',b'K',b'y',b'a',b'U',b'W',
    b'K',b'D',b'P',b'c',b'N',b'D',b'V',b'S',b'Y',b'6',b'T',b'p',b'R',b'y',b'y',b'J',b'a',b'T',b'J',b'W',b'Q',b'9',b'p',b'F',b'P',b'X',b'y',b'k',b'9',b'z',b'z',b'4',
    b'G',b'd',b'a',b'z',b'X',b'n',b'h',b'4',b'J',b'P',b'W',b'V',b'D',b'r',b'U',b'm',b'a',b'8',b'a',b'b',b'X',b'F',b'J',b'X',b'L',b'4',b'S',b'X',b'5',b'W',b'p',b'W',
    b'h',b'y',b'x',b'B',b'f',b'd',b'C',b'X',b'w',b'7',b'r',b'g',b'V',b'T',b'H',b'a',b'i',b'4',b'N',b'v',b'c',b'w',b'n',b'2',b'3',b'A',b'i',b'A',b'J',b'9',b'N',b'c',
    b'z',b'7',b'n',b'n',b'3',b'n',b'h',b'n',b'i',b'R',b'i',b'b',b'E',b'h',b'k',b'U',b'c',b'c',b'U',b'6',b'f',b'x',b'q',b'N',b'y',b'H',b'M',b'e',b'J',b'B',b'U',b'B',
    b'r',b'g',b'a',b'8',b'V',b'a',b'G',b'V',b'y',b'u',b'c',b'c',b'v',b'C',b'H',b'W',b'y',b'g',b'z',b'Q',b'2',b'4',b'k',b'S',b'm',b'f',b'e',b'G',b'H',b'v',b'Q',b'3',
    b'P',b'e',b'f',b'S',b'V',b'P',b'c',b'U',b'e',b'3',b'P',b'x',b'd',b'c',b'7',b'c',b'f',b'g',b'D',b'w',b'2',b't',b'q',b'y',b'g',b'2',b'Q',b'V',b'4',b'K',b'a',b'Q',
    b'g',b'B',b'b',b'L',b'x',b'9',b'm',b'a',b'K',b'4',b'i',b'x',b'g',b'Q',b'M',b'9',b'W',b'N',b'2',b'w',b'p',b'v',b'2',b'k',b'B',b'y',b'9',b'k',b'A',b'c',b'f',b'Z',
    b'D',b'R',b'A',b'S',b'd',b'v',b'w',b'f',b'f',b'q',b't',b'K',b'3',b'j',b'x',b'D',b'G',b'P',b'n',b'u',b'r',b'v',b'U',b'k',b'A',b'2',b'd',b'R',b'N',b'T',b'G',b'4',
    b'B',b'g',b'k',b't',b'h',b'7',b'J',b'k',b'F',b'A',b'C',b'g',b'W',b'g',b'J',b'F',b'z',b'S',b'Q',b'c',b'v',b'M',b'b',b'D',b'e',b'H',b'Q',b'S',b'j',b'v',b'G',b'E',
    b'R',b'k',b'f',b'i',b'P',b'E',b'F',b'N',b'6',b'y',b'p',b'b',b't',b'M',b'c',b'Q',b'B',b'7',b'g',b'w',b'J',b'7',b'3',b'd',b'V',b'E',b'm',b'z',b'6',b'6',b'P',b'P',
    b'd',b'i',b'r',b'J',b'H',b'D',b'H',b'J',b'r',b'b',b'n',b'v',b'z',b'W',b'e',b'u',b'g',b'B',b'u',b'Z',b'2',b'm',b'D',b'5',b'h',b'F',b'X',b'B',b'2',b'r',b'6',b'w',
    b'u',b'Y',b'4',b'N',b'X',b'K',b'a',b'v',b'V',b'3',b'j',b'B',b'r',b'r',b'C',b'c',b'w',b'R',b'g',b'S',b'8',b'V',b'b',b'F',b'2',b'N',b'M',b'c',b'K',b'8',b'Y',b'E',
    b'E',b'N',b'K',b'X',b'K',b'V',b'B',b'x',b'n',b'Q',b'p',b'a',b'q',b'f',b'k',b't',b'z',b'Y',b'E',b'P',b'Z',b'y',b'n',b'a',b'c',b'B',b'V',b'a',b'x',b'b',b'd',b'X',
    b'r',b'd',b'8',b'P',b'H',b'F',b'v',b'r',b'V',b'5',b'g',b'J',b'w',b'6',b'i',b'h',b'd',b'd',b'p',b'J',b'c',b'c',b'Y',b'S',b'q',b'W',b'm',b'U',b'5',b'G',b'b',b'H',
    b'N',b'z',b'E',b'Z',b'K',b'E',b'y',b'M',b'c',b'G',b'i',b'd',b'w',b'Z',b'D',b'N',b'N',b'w',b'S',b't',b'g',b'y',b'a',b'Y',b'b',b'H',b'e',b'M',b'N',b'f',b'Y',b'Y',
    b'7',b'a',b'9',b'b',b'M',b'U',b'k',b'a',b'V',b'k',b'C',b'n',b'a',b'k',b'U',b'H',b'A',b'M',b'i',b'v',b'k',b't',b'a',b'd',b'i',b'3',b'F',b'd',b'5',b'2',b'A',b'p',
    b'U',b'c',b'J',b'U',b'R',b'h',b'G',b'd',b'A',b'Y',b'v',b'q',b'X',b'c',b'w',b'r',b'x',b'4',b'j',b'3',b'4',b'b',b'F',b'd',b'a',b'L',b'N',b'J',b'3',b'Z',b'g',b'6',
    b'W',b'Q',b'R',b'u',b'P',b't',b'M',b'A',b'3',b'F',b'6',b'y',b'K',b'Y',b'G',b'2',b't',b'v',b'u',b'p',b'w',b'b',b'G',b'S',b'K',b'5',b'p',b'4',b'd',b'E',b'w',b'6',
    b'g',b't',b'V',b'4',b'b',b'2',b'n',b'b',b'Z',b'3',b'3',b'f',b'm',b'd',b'2',b'c',b'a',b'm',b'j',b'X',b'U',b'E',b'D',b'6',b'6',b'F',b'w',b'H',b'9',b'7',b'Z',b'Y',
    b'd',b'X',b'C',b'K',b'i',b'g',b'p',b'F',b'Y',b'n',b'2',b'b',b'F',b'4',b'R',b'u',b'V',b'k',b'f',b'd',b'J',b'i',b'a',b'b',b'X',b'H',b'7',b'v',b'K',b'a',b'Q',b'i',
    b'W',b'M',b'j',b'M',b'i',b'a',b'i',b'n',b'F',b'h',b'r',b'q',b'4',b'w',b'x',b'm',b'4',b'q',b'y',b'F',b'8',b'w',b'i',b'4',b'D',b'B',b'A',b'L',b'B',b'U',b'u',b'K',
    b'v',b'K',b'n',b'a',b'Q',b'i',b'e',b'k',b'v',b'Q',b'U',b'5',b'w',b'Q',b'c',b'r',b'A',b'6',b'M',b'w',b'y',b'g',b'n',b'e',b'v',b'K',b'7',b'W',b'u',b'2',b'y',b'f',
    b'Q',b'u',b'e',b'r',b'y',b'a',b'w',b'V',b'p',b'f',b'Q',b'z',b'C',b'u',b'i',b'i',b'9',b'S',b'P',b'q',b'L',b'r',b'C',b'H',b'S',b'3',b'E',b'p',b'8',b'S',b'm',b'Q',
    b'S',b'K',b'r',b'V',b'b',b'J',b'R',b'm',b'w',b'c',b'n',b'Q',b'N',b'Q',b'4',b'M',b'u',b'f',b'X',b'S',b'f',b'U',b'Z',b'x',b'U',b'4',b'j',b'K',b'4',b'G',b'z',b'X',
    b'7',b'Q',b'j',b'R',b'h',b'i',b'G',b'm',b'q',b'c',b'V',b'T',b'x',b'U',b'a',b'E',b'b',b'Q',b'q',b'E',b'i',b'F',b'K',b'7',b'K',b'i',b'R',b'J',b'5',b'Y',b'F',b'V',
    b'B',b'7',b'R',b'8',b'M',b'i',b'f',b'j',b'Z',b'w',b'j',b'b',b'B',b'u',b'p',b'N',b'Y',b'r',b'S',b'r',b'f',b'h',b'E',b'J',b'T',b'B',b'P',b'R',b'D',b'V',b'K',b'A',
    b'Z',b'A',b'R',b'j',b'z',b'f',b'B',b'i',b'Y',b'L',b'F',b'G',b'V',b'Y',b'w',b'R',b'C',b'P',b'G',b'm',b'9',b'7',b'C',b'5',b'e',b'y',b'w',b'N',b'K',b'N',b'a',b'Q',
    b'j',b'a',b'W',b'3',b'2',b'f',b'G',b'w',b'n',b'M',b'6',b'F',b'u',b'K',b'8',b'g',b'8',b'M',b'G',b'r',b'e',b'9',b'Z',b'z',b'y',b'2',b'G',b'U',b'k',b'G',b'6',b'm',
    b'A',b'D',b'4',b'n',b'b',b'8',b'a',b'q',b'S',b'm',b'S',b'6',b'5',b'R',b'5',b'D',b'5',b'S',b'B',b'g',b'X',b'T',b'8',b'Q',b'V',b'd',b'A',b'n',b'g',b'y',b'8',b'a',
    b'h',b'7',b'K',b'9',b'H',b'D',b'J',b'F',b'w',b'G',b'4',b'w',b'T',b'J',b'F',b'f',b'i',b'8',b'X',b'e',b'B',b'J',b'K',b'H',b'7',b'V',b'y',b'X',b'7',b'E',b'8',b'S',
    b'A',b'd',b'b',b'w',b'S',b'8',b'Y',b'a',b'J',b'd',b'j',b'E',b'V',b'J',b'T',b'E',b'U',b'R',b'5',b'7',b'V',b'M',b'E',b'v',b'D',b'3',b'z',b'5',b'r',b'k',b'z',b'v',
    b'e',b'm',b'A',b'7',b'P',b'8',b'j',b'X',b'E',b'f',b'Q',b'q',b'8',b'D',b'g',b'y',b'8',b'j',b'A',b'e',b'B',b'c',b'c',b'M',b'z',b'k',b'2',b'c',b'q',b'v',b'v',b'y',
    b'Q',b'y',b'h',b'g',b'p',b'v',b'M',b'm',b'm',b'C',b'G',b'D',b'k',b'8',b'u',b'T',b'n',b'Q',b'H',b'G',b'H',b'f',b'b',b'J',b'j',b'5',b'X',b'c',b'i',b'7',b'7',b'q',
    b'b',b'R',b'8',b'b',b'b',b'z',b'f',b'f',b'h',b'Y',b'Q',b'7',b'u',b'B',b'X',b'e',b'i',b'j',b'M',b'q',b'C',b'T',b'M',b'v',b't',b'J',b'J',b'w',b'b',b'F',b'v',b'J',
    b'm',b'e',b'2',b'u',b'e',b'8',b'L',b'V',b'G',b'q',b'A',b'j',b'm',b'7',b'm',b'g',b'm',b'5',b'i',b'r',b'p',b'p',b'U',b'y',b'F',b'6',b'f',b'b',b'u',b'6',b'q',b'L',
    b'M',b'E',b't',b'V',b'W',b'C',b't',b'e',b'p',b'w',b'a',b'n',b'w',b'y',b'X',b'h',b'8',b'e',b'G',b'C',b'H',b'q',b'r',b'X',b'G',b'9',b'c',b'h',b'7',b'k',b'8',b'M',
    b'G',b'b',b'a',b'm',b'Y',b'Q',b'w',b'8',b'J',b'z',b'a',b'F',b'r',b'4',b'W',b'M',b'j',b'P',b'q',b'a',b'z',b'U',b'y',b'u',b'3',b'b',b'Z',b'f',b'Y',b'5',b'7',b'g',
    b'N',b'M',b'h',b'M',b'a',b'3',b'C',b'K',b'6',b'6',b'f',b'a',b'p',b'i',b'f',b'q',b'k',b'T',b'i',b'z',b'w',b'f',b'Z',b'c',b'H',b'L',b'X',b'g',b'6',b'm',b'g',b'r',
    b'w',b'Y',b'u',b'K',b'8',b'L',b'p',b'8',b'P',b'R',b'A',b'R',b'A',b'b',b'Z',b'V',b'a',b'x',b'V',b'c',b'G',b'A',b'H',b't',b'Y',b'6',b'P',b'T',b'L',b'W',b'N',b'z',
    b'g',b'z',b'k',b'd',b'E',b'v',b'C',b't',b'Z',b'M',b'Z',b'K',b'4',b'w',b'9',b'5',b'D',b'W',b'f',b'U',b'8',b'5',b'u',b'6',b'b',b'5',b'B',b'8',b'g',b'y',b'C',b'E',
    b'Q',b'z',b'e',b'9',b'p',b'N',b'S',b'P',b'D',b'D',b'f',b'x',b'k',b'Z',b'4',b'R',b'v',b'X',b'V',b'k',b'p',b'b',b'n',b't',b'c',b'F',b'R',b'e',b'x',b'9',b'C',b'D',
    b'J',b'2',b'6',b'f',b'Z',b'D',b'w',b'J',b'R',b'j',b'j',b'9',b'b',b'w',b'N',b'N',b'p',b'R',b'f',b'Z',b'z',b'j',b'F',b'r',b'Q',b'e',b'F',b'x',b'f',b't',b'V',b'V',
    b'A',b'y',b'J',b'G',b'W',b'Z',b'H',b'r',b'D',b'5',b'M',b'u',b'H',b'V',b'L',b'N',b'U',b'V',b'X',b'z',b'j',b'9',b'r',b'v',b'e',b'd',b'R',b'c',b'u',b'V',b'x',b'r',
    b'c',b'6',b'k',b'L',b'h',b'q',b'w',b'U',b'W',b'Q',b'g',b'G',b'F',b'C',b't',b'E',b'a',b'D',b'h',b'x',b'9',b'5',b'P',b'R',b'Z',b'E',b'M',b'5',b'f',b'4',b'2',b't',
    b'A',b'6',b'f',b'r',b'X',b'G',b'X',b'Y',b'B',b'8',b'G',b'E',b'n',b'B',b'v',b'x',b'f',b'M',b'R',b'f',b'B',b'z',b'Y',b'3',b'2',b'q',b'z',b'G',b't',b'P',b'C',b'6',
    b'6',b'r',b'z',b'J',b'r',b'c',b'n',b'd',b'6',b'h',b'e',b'w',b'D',b'D',b'h',b'V',b'L',b'u',b'i',b'b',b'5',b'K',b'd',b'S',b'y',b'9',b'N',b'p',b'E',b'r',b'D',b'k',
    b'B',b'z',b'u',b'v',b'd',b'Q',b'p',b'K',b'5',b'm',b'J',b'r',b'b',b'Y',b'Z',b'7',b'p',b'M',b'J',b'F',b'E',b'q',b'x',b'f',b'E',b'K',b'U',b'U',b'4',b'f',b'a',b'6',
    b'g',b'5',b'a',b'q',b'D',b'U',b'8',b'F',b'y',b'R',b'a',b'P',b'5',b'5',b'x',b'z',b'6',b'V',b'T',b'P',b'D',b'm',b'y',b'7',b'U',b'5',b'C',b'A',b'7',b'Q',b'h',b'w',
    b'r',b'6',b'x',b'g',b'Q',b'i',b'b',b'K',b'F',b'p',b'B',b'X',b'Q',b'h',b'i',b'E',b'r',b'C',b'z',b'v',b'x',b'W',b'Q',b'6',b'p',b'6',b'b',b'M',b'K',b'V',b'x',b'u',
    b'k',b'd',b'R',b'S',b'k',b'Q',b'p',b'n',b'h',b'd',b'Q',b'Y',b'x',b'n',b'x',b'5',b'K',b't',b'5',b'w',b'A',b'5',b'p',b'k',b'F',b'z',b'W',b'p',b'j',b'U',b'y',b'V',
    b'x',b'G',b'm',b'y',b'L',b'A',b'X',b'H',b'G',b'A',b'a',b'J',b'5',b'E',b'P',b'q',b'E',b'U',b'7',b'p',b'6',b'A',b'9',b'n',b'd',b'G',b'D',b'g',b'i',b'h',b't',b'W',
    b'b',b'c',b'E',b'2',b'P',b'd',b'y',b'J',b'M',b'u',b'4',b'g',b'P',b'S',b'X',b'J',b'v',b'w',b'3',b'v',b'D',b'q',b'U',b'i',b'U',b'T',b'q',b'E',b'Y',b'5',b'2',b't',
    b'b',b'j',b'P',b'2',b'j',b'D',b'9',b'y',b'i',b'B',b'5',b'Y',b'3',b'X',b'L',b'w',b'm',b'V',b'X',b'z',b'X',b'r',b'Z',b'd',b'H',b'L',b'A',b'H',b'k',b'R',b'X',b'5',
    b'i',b'L',b'm',b'q',b'3',b'p',b'a',b'G',b'P',b'j',b'g',b'h',b'R',b'P',b'Y',b'U',b'z',b'M',b'5',b'R',b'M',b'A',b'E',b'Q',b'V',b'c',b'w',b'r',b'4',b'M',b'S',b'k',
    b'N',b'D',b'i',b'R',b'R',b'x',b't',b'q',b'T',b'i',b'u',b'N',b'K',b'R',b'x',b'Z',b'K',b'a',b'g',b'G',b'y',b'9',b'c',b'j',b'J',b'S',b'9',b'3',b'H',b'T',b'f',b'F',
    b'q',b'6',b'D',b'W',b'F',b'K',b'h',b'e',b'p',b'p',b'b',b'q',b'N',b'k',b'A',b'C',b'm',b'y',b'u',b'B',b'J',b'v',b'q',b'D',b'e',b'j',b'e',b'b',b'2',b'w',b'R',b't',
    b'J',b'N',b'j',b'F',b'T',b'A',b'8',b'L',b'm',b'X',b'i',b'T',b'g',b'j',b'c',b'V',b'4',b'V',b'h',b'2',b'h',b'R',b'p',b'2',b'9',b'k',b'c',b'c',b'G',b'D',b'h',b'z',
    b't',b'i',b'h',b't',b'W',b'R',b'n',b'Y',b'i',b'8',b'u',b'6',b'G',b'9',b'T',b'P',b'9',b'9',b'J',b'P',b'Y',b'R',b'h',b'X',b'K',b'z',b'h',b'L',b'W',b'r',b'C',b'U',
    b'2',b'L',b'T',b'k',b'2',b'm',b'6',b'W',b'L',b'P',b'T',b'Z',b'z',b't',b'i',b'H',b'5',b'G',b'w',b't',b'E',b'v',b'z',b'k',b'b',b'H',b'b',b'b',b'W',b'W',b'u',b'b',
    b'i',b'h',b'C',b'Q',b'n',b'H',b'N',b'u',b'5',b'u',b'K',b'X',b'r',b'M',b'W',b'U',b'3',b'Y',b'k',b'P',b'2',b'k',b'x',b'f',b'x',b'C',b'w',b'z',b'z',b'b',b'G',b'8',
    b'y',b'W',b'e',b'j',b'v',b'2',b'v',b'r',b't',b'q',b'z',b'p',b'Y',b'd',b'w',b'6',b'Z',b'D',b'J',b'L',b'9',b'F',b'z',b'G',b'U',b'4',b'a',b'8',b'H',b'6',b'U',b'a',
    b'q',b'7',b'y',b'Q',b'J',b'v',b'm',b'D',b'P',b'S',b'j',b'q',b'v',b't',b'n',b't',b'g',b'j',b'3',b't',b'8',b'f',b'K',b'K',b'7',b'b',b'W',b'd',b'F',b'i',b'N',b'K',
    b'a',b'R',b'V',b'V',b'V',b'v',b'm',b'A',b'Q',b'2',b'y',b'j',b'c',b't',b'f',b'k',b'j',b'7',b'X',b'y',b'j',b'b',b'U',b'F',b'w',b'W',b'3',b'9',b'6',b'A',b'S',b'J',
    b'p',b'q',b'2',b'Z',b'7',b'L',b'p',b'b',b'7',b'b',b'5',b'i',b'p',b'r',b'r',b'h',b'P',b'M',b'h',b'j',b'c',b'y',b'e',b'u',b'h',b'B',b'd',b'9',b'9',b'u',b'f',b'd',
    b'g',b'u',b'p',b'w',b'u',b'9',b'S',b'c',b'L',b'U',b'g',b'A',b'y',b'V',b'F',b'V',b'6',b'D',b'D',b'X',b'i',b'V',b'm',b'u',b'Y',b'P',b'J',b'v',b'L',b'T',b'A',b'F',
    b'M',b'Q',b'H',b'Z',b'6',b'v',b'8',b'p',b'A',b'L',b'P',b'z',b'C',b'V',b'a',b'C',b'h',b'X',b'j',b'W',b'8',b'G',b'z',b'j',b'd',b'M',b'4',b'u',b'x',b'w',b'H',b'g',
    b'V',b'q',b'K',b'z',b'b',b'g',b'2',b'3',b'D',b'N',b'y',b'G',b'X',b'F',b'T',b'v',b'T',b'L',b'y',b'v',b'L',b'9',b'g',b'c',b'C',b'R',b'8',b'L',b'A',b'7',b'Y',b'N',
    b't',b'n',b'R',b'6',b'b',b'n',b'm',b'9',b'i',b'h',b't',b'T',b'F',b'a',b'V',b'N',b'J',b'J',b'3',b'J',b'q',b'p',b'W',b'7',b'b',b'T',b'G',b'r',b'M',b'k',b'a',b'7',
    b'D',b'H',b'v',b'y',b'T',b'A',b'C',b'U',b'P',b'u',b'q',b'L',b'R',b'Y',b'4',b'q',b'h',b'y',b'f',b'F',b'J',b'x',b'K',b'7',b'N',b'B',b'v',b'3',b'a',b'Z',b'M',b't',
    b'U',b'x',b'8',b'9',b'V',b'E',b't',b'j',b'K',b'r',b'u',b'Y',b'Y',b'A',b'u',b'w',b'Y',b'2',b'y',b'Q',b'z',b'S',b'n',b'J',b'B',b'2',b't',b'X',b'x',b'K',b'z',b'g',
    b'6',b'd',b'n',b'i',b'7',b'Z',b'N',b'F',b'Q',b'6',b'w',b'N',b'r',b'b',b'k',b'd',b'W',b'X',b'S',b't',b'c',b'U',b'm',b'6',b'4',b'2',b'e',b'w',b'6',b'x',b'Z',b'a',
    b'Q',b'A',b'7',b'4',b'h',b'H',b'z',b'r',b'e',b'J',b'q',b'j',b'w',b'4',b'q',b'c',b'i',b'R',b'4',b'x',b'n',b'r',b'j',b'r',b'P',b'g',b'E',b'7',b't',b'k',b'b',b'Z',
    b'r',b'A',b'b',b'd',b'g',b'i',b'G',b'V',b'D',b'E',b'U',b'L',b'b',b'J',b'U',b'q',b'2',b'S',b'K',b'm',b'A',b'U',b'L',b'k',b'Q',b'4',b'N',b'p',b'k',b'G',b'C',b'6',
    b'R',b'Z',b'B',b'y',b'B',b'B',b'j',b'y',b'x',b'L',b'd',b'h',b'L',b'G',b'6',b'x',b'H',b'z',b'T',b'5',b'd',b'Y',b'4',b'2',b'm',b'q',b'Q',b'y',b'H',b'6',b'c',b'N',
    b'u',b'm',b'U',b'v',b'i',b'Y',b'Z',b'7',b'4',b'L',b'K',b'F',b'b',b'v',b'2',b'Y',b'h',b'x',b'8',b'a',b'R',b'w',b'q',b'x',b'E',b'a',b'T',b'y',b'm',b'C',b'2',b'Q',
    b'U',b'T',b'D',b'Q',b'v',b'u',b'M',b'9',b'D',b'8',b'r',b'8',b'b',b'm',b'p',b'E',b'7',b'C',b'T',b'9',b'B',b'A',b'G',b'k',b'b',b'G',b'z',b'Z',b'G',b'L',b'N',b'k',
    b'h',b'3',b'k',b'J',b'e',b'f',b'd',b'x',b'F',b'8',b'W',b'K',b'7',b'T',b'6',b'h',b'H',b'V',b'C',b'h',b'P',b'u',b'H',b'e',b'v',b'w',b'z',b'P',b'K',b'r',b'D',b'G',
    b'X',b'Z',b'B',b'X',b'f',b'H',b'Q',b'4',b'e',b'D',b'y',b'W',b'Z',b'6',b'4',b'K',b'A',b'e',b'a',b'F',b'S',b'N',b'h',b'x',b'S',b'W',b'J',b'c',b'E',b'P',b'g',b'j',
    b'a',b'w',b'T',b'm',b'Z',b'X',b'E',b'P',b'Y',b'R',b'M',b'2',b'R',b'2',b'X',b'N',b'F',b'X',b'Y',b'W',b'x',b'z',b'p',b'J',b'g',b'n',b'D',b'4',b'i',b'p',b'6',b'N',
    b'r',b'9',b'G',b'k',b'E',b'h',b'T',b'h',b'U',b'h',b'x',b'B',b'Q',b'9',b'H',b'7',b'w',b'U',b'P',b'Q',b'd',b'G',b'6',b'q',b'p',b'j',b'j',b'v',b'C',b'a',b'X',b'J',
    b'N',b'G',b'Y',b'w',b'f',b'H',b'C',b'x',b'F',b'k',b'z',b'3',b'9',b'r',b'h',b'8',b'7',b'5',b'V',b'i',b'V',b'C',b'R',b'q',b'x',b'N',b'2',b'2',b'i',b'W',b'F',b'U',
    b'7',b'T',b'H',b'f',b'z',b'E',b'a',b'n',b'u',b'Q',b't',b'U',b'Y',b'G',b't',b'3',b'A',b'm',b'r',b'6',b'd',b'f',b'e',b'n',b'e',b'z',b'F',b'u',b'U',b'N',b'8',b'm',
    b'h',b'p',b'R',b'N',b'S',b'H',b'6',b'6',b'V',b'M',b'S',b't',b'q',b'P',b'E',b'i',b'u',b'y',b'g',b'8',b'L',b'Q',b'Y',b'Y',b'G',b'e',b'W',b'W',b'C',b'G',b'y',b'b',
    b'y',b't',b'u',b'P',b'R',b'P',b'5',b'm',b'N',b'K',b'B',b'Z',b'w',b'f',b't',b'k',b'x',b'3',b'L',b'b',b'q',b'd',b'w',b'S',b'G',b'E',b'h',b'R',b'F',b'4',b'q',b'e',
    b'5',b'6',b'F',b'2',b'n',b'q',b'T',b'R',b'y',b'f',b'n',b'Y',b'h',b'2',b'F',b'u',b'x',b'M',b'i',b'i',b'h',b'w',b'G',b'C',b'Z',b'v',b'i',b'C',b'a',b'X',b'U',b'C',
    b'Y',b'8',b'd',b'h',b'R',b'x',b'V',b'n',b'v',b'G',b'i',b'D',b'a',b'U',b'p',b'U',b'a',b'e',b'b',b'F',b'w',b'P',b'd',b'X',b'n',b'K',b'h',b'9',b'H',b'r',b'b',b'g',
    b'2',b'f',b'm',b'X',b'k',b'm',b'q',b'6',b'n',b'5',b'b',b'G',b'H',b'd',b'R',b'9',b'D',b'U',b'c',b'r',b'Z',b'Y',b'W',b'S',b'Z',b'x',b'p',b't',b'x',b'y',b'4',b'k',
    b'j',b'F',b'U',b't',b'C',b'i',b'e',b'i',b'b',b'p',b'e',b'4',b'C',b'z',b'h',b'3',b'3',b'5',b'Q',b'P',b'n',b'G',b'i',b'A',b'8',b'c',b'Q',b'z',b'B',b'a',b'V',b'4',
    b'2',b'B',b'2',b'z',b'u',b'u',b'3',b'i',b'L',b'w',b'y',b'g',b'K',b'H',b'k',b'y',b'2',b'B',b'b',b'e',b'5',b'e',b'4',b'e',b'U',b'4',b'z',b'n',b'P',b'z',b'a',b'c',
    b'E',b'f',b'u',b'M',b'G',b'C',b'g',b'z',b'j',b'4',b'E',b'7',b'R',b't',b'D',b'K',b'c',b't',b'p',b'g',b'W',b'H',b'C',b'H',b'J',b'Q',b'J',b'c',b'F',b'5',b'4',b'W',
    b'K',b'7',b'j',b'h',b'A',b'T',b'K',b'z',b't',b'S',b'f',b'f',b'j',b'C',b'c',b'8',b'n',b'7',b'c',b'T',b'U',b'R',b'Q',b'E',b'7',b'A',b'W',b'Z',b'z',b'K',b'5',b'j',
    b'2',b'H',b'k',b'a',b'j',b'g',b'g',b'W',b'w',b'4',b'T',b'A',b'9',b'J',b'U',b'e',b'S',b'N',b'P',b'K',b'd',b'k',b'L',b'Q',b'G',b'Z',b'e',b'W',b'i',b'H',b'u',b'j',
    b'C',b'z',b'4',b'E',b'2',b'v',b'5',b'L',b'u',b'9',b'Z',b'a',b'9',b'A',b'b',b'C',b'M',b'G',b'X',b'B',b'C',b'2',b'Y',b'Z',b'e',b'U',b'n',b'E',b'5',b'Y',b'n',b'y',
    b'F',b'h',b'H',b'p',b'9',b'j',b'Y',b'F',b'V',b'w',b'Y',b'r',b'8',b'Q',b'f',b'C',b'J',b'4',b'T',b't',b'z',b'Q',b'N',b'M',b'e',b'7',b'4',b'3',b'y',b'E',b'M',b'm',
    b'b',b'S',b'c',b'h',b'w',b'a',b'X',b'E',b'd',b'E',b'z',b't',b'h',b'9',b'k',b'p',b'A',b'k',b'K',b'H',b'x',b'q',b'K',b'Z',b'B',b'u',b'a',b'9',b'3',b'U',b'U',b'u',
    b'8',b'E',b'D',b'v',b'y',b'k',b'W',b'Y',b'X',b'k',b'r',b'R',b'D',b'X',b'n',b'Q',b'V',b'd',b'e',b'D',b'g',b'x',b'E',b'V',b'Y',b'w',b'k',b'm',b'K',b'r',b'H',b'D',
    b't',b'2',b'6',b'N',b'U',b'g',b'3',b't',b'B',b'9',b't',b'u',b'M',b'D',b'z',b'Y',b'K',b'z',b'K',b'r',b'V',b'5',b'i',b'e',b'p',b'M',b'd',b't',b'w',b'6',b'a',b'f',
    b'f',b'W',b'k',b'L',b'i',b'g',b'M',b'V',b'M',b'Y',b'b',b'x',b'e',b'4',b'h',b'h',b'Y',b'g',b'w',b'Z',b'm',b'e',b'e',b'6',b'R',b'W',b'M',b'x',b'G',b'y',b'V',b'n',
    b'6',b'e',b'g',b'A',b'g',b'K',b'a',b'N',b'7',b'p',b'a',b'u',b'E',b'4',b'6',b'M',b't',b'X',b'h',b'g',b'b',b'j',b'p',b'5',b'x',b'x',b'B',b'P',b'3',b'J',b'M',b'7',
    b'j',b'Z',b'P',b'y',b'e',b'Q',b'Z',b'e',b't',b'j',b'3',b't',b'F',b'V',b'x',b'm',b'b',b'b',b'B',b'y',b'J',b'L',b'L',b'9',b'3',b'R',b'a',b'5',b'j',b'S',b'V',b't',
    b'e',b'2',b'6',b'm',b'H',b'w',b'r',b'w',b'r',b'6',b'Q',b'3',b'x',b'z',b'm',b'A',b'd',b'x',b't',b'E',b'H',b'c',b'Z',b'x',b'c',b'P',b'j',b'r',b'u',b'U',b'W',b'k',
    b'6',b'g',b'X',b'g',b'n',b'f',b'n',b'7',b'H',b'M',b'B',b't',b'v',b'6',b'v',b'x',b'g',b'M',b'f',b'e',b'2',b'w',b'm',b'y',b'd',b'H',b'S',b'q',b'c',b'K',b'U',b'H',
    b'2',b'X',b'h',b'd',b'p',b'Q',b'7',b'J',b'X',b'i',b'X',b'f',b'a',b'z',b'V',b'A',b'F',b'2',b'8',b'z',b'v',b'h',b'C',b'h',b'e',b'4',b'g',b'z',b'w',b'z',b'h',b'q',
    b'p',b'6',b'B',b'n',b'm',b'8',b'h',b'W',b'U',b'7',b'z',b'h',b'T',b'6',b'J',b'f',b'4',b'Z',b'n',b'Q',b'W',b'z',b'2',b'N',b'4',b't',b'g',b'7',b'u',b'4',b'X',b'2',
    b'C',b'F',b'L',b'n',b'J',b'n',b'm',b'j',b'3',b'P',b'3',b'Y',b'e',b'J',b'R',b'A',b'H',b'e',b'R',b'D',b'z',b'7',b'u',b'X',b'Y',b'y',b'D',b'w',b'J',b'm',b'G',b'U',
    b'P',b'H',b'5',b'S',b'd',b'a',b'F',b'F',b'Y',b'c',b'M',b'f',b'3',b'3',b'L',b'v',b'V',b'B',b'U',b'C',b'A',b'd',b'N',b'H',b'Q',b'h',b'7',b'8',b'4',b'r',b'p',b'G',
    b'v',b'M',b'D',b'H',b'7',b'e',b'E',b'r',b'i',b'K',b'Q',b'i',b'B',b'D',b'M',b'Z',b'p',b'c',b'R',b'G',b'u',b'c',b'H',b'a',b'N',b'k',b'E',b'f',b'9',b'R',b'7',b'x',
    b'6',b'3',b'5',b'u',b'x',b'3',b'h',b'v',b'p',b'6',b'q',b'r',b'j',b'u',b'f',b'W',b'T',b'q',b'P',b'n',b'Y',b'L',b'B',b'6',b'U',b'w',b'P',b'2',b'T',b'W',b'R',b'g',
    b'2',b'3',b'3',b'e',b'N',b'V',b'a',b'j',b'b',b'e',b'4',b'T',b'u',b'J',b'u',b'u',b'F',b'B',b'D',b'G',b'H',b'x',b'x',b'k',b'5',b'G',b'e',b'3',b'4',b'B',b'm',b'L',
    b'S',b'b',b'i',b't',b'T',b'p',b'M',b'D',b'Z',b'A',b'A',b'i',b'r',b'J',b'p',b'4',b'H',b'U',b'A',b'G',b'y',b'd',b'Q',b'5',b'U',b'R',b'F',b'8',b'q',b'a',b'S',b'H',
    b'n',b'5',b'z',b'9',b'g',b'3',b'u',b'R',b'H',b'm',b'G',b'm',b'b',b'p',b'c',b'L',b'Z',b'Y',b'u',b'm',b'i',b'K',b'A',b'Q',b'R',b'T',b'X',b'G',b't',b'b',b'8',b'7',
    b'7',b'6',b'w',b'M',b'N',b'f',b'R',b'G',b'r',b'L',b'm',b'q',b'n',b'7',b'5',b'k',b'X',b'8',b'g',b'u',b'K',b'7',b'Y',b'w',b'K',b'q',b'U',b'e',b'W',b'A',b'r',b'i',
    b'Z',b'a',b'p',b'q',b'L',b'5',b'P',b'u',b'n',b't',b'y',b'G',b'x',b'C',b'N',b'X',b'q',b'P',b'r',b'U',b'v',b'A',b'r',b'r',b'q',b'e',b'f',b'c',b'z',b'M',b'7',b'N',
    b'6',b'a',b'z',b'Z',b'a',b't',b'f',b'p',b'4',b'v',b'J',b'Y',b'j',b'h',b'M',b'D',b't',b'k',b'A',b'B',b'p',b'Q',b'A',b'y',b'x',b'X',b'7',b'p',b'S',b'8',b'm',b'M',
    b'y',b'K',b'B',b'A',b'5',b'2',b'7',b'b',b'y',b'R',b'K',b'q',b'A',b'u',b'3',b'J'];

const tests: &[adler32_test] = &[
    adler32_test { adler: 0x1, buf: null(), len: 0, expect: 0x1 },
    adler32_test { adler: 0x1, buf: c"".as_ptr() as *const u8, len: 1, expect: 0x10001 },
    adler32_test { adler: 0x1, buf: c"a".as_ptr() as *const u8, len: 1, expect: 0x620062 },
    adler32_test { adler: 0x1, buf: c"abacus".as_ptr() as *const u8, len: 6, expect: 0x8400270 },
    adler32_test { adler: 0x1, buf: c"backlog".as_ptr() as *const u8, len: 7, expect: 0xb1f02d4 },
    adler32_test { adler: 0x1, buf: c"campfire".as_ptr() as *const u8, len: 8, expect: 0xea10348 },
    adler32_test { adler: 0x1, buf: c"delta".as_ptr() as *const u8, len: 5, expect: 0x61a020b },
    adler32_test { adler: 0x1, buf: c"executable".as_ptr() as *const u8, len: 10, expect: 0x16fa0423 },
    adler32_test { adler: 0x1, buf: c"file".as_ptr() as *const u8, len: 4, expect: 0x41401a1 },
    adler32_test { adler: 0x1, buf: c"greatest".as_ptr() as *const u8, len: 8, expect: 0xefa0360 },
    adler32_test { adler: 0x1, buf: c"inverter".as_ptr() as *const u8, len: 8, expect: 0xf6f0370 },
    adler32_test { adler: 0x1, buf: c"jigsaw".as_ptr() as *const u8, len: 6, expect: 0x8bd0286 },
    adler32_test { adler: 0x1, buf: c"karate".as_ptr() as *const u8, len: 6, expect: 0x8a50279 },
    adler32_test { adler: 0x1, buf: c"landscape".as_ptr() as *const u8, len: 9, expect: 0x126a03ac },
    adler32_test { adler: 0x1, buf: c"machine".as_ptr() as *const u8, len: 7, expect: 0xb5302d6 },
    adler32_test { adler: 0x1, buf: c"nanometer".as_ptr() as *const u8, len: 9, expect: 0x12d803ca },
    adler32_test { adler: 0x1, buf: c"oblivion".as_ptr() as *const u8, len: 8, expect: 0xf220363 },
    adler32_test { adler: 0x1, buf: c"panama".as_ptr() as *const u8, len: 6, expect: 0x8a1026f },
    adler32_test { adler: 0x1, buf: c"quest".as_ptr() as *const u8, len: 5, expect: 0x6970233 },
    adler32_test { adler: 0x1, buf: c"resource".as_ptr() as *const u8, len: 8, expect: 0xf8d0369 },
    adler32_test { adler: 0x1, buf: c"secret".as_ptr() as *const u8, len: 6, expect: 0x8d10287 },
    adler32_test { adler: 0x1, buf: c"ultimate".as_ptr() as *const u8, len: 8, expect: 0xf8d0366 },
    adler32_test { adler: 0x1, buf: c"vector".as_ptr() as *const u8, len: 6, expect: 0x8fb0294 },
    adler32_test { adler: 0x1, buf: c"walrus".as_ptr() as *const u8, len: 6, expect: 0x918029f },
    adler32_test { adler: 0x1, buf: c"xeno".as_ptr() as *const u8, len: 4, expect: 0x45e01bb },
    adler32_test { adler: 0x1, buf: c"yelling".as_ptr() as *const u8, len: 7, expect: 0xbfe02f5 },
    adler32_test { adler: 0x1, buf: c"zero".as_ptr() as *const u8, len: 4, expect: 0x46e01c1 },
    adler32_test { adler: 0x1, buf: c"4BJD7PocN1VqX0jXVpWB".as_ptr() as *const u8, len: 20, expect: 0x3eef064d },
    adler32_test { adler: 0x1, buf: c"F1rPWI7XvDs6nAIRx41l".as_ptr() as *const u8, len: 20, expect: 0x425d065f },
    adler32_test { adler: 0x1, buf: c"ldhKlsVkPFOveXgkGtC2".as_ptr() as *const u8, len: 20, expect: 0x4f1a073e },
    adler32_test { adler: 0x1, buf: c"5KKnGOOrs8BvJ35iKTOS".as_ptr() as *const u8, len: 20, expect: 0x42290650 },
    adler32_test { adler: 0x1, buf: c"0l1tw7GOcem06Ddu7yn4".as_ptr() as *const u8, len: 20, expect: 0x43fd0690 },
    adler32_test { adler: 0x1, buf: c"MCr47CjPIn9R1IvE1Tm5".as_ptr() as *const u8, len: 20, expect: 0x3f770609 },
    adler32_test { adler: 0x1, buf: c"UcixbzPKTIv0SvILHVdO".as_ptr() as *const u8, len: 20, expect: 0x4c7c0703 },
    adler32_test { adler: 0x1, buf: c"dGnAyAhRQDsWw0ESou24".as_ptr() as *const u8, len: 20, expect: 0x48ac06b7 },
    adler32_test { adler: 0x1, buf: c"di0nvmY9UYMYDh0r45XT".as_ptr() as *const u8, len: 20, expect: 0x489a0698 },
    adler32_test { adler: 0x1, buf: c"2XKDwHfAhFsV0RhbqtvH".as_ptr() as *const u8, len: 20, expect: 0x44a906e6 },
    adler32_test { adler: 0x1, buf: c"ZhrANFIiIvRnqClIVyeD".as_ptr() as *const u8, len: 20, expect: 0x4a29071c },
    adler32_test { adler: 0x1, buf: c"v7Q9ehzioTOVeDIZioT1".as_ptr() as *const u8, len: 20, expect: 0x4a7706f9 },
    adler32_test { adler: 0x1, buf: c"Yod5hEeKcYqyhfXbhxj2".as_ptr() as *const u8, len: 20, expect: 0x4ce60769 },
    adler32_test { adler: 0x1, buf: c"GehSWY2ay4uUKhehXYb0".as_ptr() as *const u8, len: 20, expect: 0x48ae06e5 },
    adler32_test { adler: 0x1, buf: c"kwytJmq6UqpflV8Y8GoE".as_ptr() as *const u8, len: 20, expect: 0x51d60750 },
    adler32_test { adler: 0x1, buf: c"70684206568419061514".as_ptr() as *const u8, len: 20, expect: 0x2b100414 },
    adler32_test { adler: 0x1, buf: c"42015093765128581010".as_ptr() as *const u8, len: 20, expect: 0x2a550405 },
    adler32_test { adler: 0x1, buf: c"88214814356148806939".as_ptr() as *const u8, len: 20, expect: 0x2b450423 },
    adler32_test { adler: 0x1, buf: c"43472694284527343838".as_ptr() as *const u8, len: 20, expect: 0x2b460421 },
    adler32_test { adler: 0x1, buf: c"49769333513942933689".as_ptr() as *const u8, len: 20, expect: 0x2bc1042b },
    adler32_test { adler: 0x1, buf: c"54979784887993251199".as_ptr() as *const u8, len: 20, expect: 0x2ccd043d },
    adler32_test { adler: 0x1, buf: c"58360544869206793220".as_ptr() as *const u8, len: 20, expect: 0x2b68041a },
    adler32_test { adler: 0x1, buf: c"27347953487840714234".as_ptr() as *const u8, len: 20, expect: 0x2b84041d },
    adler32_test { adler: 0x1, buf: c"07650690295365319082".as_ptr() as *const u8, len: 20, expect: 0x2afa0417 },
    adler32_test { adler: 0x1, buf: c"42655507906821911703".as_ptr() as *const u8, len: 20, expect: 0x2aff0412 },
    adler32_test { adler: 0x1, buf: c"29977409200786225655".as_ptr() as *const u8, len: 20, expect: 0x2b8d0420 },
    adler32_test { adler: 0x1, buf: c"85181542907229116674".as_ptr() as *const u8, len: 20, expect: 0x2b140419 },
    adler32_test { adler: 0x1, buf: c"87963594337989416799".as_ptr() as *const u8, len: 20, expect: 0x2c8e043f },
    adler32_test { adler: 0x1, buf: c"21395988329504168551".as_ptr() as *const u8, len: 20, expect: 0x2b68041f },
    adler32_test { adler: 0x1, buf: c"51991013580943379423".as_ptr() as *const u8, len: 20, expect: 0x2af10417 },
    adler32_test { adler: 0x1, buf: c"*]+@!);({_$;}[_},?{?;(_?,=-][@".as_ptr() as *const u8, len: 30, expect: 0x7c9d0841 },
    adler32_test { adler: 0x1, buf: c"_@:_).&(#.[:[{[:)$++-($_;@[)}+".as_ptr() as *const u8, len: 30, expect: 0x71060751 },
    adler32_test { adler: 0x1, buf: c"&[!,[$_==}+.]@!;*(+},[;:)$;)-@".as_ptr() as *const u8, len: 30, expect: 0x7095070a },
    adler32_test { adler: 0x1, buf: c"]{.[.+?+[[=;[?}_#&;[=)__$$:+=_".as_ptr() as *const u8, len: 30, expect: 0x82530815 },
    adler32_test { adler: 0x1, buf: c"-%.)=/[@].:.(:,()$;=%@-$?]{%+%".as_ptr() as *const u8, len: 30, expect: 0x61250661 },
    adler32_test { adler: 0x1, buf: c"+]#$(@&.=:,*];/.!]%/{:){:@(;)$".as_ptr() as *const u8, len: 30, expect: 0x642006a3 },
    adler32_test { adler: 0x1, buf: c")-._.:?[&:.=+}(*$/=!.${;(=$@!}".as_ptr() as *const u8, len: 30, expect: 0x674206cb },
    adler32_test { adler: 0x1, buf: c":(_*&%/[[}+,?#$&*+#[([*-/#;%(]".as_ptr() as *const u8, len: 30, expect: 0x67670680 },
    adler32_test { adler: 0x1, buf: c"{[#-;:$/{)(+[}#]/{&!%(@)%:@-$:".as_ptr() as *const u8, len: 30, expect: 0x7547070f },
    adler32_test { adler: 0x1, buf: c"_{$*,}(&,@.)):=!/%(&(,,-?$}}}!".as_ptr() as *const u8, len: 30, expect: 0x69ea06ee },
    adler32_test { adler: 0x1, buf: c"e$98KNzqaV)Y:2X?]77].{gKRD4G5{mHZk,Z)SpU%L3FSgv!Wb8MLAFdi{+fp)c,@8m6v)yXg@]HBDFk?.4&}g5_udE*JHCiH=aL".as_ptr() as *const u8, len: 100, expect: 0x1b01e92 },
    adler32_test { adler: 0x1, buf: c"r*Fd}ef+5RJQ;+W=4jTR9)R*p!B;]Ed7tkrLi;88U7g@3v!5pk2X6D)vt,.@N8c]@yyEcKi[vwUu@.Ppm@C6%Mv*3Nw}Y,58_aH)".as_ptr() as *const u8, len: 100, expect: 0xfbdb1e96 },
    adler32_test { adler: 0x1, buf: c"h{bcmdC+a;t+Cf{6Y_dFq-{X4Yu&7uNfVDh?q&_u.UWJU],-GiH7ADzb7-V.Q%4=+v!$L9W+T=bP]$_:]Vyg}A.ygD.r;h-D]m%&".as_ptr() as *const u8, len: 100, expect: 0x47a61ec8 },
    adler32_test { adler: 0x1, buf: long_string.as_ptr(), len: 5552, expect: 0x8b81718f },
    adler32_test { adler: 0x7a30360d, buf: null(), len: 0, expect: 0x1 },
    adler32_test { adler: 0x6fd767ee, buf: c"".as_ptr() as *const u8, len: 1, expect: 0xd7c567ee },
    adler32_test { adler: 0xefeb7589, buf: c"a".as_ptr() as *const u8, len: 1, expect: 0x65e475ea },
    adler32_test { adler: 0x61cf7e6b, buf: c"abacus".as_ptr() as *const u8, len: 6, expect: 0x60b880da },
    adler32_test { adler: 0xdc712e2, buf: c"backlog".as_ptr() as *const u8, len: 7, expect: 0x9d0d15b5 },
    adler32_test { adler: 0xad23c7fd, buf: c"campfire".as_ptr() as *const u8, len: 8, expect: 0xfbfecb44 },
    adler32_test { adler: 0x85cb2317, buf: c"delta".as_ptr() as *const u8, len: 5, expect: 0x3b622521 },
    adler32_test { adler: 0x9eed31b0, buf: c"executable".as_ptr() as *const u8, len: 10, expect: 0xa6db35d2 },
    adler32_test { adler: 0xb94f34ca, buf: c"file".as_ptr() as *const u8, len: 4, expect: 0x9096366a },
    adler32_test { adler: 0xab058a2, buf: c"greatest".as_ptr() as *const u8, len: 8, expect: 0xded05c01 },
    adler32_test { adler: 0x5bff2b7a, buf: c"inverter".as_ptr() as *const u8, len: 8, expect: 0xc7452ee9 },
    adler32_test { adler: 0x605c9a5f, buf: c"jigsaw".as_ptr() as *const u8, len: 6, expect: 0x7899ce4 },
    adler32_test { adler: 0x51bdeea5, buf: c"karate".as_ptr() as *const u8, len: 6, expect: 0xf285f11d },
    adler32_test { adler: 0x85c21c79, buf: c"landscape".as_ptr() as *const u8, len: 9, expect: 0x98732024 },
    adler32_test { adler: 0x97216f56, buf: c"machine".as_ptr() as *const u8, len: 7, expect: 0xadf4722b },
    adler32_test { adler: 0x18444af2, buf: c"nanometer".as_ptr() as *const u8, len: 9, expect: 0xcdb34ebb },
    adler32_test { adler: 0xbe6ce359, buf: c"oblivion".as_ptr() as *const u8, len: 8, expect: 0xe8b7e6bb },
    adler32_test { adler: 0x843071f1, buf: c"panama".as_ptr() as *const u8, len: 6, expect: 0x389e745f },
    adler32_test { adler: 0xf2480c60, buf: c"quest".as_ptr() as *const u8, len: 5, expect: 0x36c90e92 },
    adler32_test { adler: 0x2d2feb3d, buf: c"resource".as_ptr() as *const u8, len: 8, expect: 0x9705eea5 },
    adler32_test { adler: 0x7490310a, buf: c"secret".as_ptr() as *const u8, len: 6, expect: 0xa3a63390 },
    adler32_test { adler: 0x97d247d4, buf: c"ultimate".as_ptr() as *const u8, len: 8, expect: 0xe6154b39 },
    adler32_test { adler: 0x93cf7599, buf: c"vector".as_ptr() as *const u8, len: 6, expect: 0x5e87782c },
    adler32_test { adler: 0x73c84278, buf: c"walrus".as_ptr() as *const u8, len: 6, expect: 0xbc84516 },
    adler32_test { adler: 0x228a87d1, buf: c"xeno".as_ptr() as *const u8, len: 4, expect: 0x4646898b },
    adler32_test { adler: 0xa7a048d0, buf: c"yelling".as_ptr() as *const u8, len: 7, expect: 0xb1654bc4 },
    adler32_test { adler: 0x1f0ded40, buf: c"zero".as_ptr() as *const u8, len: 4, expect: 0xd8a4ef00 },
    adler32_test { adler: 0xa804a62f, buf: c"4BJD7PocN1VqX0jXVpWB".as_ptr() as *const u8, len: 20, expect: 0xe34eac7b },
    adler32_test { adler: 0x508fae6a, buf: c"F1rPWI7XvDs6nAIRx41l".as_ptr() as *const u8, len: 20, expect: 0x33f2b4c8 },
    adler32_test { adler: 0xe5adaf4f, buf: c"ldhKlsVkPFOveXgkGtC2".as_ptr() as *const u8, len: 20, expect: 0xe7b1b68c },
    adler32_test { adler: 0x67136a40, buf: c"5KKnGOOrs8BvJ35iKTOS".as_ptr() as *const u8, len: 20, expect: 0xf6a0708f },
    adler32_test { adler: 0xb00c4a10, buf: c"0l1tw7GOcem06Ddu7yn4".as_ptr() as *const u8, len: 20, expect: 0xbd8f509f },
    adler32_test { adler: 0x2e0c84b5, buf: c"MCr47CjPIn9R1IvE1Tm5".as_ptr() as *const u8, len: 20, expect: 0xcc298abd },
    adler32_test { adler: 0x81238d44, buf: c"UcixbzPKTIv0SvILHVdO".as_ptr() as *const u8, len: 20, expect: 0xd7809446 },
    adler32_test { adler: 0xf853aa92, buf: c"dGnAyAhRQDsWw0ESou24".as_ptr() as *const u8, len: 20, expect: 0x9525b148 },
    adler32_test { adler: 0x5a692325, buf: c"di0nvmY9UYMYDh0r45XT".as_ptr() as *const u8, len: 20, expect: 0x620029bc },
    adler32_test { adler: 0x3275b9f, buf: c"2XKDwHfAhFsV0RhbqtvH".as_ptr() as *const u8, len: 20, expect: 0x70916284 },
    adler32_test { adler: 0x38371feb, buf: c"ZhrANFIiIvRnqClIVyeD".as_ptr() as *const u8, len: 20, expect: 0xd52706 },
    adler32_test { adler: 0xafc8bf62, buf: c"v7Q9ehzioTOVeDIZioT1".as_ptr() as *const u8, len: 20, expect: 0xeeb4c65a },
    adler32_test { adler: 0x9b07db73, buf: c"Yod5hEeKcYqyhfXbhxj2".as_ptr() as *const u8, len: 20, expect: 0xde3e2db },
    adler32_test { adler: 0xe75b214, buf: c"GehSWY2ay4uUKhehXYb0".as_ptr() as *const u8, len: 20, expect: 0x4171b8f8 },
    adler32_test { adler: 0x72d0fe6f, buf: c"kwytJmq6UqpflV8Y8GoE".as_ptr() as *const u8, len: 20, expect: 0xa66a05cd },
    adler32_test { adler: 0xf857a4b1, buf: c"70684206568419061514".as_ptr() as *const u8, len: 20, expect: 0x1f9a8c4 },
    adler32_test { adler: 0x54b8e14, buf: c"42015093765128581010".as_ptr() as *const u8, len: 20, expect: 0x49c19218 },
    adler32_test { adler: 0xd6aa5616, buf: c"88214814356148806939".as_ptr() as *const u8, len: 20, expect: 0xbbfc5a38 },
    adler32_test { adler: 0x11e63098, buf: c"43472694284527343838".as_ptr() as *const u8, len: 20, expect: 0x93434b8 },
    adler32_test { adler: 0xbe92385, buf: c"49769333513942933689".as_ptr() as *const u8, len: 20, expect: 0xfe1827af },
    adler32_test { adler: 0x49511de0, buf: c"54979784887993251199".as_ptr() as *const u8, len: 20, expect: 0xcba8221c },
    adler32_test { adler: 0x3db13bc1, buf: c"58360544869206793220".as_ptr() as *const u8, len: 20, expect: 0x14643fda },
    adler32_test { adler: 0xbb899bea, buf: c"27347953487840714234".as_ptr() as *const u8, len: 20, expect: 0x1604a006 },
    adler32_test { adler: 0xf6cd9436, buf: c"07650690295365319082".as_ptr() as *const u8, len: 20, expect: 0xb69f984c },
    adler32_test { adler: 0x9109e6c3, buf: c"42655507906821911703".as_ptr() as *const u8, len: 20, expect: 0xc43eead4 },
    adler32_test { adler: 0x75770fc, buf: c"29977409200786225655".as_ptr() as *const u8, len: 20, expect: 0x707751b },
    adler32_test { adler: 0x69b1d19b, buf: c"85181542907229116674".as_ptr() as *const u8, len: 20, expect: 0xf5bdd5b3 },
    adler32_test { adler: 0xc6132975, buf: c"87963594337989416799".as_ptr() as *const u8, len: 20, expect: 0x2fed2db3 },
    adler32_test { adler: 0xd58cb00c, buf: c"21395988329504168551".as_ptr() as *const u8, len: 20, expect: 0xc2a2b42a },
    adler32_test { adler: 0xb63b8caa, buf: c"51991013580943379423".as_ptr() as *const u8, len: 20, expect: 0xdf0590c0 },
    adler32_test { adler: 0x8a45a2b8, buf: c"*]+@!);({_$;}[_},?{?;(_?,=-][@".as_ptr() as *const u8, len: 30, expect: 0x1980aaf8 },
    adler32_test { adler: 0xcbe95b78, buf: c"_@:_).&(#.[:[{[:)$++-($_;@[)}+".as_ptr() as *const u8, len: 30, expect: 0xf58662c8 },
    adler32_test { adler: 0x4ef8a54b, buf: c"&[!,[$_==}+.]@!;*(+},[;:)$;)-@".as_ptr() as *const u8, len: 30, expect: 0x1f65ac54 },
    adler32_test { adler: 0x76ad267a, buf: c"]{.[.+?+[[=;[?}_#&;[=)__$$:+=_".as_ptr() as *const u8, len: 30, expect: 0x7b792e8e },
    adler32_test { adler: 0x569e613c, buf: c"-%.)=/[@].:.(:,()$;=%@-$?]{%+%".as_ptr() as *const u8, len: 30, expect: 0x1d61679c },
    adler32_test { adler: 0x36aa61da, buf: c"+]#$(@&.=:,*];/.!]%/{:){:@(;)$".as_ptr() as *const u8, len: 30, expect: 0x12ec687c },
    adler32_test { adler: 0xf67222df, buf: c")-._.:?[&:.=+}(*$/=!.${;(=$@!}".as_ptr() as *const u8, len: 30, expect: 0x740329a9 },
    adler32_test { adler: 0x74b34fd3, buf: c":(_*&%/[[}+,?#$&*+#[([*-/#;%(]".as_ptr() as *const u8, len: 30, expect: 0x374c5652 },
    adler32_test { adler: 0x351fd770, buf: c"{[#-;:$/{)(+[}#]/{&!%(@)%:@-$:".as_ptr() as *const u8, len: 30, expect: 0xeadfde7e },
    adler32_test { adler: 0xc45aef77, buf: c"_{$*,}(&,@.)):=!/%(&(,,-?$}}}!".as_ptr() as *const u8, len: 30, expect: 0x3fcbf664 },
    adler32_test { adler: 0xd034ea71, buf: c"e$98KNzqaV)Y:2X?]77].{gKRD4G5{mHZk,Z)SpU%L3FSgv!Wb8MLAFdi{+fp)c,@8m6v)yXg@]HBDFk?.4&}g5_udE*JHCiH=aL".as_ptr() as *const u8, len: 100, expect: 0x6b080911 },
    adler32_test { adler: 0xdeadc0de, buf: c"r*Fd}ef+5RJQ;+W=4jTR9)R*p!B;]Ed7tkrLi;88U7g@3v!5pk2X6D)vt,.@N8c]@yyEcKi[vwUu@.Ppm@C6%Mv*3Nw}Y,58_aH)".as_ptr() as *const u8, len: 100, expect: 0x355fdf73 },
    adler32_test { adler: 0xba5eba11, buf: c"h{bcmdC+a;t+Cf{6Y_dFq-{X4Yu&7uNfVDh?q&_u.UWJU],-GiH7ADzb7-V.Q%4=+v!$L9W+T=bP]$_:]Vyg}A.ygD.r;h-D]m%&".as_ptr() as *const u8, len: 100, expect: 0xb48bd8d8 },
    adler32_test { adler: 0x7712aa45, buf: long_string.as_ptr(), len: 5552, expect: 0x7dc51be2 },
];

unsafe fn hash(param: &adler32_test, adler32: adler32_func) {
    let adler: u32 = adler32(param.adler, param.buf, param.len as usize);
    assert_eq!(adler, param.expect);
}

macro_rules! TEST_ADLER32 {
    ($name:ident, $func:expr, $support_flag:expr) => {
        #[test]
        fn $name() {
            unsafe {
                if $support_flag == 0 {
                    return;
                }
                for param in tests {
                    hash(param, $func);
                }
            }
        }
    };
}

TEST_ADLER32!(c, adler32_c, 1);

#[cfg(feature = "disable_runtime_cpu_detection")]
TEST_ADLER32!(native, z::arch_functions::native.adler32, 1);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_neon")]
TEST_ADLER32!(neon, adler32_neon, test_cpu_features.arm.has_neon);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "power8_vsx", not(feature = "arm_neon")))]
TEST_ADLER32!(power8, adler32_power8, test_cpu_features.power.has_arch_2_07);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "ppc_vmx", not(any(feature = "arm_neon", feature = "power8_vsx"))))]
TEST_ADLER32!(vmx, adler32_vmx, test_cpu_features.power.has_altivec);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(feature = "riscv_rvv", not(any(feature = "arm_neon", feature = "power8_vsx", feature = "ppc_vmx"))))]
TEST_ADLER32!(rvv, adler32_rvv, test_cpu_features.riscv.has_rvv);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_ssse3")]
TEST_ADLER32!(ssse3, adler32_ssse3, test_cpu_features.x86.has_ssse3);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_avx2")]
TEST_ADLER32!(avx2, adler32_avx2, test_cpu_features.x86.has_avx2);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_avx512")]
TEST_ADLER32!(avx512, adler32_avx512, test_cpu_features.x86.has_avx512_common);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_avx512vnni")]
TEST_ADLER32!(avx512_vnni, adler32_avx512_vnni, test_cpu_features.x86.has_avx512vnni);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_lsx")]
TEST_ADLER32!(lsx, adler32_lsx, test_cpu_features.loongarch.has_lsx);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_lasx")]
TEST_ADLER32!(lasx, adler32_lasx, test_cpu_features.loongarch.has_lasx);
