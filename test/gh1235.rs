use std::ffi::c_int;
use std::mem::zeroed;
use std::process::exit;
use z::zbuild::z_size_t;
use z::zlib::*;

fn main() {
    unsafe {
        let mut plain: [u8; 32] = [0; 32];
        let mut compressed: [u8; 130] = [0; 130];
        let mut strm: z_stream;
        let mut bound: c_int;
        let mut bytes: z_size_t;

        for i in 0..=32 {
            plain[..i].fill(6);
            strm = zeroed();
            deflateInit2(&mut strm, 0, 8, 31, 1, Z_DEFAULT_STRATEGY);
            bound = deflateBound(&mut strm, i as _) as c_int;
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
            println!("bytes = {:2}, deflateBound = {:2}, total_out = {:2}", i, bound, strm.total_out);
            if (bound as u64) < strm.total_out as u64 {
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
            bound = compressBound(i as z_size_t) as c_int;
            if compress2(compressed.as_mut_ptr(), &mut bytes, plain.as_ptr(), i as z_size_t, 1) != Z_OK {
                exit(-1);
            }
            println!("bytes = {:2}, compressBound = {:2}, total_out = {:2}", i, bound, bytes as usize);
            if bytes as u64 > bound as u64 {
                exit(-1);
            }
        }
    }
}
