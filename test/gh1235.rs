use std::mem::zeroed;
use std::process::exit;
use z::zbuild::{z_size_t, z_uintmax_t};
use z::zlib::*;

fn main() {
    unsafe {
        let mut plain: [u8; 32] = [0; 32];
        let mut compressed: [u8; 130] = [0; 130];
        let mut strm: z_stream;
        let mut bound: z_size_t;
        let mut bytes: z_size_t;

        for i in 0..=32 {
            plain[..i].fill(6);
            strm = zeroed();
            deflateInit2(&mut strm, 0, 8, 31, 1, Z_DEFAULT_STRATEGY);
            bound = deflateBound(&mut strm, i as _) as z_size_t;
            strm.next_in = plain.as_ptr();
            strm.next_out = compressed.as_mut_ptr();
            strm.avail_in = i as u32;
            strm.avail_out = size_of_val(&compressed) as u32;
            if deflate(&mut strm, Z_FINISH) != Z_STREAM_END {
                exit(-1);
            }
            if strm.avail_in != 0 {
                exit(-1);
            }
            println!("bytes = {:2}, deflateBound = {:2}, total_out = {:2}", i, bound as usize, strm.total_out as usize);
            if bound < strm.total_out as z_size_t {
                exit(-1);
            }
            if deflateEnd(&mut strm) != Z_OK {
                exit(-1);
            }
        }
        for i in 0..=32 {
            bytes = size_of_val(&compressed) as z_size_t;
            for j in 0..i {
                plain[j] = j as u8;
            }
            bound = compressBound(i as z_uintmax_t) as z_size_t;
            if compress2(compressed.as_mut_ptr(), &raw mut bytes as *mut z_uintmax_t, plain.as_ptr(), i as z_uintmax_t, 1) != Z_OK {
                exit(-1);
            }
            println!("bytes = {:2}, compressBound = {:2}, total_out = {:2}", i, bound as usize, bytes as usize);
            if bytes > bound {
                exit(-1);
            }
        }
    }
}
