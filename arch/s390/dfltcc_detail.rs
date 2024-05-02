use crate::zutil::*;
use core::arch::asm;
use core::ffi::{c_char, c_int, c_uchar, c_uint, c_void};
use core::mem::zeroed;
use core::ptr::{copy, copy_nonoverlapping, null, null_mut};
use std::io::Write;

/*
   Tuning parameters.
 */
pub const DFLTCC_LEVEL_MASK: u16 = 0x2;
pub const DFLTCC_BLOCK_SIZE: u32 = 1048576;
pub const DFLTCC_FIRST_FHT_BLOCK_SIZE: usize = 4096;
pub const DFLTCC_DHT_MIN_SAMPLE_SIZE: u32 = 4096;
pub const DFLTCC_RIBM: u8 = 0;

/*
   Parameter Block for Query Available Functions.
 */
#[repr(C)]
pub struct dfltcc_qaf_param {
    pub fns: [u8; 16],
    pub reserved1: [u8; 8],
    pub fmts: [u8; 2],
    pub reserved2: [u8; 6],
}

pub const DFLTCC_SIZEOF_QAF: usize = 32;
const _: () = assert!(size_of::<dfltcc_qaf_param>() == DFLTCC_SIZEOF_QAF);

#[inline]
pub unsafe fn is_bit_set(bits: *const u8, n: c_int) -> bool {
    *bits.add((n / 8) as usize) & (1 << (7 - (n % 8))) != 0
}

#[inline]
pub unsafe fn clear_bit(bits: *mut u8, n: c_int) {
    *bits.add((n / 8) as usize) &= !(1 << (7 - (n % 8)));
}

pub const DFLTCC_FACILITY: c_int = 151;

#[inline]
pub unsafe fn is_dfltcc_enabled() -> bool {
    let mut facilities = [0u64; (DFLTCC_FACILITY / 64) as usize + 1];

    /* STFLE is supported since z9-109 and only in z/Architecture mode. When
     * compiling with -m31, gcc defaults to ESA mode, however, since the kernel
     * is 64-bit, it's always z/Architecture mode at runtime.
     */
    asm!("stfle 0({facilities})",
         facilities = in(reg_addr) facilities.as_mut_ptr(),
         inout("r0") facilities.len() - 1 => _);
    is_bit_set(facilities.as_ptr() as *const u8, DFLTCC_FACILITY)
}

pub const DFLTCC_FMT0: c_int = 0;

/*
   Parameter Block for Generate Dynamic-Huffman Table, Compress and Expand.
 */
pub const CVT_CRC32: u32 = 0;
pub const CVT_ADLER32: u32 = 1;
pub const HTT_FIXED: u32 = 0;
pub const HTT_DYNAMIC: u32 = 1;

/* Bit fields of the words of dfltcc_param_v0. Bit 0 is the last one of a word. */
macro_rules! bit_field {
    ($t:ty, $word:ident, $first:expr, $width:expr, $get:ident, $set:ident) => {
        #[inline(always)]
        pub fn $get(&self) -> $t {
            (self.$word >> $first) & ((1 << $width) - 1)
        }
        #[inline(always)]
        pub fn $set(&mut self, value: $t) {
            let mask: $t = (1 << $width) - 1;
            self.$word = (self.$word & !(mask << $first)) | ((value & mask) << $first);
        }
    };
}

#[repr(C)]
pub struct dfltcc_param_v0 {
    pub pbvn: u16,                     /* Parameter-Block-Version Number */
    pub mvn: u8,                       /* Model-Version Number */
    pub ribm: u8,                      /* Reserved for IBM use */
    pub word32: u32,                   /* cf */
    pub reserved64: [u8; 8],
    pub word128: u32,                  /* nt, cvt, htt, bcf, bcc, bhf, dhtgc, sbb, oesc */
    pub word160: u16,                  /* ifs */
    pub ifl: u16,                      /* Incomplete-Function Length */
    pub reserved192: [u8; 8],
    pub reserved256: [u8; 8],
    pub reserved320: [u8; 4],
    pub hl: u16,                       /* History Length */
    pub word368: u16,                  /* ho */
    pub cv: u32,                       /* Check Value */
    pub word416: u32,                  /* eobs, eobl */
    pub word448: u16,                  /* cdhtl */
    pub reserved464: [u8; 6],
    pub cdht: [u8; 288],               /* Compressed-Dynamic-Huffman Table */
    pub reserved: [u8; 24],
    pub ribm2: [u8; 8],                /* Reserved for IBM use */
    pub csb: [u8; 1152],               /* Continuation-State Buffer */
}

