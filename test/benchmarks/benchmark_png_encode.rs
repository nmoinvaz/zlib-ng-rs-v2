use crate::benchmark_png_shared::*;
use crate::test_data_p::*;
use crate::{Benchmark, State};
use std::ffi::c_void;
use std::ptr::null_mut;

const IMWIDTH: usize = 1024;
const IMHEIGHT: usize = 1024;

struct png_encode {
    outpng: png_dat,

    /* Backing this on the heap is a more realistic benchmark */
    input_img_buf: *mut u8,
}

impl png_encode {
    unsafe fn new(_: &State) -> Self {
        let mut this = png_encode { outpng: png_dat { buf: null_mut(), len: 0, buf_rem: 0 }, input_img_buf: null_mut() };
        this.input_img_buf = gen_test_data(TEST_DATA_STRIPED_RGB, IMWIDTH * IMHEIGHT * 3);
        this.outpng.buf = malloc(IMWIDTH * IMHEIGHT * 3) as *mut u8;
        /* Using malloc rather than zng_alloc so that we can call realloc.
         * IMWIDTH * IMHEIGHT is likely to be more than enough bytes, though,
         * given that a simple run length encoding already pretty much can
         * reduce to this */
        this.outpng.len = 0;
        this.outpng.buf_rem = IMWIDTH * IMHEIGHT * 3;
        debug_assert!(!this.input_img_buf.is_null());
        debug_assert!(!this.outpng.buf.is_null());
        this
    }

    /* State in this circumstance will convey the compression level */
    unsafe fn bench(&mut self, state: &mut State) {
        let compress_lvl = state.range() as i32;
        state.iterate(|| {
            encode_png(self.input_img_buf, &mut self.outpng, compress_lvl, IMWIDTH as u32, IMHEIGHT as u32);
            self.outpng.buf_rem = self.outpng.len as usize;
            self.outpng.len = 0;
        });
    }

    unsafe fn tear_down(&mut self, _: &State) {
        free(self.input_img_buf as *mut c_void);
        free(self.outpng.buf as *mut c_void);
    }
}

unsafe fn encode_compressible(state: &mut State) {
    let mut fixture = png_encode::new(state);
    fixture.bench(state);
    fixture.tear_down(state);
}

pub fn register(list: &mut Vec<Benchmark>) {
    list.push(Benchmark { name: "png_encode/encode_compressible".to_string(), args: (0..=9).collect(), func: Box::new(|state| unsafe { encode_compressible(state) }) });
}
