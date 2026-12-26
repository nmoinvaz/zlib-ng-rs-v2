use core::ffi::c_uint;
use z::inftrees::{codetype::*, *};

// Build and return the length and distance decoding tables set to fixed code decoding.
fn buildfixedtables() -> (Vec<code>, Vec<code>) {
    let mut fixed: [code; 544] = [code(0, 0, 0); 544];

    // build fixed huffman tables
    let mut bits: c_uint;
    let mut next: usize = 0;
    let mut lens: [u16; 288] = [0; 288];
    let mut work: [u16; 288] = [0; 288];

    // literal/length table
    lens[..144].fill(8);
    lens[144..256].fill(9);
    lens[256..280].fill(7);
    lens[280..].fill(8);
    bits = 9;
    zng_inflate_table(LENS, &lens, &mut fixed, &mut next, &mut bits, &mut work);

    // distance table
    let distfix: usize = next;
    lens[..32].fill(5);
    bits = 5;
    zng_inflate_table(DISTS, &lens[..32], &mut fixed, &mut next, &mut bits, &mut work);

    (fixed[..distfix].to_vec(), fixed[distfix..next].to_vec())
}

//  Create fixed tables on the fly and write out a inffixed_tbl.rs file that is #include'd above.
//  makefixed() writes those tables to stdout, which would be piped to inffixed_tbl.rs.
fn makefixed() {
    let mut low: c_uint;
    let mut size: c_uint;
    let (lenfix, distfix) = buildfixedtables();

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
        let this = lenfix[low as usize];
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
        let this = distfix[low as usize];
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
    makefixed()
}
