use core::ffi::c_uint;
use core::mem::MaybeUninit;
use core::ptr::null_mut;
use z::inflate::inflate_state;
use z::inftrees::{codetype::*, *};

// Build and return state with length and distance decoding tables and index sizes set to fixed code decoding.
unsafe fn buildfixedtables(state: *mut inflate_state) {
    static mut lenfix: *mut code = null_mut();
    static mut distfix: *mut code = null_mut();
    static mut fixed: [code; 544] = [code(0, 0, 0); 544];

    // build fixed huffman tables
    let mut sym: usize;
    let mut bits: c_uint;
    static mut next: *mut code = null_mut();
    let lens = &raw mut (*state).lens as *mut u16;
    let work = &raw mut (*state).work as *mut u16;

    // literal/length table
    sym = 0;
    while sym < 144 {
        *lens.add(sym) = 8;
        sym += 1;
    }
    while sym < 256 {
        *lens.add(sym) = 9;
        sym += 1;
    }
    while sym < 280 {
        *lens.add(sym) = 7;
        sym += 1;
    }
    while sym < 288 {
        *lens.add(sym) = 8;
        sym += 1;
    }
    next = &raw mut fixed as *mut code;
    lenfix = next;
    bits = 9;
    zng_inflate_table(LENS, lens, 288, &raw mut next, &raw mut bits, work);

    // distance table
    sym = 0;
    while sym < 32 {
        *lens.add(sym) = 5;
        sym += 1;
    }
    distfix = next;
    bits = 5;
    zng_inflate_table(DISTS, lens, 32, &raw mut next, &raw mut bits, work);

    (*state).lencode = lenfix;
    (*state).lenbits = 9;
    (*state).distcode = distfix;
    (*state).distbits = 5;
}

//  Create fixed tables on the fly and write out a inffixed_tbl.rs file that is #include'd above.
//  makefixed() writes those tables to stdout, which would be piped to inffixed_tbl.rs.
unsafe fn makefixed() {
    let mut low: c_uint;
    let mut size: c_uint;
    let mut room: MaybeUninit<inflate_state> = MaybeUninit::uninit();
    let state: *mut inflate_state = room.as_mut_ptr();

    buildfixedtables(state);
    println!("/* inffixed_tbl.rs -- table for decoding fixed codes");
    println!(" * Generated automatically by makefixed().");
    println!(" */");
    println!();
    println!("/* WARNING: this file should *not* be used by applications.");
    println!(" * It is part of the implementation of this library and is");
    println!(" * subject to change. Applications should only use zlib.rs.");
    println!(" */");
    println!();
    println!("use crate::inftrees::code;");
    println!();
    size = 1 << 9;
    print!("pub static lenfix: [code; {}] = [", size);
    low = 0;
    loop {
        if (low % 7) == 0 {
            print!("\n    ");
        }
        let this = *(*state).lencode.add(low as usize);
        print!("code({},{},{})", this.bits, if (low & 127) == 99 { 64 } else { this.op }, this.val);
        low += 1;
        if low == size {
            break;
        }
        print!(",");
    }
    println!("\n];");
    size = 1 << 5;
    print!("\npub static distfix: [code; {}] = [", size);
    low = 0;
    loop {
        if (low % 6) == 0 {
            print!("\n    ");
        }
        let this = *(*state).distcode.add(low as usize);
        print!("code({},{},{})", this.bits, this.op, this.val);
        low += 1;
        if low == size {
            break;
        }
        print!(",");
    }
    println!("\n];");
}

// The output of this application can be piped out to recreate inffixed_tbl.rs
fn main() {
    unsafe { makefixed() }
}
