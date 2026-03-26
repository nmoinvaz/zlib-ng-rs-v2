use crate::benchmark_png_shared::*;
use crate::{Benchmark, State};
use std::ffi::c_void;
use std::ptr::null_mut;

/* Decode PNGs through libpng at various image widths. libpng calls inflate() with
 * avail_out equal to one row (width * 3 bytes for RGB). Narrow images produce rows
 * below the 260-byte inflate_fast threshold, exercising the slow path on every row. */
struct png_decode_small {
    encoded: png_dat,
    output_buf: *mut u8,
    img_width: u32,
    img_height: u32,
}

impl png_decode_small {
    unsafe fn new(state: &State) -> Self {
        let mut this = png_decode_small {
            encoded: png_dat { buf: null_mut(), len: 0, buf_rem: 0 },
            output_buf: null_mut(),
            img_width: 0,
            img_height: 0,
        };
        this.img_width = state.range() as u32;
        this.img_height = (1024 * 1024) / this.img_width;

        let num_pixels: usize = this.img_width as usize * this.img_height as usize;

        this.output_buf = malloc(num_pixels * 3) as *mut u8;
        debug_assert!(!this.output_buf.is_null());
        init_realistic(this.output_buf, this.img_width, this.img_height);

        encode_png(this.output_buf, &mut this.encoded, 9, this.img_width, this.img_height);
        this
    }

    unsafe fn bench(&mut self, state: &mut State) {
        let buf_size: usize = self.img_width as usize * self.img_height as usize * 3;
        state.iterate(|| {
            let mut in_ = png_parse_dat { cur_pos: self.encoded.buf };
            let (mut w, mut h): (u32, u32) = (0, 0);
            decode_png(&mut in_, &mut self.output_buf, buf_size, &mut w, &mut h);
        });
    }

    unsafe fn tear_down(&mut self, _: &State) {
        free(self.output_buf as *mut c_void);
        free(self.encoded.buf as *mut c_void);
    }
}

unsafe fn bench_png_decode_small(state: &mut State) {
    let mut fixture = png_decode_small::new(state);
    fixture.bench(state);
    fixture.tear_down(state);
}

pub fn register(list: &mut Vec<Benchmark>) {
    list.push(Benchmark {
        name: "png_decode_small/png_decode_small".to_string(),
        /* width in pixels: row bytes = width * 3
         *   32 ->  96 bytes/row (well below 260)
         *   64 -> 192 bytes/row (below 260)
         *   86 -> 258 bytes/row (just below 260)
         *  128 -> 384 bytes/row (above 260, but tail in slow path)
         *  256 -> 768 bytes/row
         * 1024 -> 3072 bytes/row (reference, minimal slow-path impact) */
        args: vec![32, 64, 86, 128, 256, 1024].into(),
        func: Box::new(|state| unsafe { bench_png_decode_small(state) }),
    });
}