pub const DFLTCC_SIZEOF_GDHT_V0: usize = 384;
pub const DFLTCC_SIZEOF_CMPR_XPND_V0: usize = 1536;
const _: () = assert!(core::mem::offset_of!(dfltcc_param_v0, csb) == DFLTCC_SIZEOF_GDHT_V0);
const _: () = assert!(size_of::<dfltcc_param_v0>() == DFLTCC_SIZEOF_CMPR_XPND_V0);

impl dfltcc_param_v0 {
    bit_field!(u32, word32, 0, 1, cf, set_cf);         /* Continuation Flag */
    bit_field!(u32, word128, 31, 1, nt, set_nt);       /* New Task */
    bit_field!(u32, word128, 29, 1, cvt, set_cvt);     /* Check Value Type */
    bit_field!(u32, word128, 27, 1, htt, set_htt);     /* Huffman-Table Type */
    bit_field!(u32, word128, 26, 1, bcf, set_bcf);     /* Block-Continuation Flag */
    bit_field!(u32, word128, 25, 1, bcc, set_bcc);     /* Block Closing Control */
    bit_field!(u32, word128, 24, 1, bhf, set_bhf);     /* Block Header Final */
    bit_field!(u32, word128, 21, 1, dhtgc, set_dhtgc); /* DHT Generation Control */
    bit_field!(u32, word128, 8, 3, sbb, set_sbb);      /* Sub-Byte Boundary */
    bit_field!(u32, word128, 0, 8, oesc, set_oesc);    /* Operation-Ending-Supplemental Code */
    bit_field!(u16, word160, 0, 4, ifs, set_ifs);      /* Incomplete-Function Status */
    bit_field!(u16, word368, 0, 15, ho, set_ho);       /* History Offset */
    bit_field!(u32, word416, 17, 15, eobs, set_eobs);  /* End-of-block Symbol */
    bit_field!(u32, word416, 12, 4, eobl, set_eobl);   /* End-of-block Length */
    bit_field!(u16, word448, 0, 12, cdhtl, set_cdhtl); /* Compressed-Dynamic-Huffman Table Length */
}

#[inline]
pub unsafe fn oesc_msg(buf: *mut [u8; 64], oesc: u32) -> *const c_char {
    if oesc == 0x00 {
        null() /* Successful completion */
    } else {
        write!(&mut (&mut *buf)[..], "Operation-Ending-Supplemental Code is 0x{:02X}\0", oesc).unwrap();
        buf as *const c_char
    }
}

/*
   Rust wrapper for the DEFLATE CONVERSION CALL instruction.
 */
pub type dfltcc_cc = c_int;
pub const DFLTCC_CC_OK: dfltcc_cc = 0;
pub const DFLTCC_CC_OP1_TOO_SHORT: dfltcc_cc = 1;
pub const DFLTCC_CC_OP2_TOO_SHORT: dfltcc_cc = 2;
pub const DFLTCC_CC_OP2_CORRUPT: dfltcc_cc = 2;
pub const DFLTCC_CC_AGAIN: dfltcc_cc = 3;

pub const DFLTCC_QAF: c_int = 0;
pub const DFLTCC_GDHT: c_int = 1;
pub const DFLTCC_CMPR: c_int = 2;
pub const DFLTCC_XPND: c_int = 4;
pub const HBT_CIRCULAR: c_int = 1 << 7;
pub const HB_BITS: u32 = 15;
pub const HB_SIZE: usize = 1 << HB_BITS;

/* Return lengths of high (starting at param->ho) and low (starting at 0) fragments of the circular history buffer. */
#[inline]
unsafe fn get_history_lengths(param: *const dfltcc_param_v0, hl_high: &mut usize, hl_low: &mut usize) {
    *hl_high = MIN!((*param).hl as usize, HB_SIZE - (*param).ho() as usize);
    *hl_low = (*param).hl as usize - *hl_high;
}

#[inline]
pub unsafe fn dfltcc(
    r#fn: c_int,
    param: *mut c_void,
    op1: *mut *mut c_uchar,
    len1: *mut usize,
    op2: *mut *const c_uchar,
    len2: *mut usize,
    hist: *mut c_void,
) -> dfltcc_cc {
    let mut t2: *mut c_uchar = if !op1.is_null() { *op1 } else { null_mut() };
    let mut t3: usize = if !len1.is_null() { *len1 } else { 0 };
    let mut t4: *const c_uchar = if !op2.is_null() { *op2 } else { null() };
    let mut t5: usize = if !len2.is_null() { *len2 } else { 0 };
    let cc: c_int;

    asm!(
        ".insn rrf,0xb9390000,%r2,%r4,{hist},0",
        "ipm {cc}",
        inout("r2") t2,
        inout("r3") t3,
        inout("r4") t4,
        inout("r5") t5,
        cc = out(reg) cc,
        in("r0") r#fn,
        in("r1") param,
        hist = in(reg_addr) hist,
    );

    if !op1.is_null() {
        *op1 = t2;
    }
    if !len1.is_null() {
        *len1 = t3;
    }
    if !op2.is_null() {
        *op2 = t4;
    }
    if !len2.is_null() {
        *len2 = t5;
    }
    (cc >> 28) & 3
}

