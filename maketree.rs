/* maketree.rs -- make inffixed.rs table for decoding fixed codes
 * Copyright (C) 1998 Mark Adler
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* WARNING: this file should *not* be used by applications. It is
   part of the implementation of the compression library and is
   subject to change. Applications should only use zlib.rs.
 */

/* This program is included in the distribution for completeness.
   You do not need to compile or run this program since inffixed.rs
   is already included in the distribution.  To use this program
   you need to compile zlib with BUILDFIXED defined and then compile
   and link this program with the zlib library.  Then the output of
   this program can be piped to inffixed.rs. */

use std::process::exit;
use z::inftrees::*;
use z::zutil::*;

/* showtree is only used for debugging purposes */
#[allow(dead_code)]
unsafe fn showtree(b: uInt, t: *mut inflate_huft, d: usize) {
    let mut e: uInt;
    let p = " ".repeat(2 * d);

    println!("{}[{}]", p, 1 << b);
    for i in 0..1 << b {
        let h = *t.add(i);
        e = h.word.what.Exop as uInt;
        if e == 0 { /* simple code */
            println!("{}{}({}): literal={}", p, i, h.word.what.Bits, h.base);
        } else if e & 16 != 0 { /* length */
            println!("{}{}({}): length/distance={}+({})", p, i, h.word.what.Bits, h.base, e & 15);
        } else if e & 64 == 0 { /* next table */
            println!("{}{}({}): *sub table*", p, i, h.word.what.Bits);
            showtree(e, t.add(i + h.base as usize), d + 1);
        } else if e & 32 != 0 { /* end of block */
            println!("{}{}({}): end of block", p, i, h.word.what.Bits);
        } else { /* bad code */
            println!("{}{}: bad code", p, i);
        }
    }
}

/* generate initialization table for an inflate_huft structure array */
unsafe fn maketree(b: uInt, t: *mut inflate_huft) {
    let mut e: uInt;
    let mut i: usize;

    i = 0;
    loop {
        let h = *t.add(i);
        e = h.word.what.Exop as uInt;
        if e != 0 && e & (16 + 64) == 0 { /* table pointer */
            eprintln!("maketree: cannot initialize sub-tables!");
            exit(1);
        }
        if i % 5 == 0 {
            print!("\n   ");
        }
        print!(" huft({},{},{})", h.word.what.Exop, h.word.what.Bits, h.base);
        i += 1;
        if i == 1 << b {
            break;
        }
        print!(",");
    }
    println!();
}

/* create the fixed tables in Rust initialization syntax */
fn main() {
    let r: std::ffi::c_int;
    let (mut bl, mut bd): (uInt, uInt) = (0, 0);
    let mut tl: *mut inflate_huft = std::ptr::null_mut();
    let mut td: *mut inflate_huft = std::ptr::null_mut();
    let mut z: z_stream = unsafe { std::mem::zeroed() };

    z.zalloc = Some(zcalloc);
    z.opaque = std::ptr::null_mut();
    z.zfree = Some(zcfree);
    r = unsafe { inflate_trees_fixed(&mut bl, &mut bd, &mut tl, &mut td, &mut z) };
    if r != 0 {
        eprintln!("inflate_trees_fixed error {}", r);
        return;
    }
    /* println!("Literal/Length Tree:");
       showtree(bl, tl, 1);
       println!("Distance Tree:");
       showtree(bd, td, 1); */
    println!("/* inffixed.rs -- table for decoding fixed codes");
    println!(" * Generated automatically by the maketree.rs program");
    println!(" */");
    println!();
    println!("/* WARNING: this file should *not* be used by applications. It is");
    println!("   part of the implementation of the compression library and is");
    println!("   subject to change. Applications should only use zlib.rs.");
    println!(" */");
    println!();
    println!("use crate::inftrees::{{huft, inflate_huft}};");
    println!("use crate::zutil::uInt;");
    println!();
    println!("pub static fixed_bl: uInt = {};", bl);
    println!("pub static fixed_bd: uInt = {};", bd);
    print!("pub static fixed_tl: [inflate_huft; {}] = [", 1 << bl);
    unsafe { maketree(bl, tl) };
    println!("];");
    print!("pub static fixed_td: [inflate_huft; {}] = [", 1 << bd);
    unsafe { maketree(bd, td) };
    println!("];");
}