/*
   Extension of inflate_state and deflate_state. Must be doubleword-aligned.
*/
#[repr(C)]
pub struct dfltcc_state {
    pub param: dfltcc_param_v0,        /* Parameter block. */
    pub af: dfltcc_qaf_param,          /* Available functions. */
    pub msg: [u8; 64],                 /* Buffer for strm->msg */
}

macro_rules! ALIGN_UP {
    ($p:expr, $size:expr) => {
        ($p as usize + ($size - 1)) & !($size - 1)
    };
}
pub(crate) use ALIGN_UP;

macro_rules! GET_DFLTCC_STATE {
    ($state:expr) => {
        ($state as *mut u8).add(ALIGN_UP!(size_of_val(&*$state), 8)) as *mut dfltcc_state
    };
}
pub(crate) use GET_DFLTCC_STATE;

#[inline]
pub unsafe fn dfltcc_alloc_state(strm: *mut z_stream, size: c_uint, extension_size: c_uint) -> *mut c_void {
    ZALLOC!(strm, 1, ALIGN_UP!(size, 8) + extension_size as usize)
}

#[inline]
pub unsafe fn dfltcc_reset_state(dfltcc_state: *mut dfltcc_state) {
    /* Initialize available functions */
    if is_dfltcc_enabled() {
        dfltcc(DFLTCC_QAF, &raw mut (*dfltcc_state).param as *mut c_void, null_mut(), null_mut(), null_mut(), null_mut(), null_mut());
        copy(&raw const (*dfltcc_state).param as *const dfltcc_qaf_param, &raw mut (*dfltcc_state).af, 1);
    } else {
        (*dfltcc_state).af = zeroed();
    }

    /* Initialize parameter block */
    (*dfltcc_state).param = zeroed();
    (*dfltcc_state).param.set_nt(1);
    (*dfltcc_state).param.ribm = DFLTCC_RIBM;
}

#[inline]
pub unsafe fn dfltcc_copy_state(dst: *mut c_void, src: *const c_void, size: c_uint, extension_size: c_uint) {
    copy_nonoverlapping(src as *const u8, dst as *mut u8, ALIGN_UP!(size, 8) + extension_size as usize);
}

#[inline]
pub unsafe fn append_history(param: *mut dfltcc_param_v0, history: *mut c_uchar, mut buf: *const c_uchar, mut count: c_uint) {
    let offset: usize;
    let mut n: usize;

    /* Do not use more than 32K */
    if count as usize > HB_SIZE {
        buf = buf.add(count as usize - HB_SIZE);
        count = HB_SIZE as c_uint;
    }
    offset = ((*param).ho() as usize + (*param).hl as usize) % HB_SIZE;
    if offset + count as usize <= HB_SIZE {
        /* Circular history buffer does not wrap - copy one chunk */
        copy_nonoverlapping(buf, history.add(offset), count as usize);
    } else {
        /* Circular history buffer wraps - copy two chunks */
        n = HB_SIZE - offset;
        copy_nonoverlapping(buf, history.add(offset), n);
        copy_nonoverlapping(buf.add(n), history, count as usize - n);
    }
    n = (*param).hl as usize + count as usize;
    if n <= HB_SIZE {
        /* All history fits into buffer - no need to discard anything */
        (*param).hl = n as u16;
    } else {
        /* History does not fit into buffer - discard extra bytes */
        (*param).set_ho((((*param).ho() as usize + (n - HB_SIZE)) % HB_SIZE) as u16);
        (*param).hl = HB_SIZE as u16;
    }
}

#[inline]
pub unsafe fn get_history(param: *mut dfltcc_param_v0, history: *const c_uchar, buf: *mut c_uchar) {
    let (mut hl_high, mut hl_low): (usize, usize) = (0, 0);

    get_history_lengths(param, &mut hl_high, &mut hl_low);
    copy_nonoverlapping(history.add((*param).ho() as usize), buf, hl_high);
    copy_nonoverlapping(history, buf.add(hl_high), hl_low);
}
