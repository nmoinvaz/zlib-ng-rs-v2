use crate::benchmark_png_shared::*;
use crate::{Benchmark, State};
use std::ffi::c_void;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::process::abort;
use std::ptr::null_mut;
use std::slice;

struct png_decode {
    inpng: [png_dat; 10],

    /* Backing this on the heap is a more realistic benchmark */
    output_img_buf: *mut u8,
}

impl png_decode {
    /* Let's make the vanilla version have something extremely compressible */
    unsafe fn init_img(&mut self, img_bytes: png_bytep, width: usize, height: usize) {
        init_compressible(img_bytes, width * height);
    }

    unsafe fn new(_: &State) -> Self {
        let mut this = png_decode { inpng: [png_dat { buf: null_mut(), len: 0, buf_rem: 0 }; 10], output_img_buf: null_mut() };
        this.output_img_buf = malloc(IMWIDTH * IMHEIGHT * 3) as *mut u8;
        debug_assert!(!this.output_img_buf.is_null());
        this.init_img(this.output_img_buf, IMWIDTH, IMHEIGHT);

        /* First we need to author the png bytes to be decoded */
        for i in 0..10 {
            this.inpng[i] = png_dat { buf: null_mut(), len: 0, buf_rem: 0 };
            encode_png(this.output_img_buf, &mut this.inpng[i], i as i32, IMWIDTH as u32, IMHEIGHT as u32);
        }
        this
    }

    /* State in this circumstance will convey the compression level */
    unsafe fn bench(&mut self, state: &mut State) {
        let compress_lvl = state.range() as usize;
        state.iterate(|| {
            let mut in_ = png_parse_dat { cur_pos: self.inpng[compress_lvl].buf };
            let (mut width, mut height): (u32, u32) = (0, 0);
            decode_png(&mut in_, &mut self.output_img_buf, IMWIDTH * IMHEIGHT * 3, &mut width, &mut height);
        });
    }

    unsafe fn tear_down(&mut self, _: &State) {
        free(self.output_img_buf as *mut c_void);
        for i in 0..10 {
            free(self.inpng[i].buf as *mut c_void);
        }
    }
}

struct png_decode_realistic {
    base: png_decode,
    test_files_found: bool,
}

impl png_decode_realistic {
    unsafe fn new(_: &State) -> Self {
        let mut this = png_decode_realistic {
            base: png_decode { inpng: [png_dat { buf: null_mut(), len: 0, buf_rem: 0 }; 10], output_img_buf: null_mut() },
            test_files_found: false,
        };
        this.base.output_img_buf = malloc(IMWIDTH * IMHEIGHT * 3) as *mut u8;
        /* Let's take all the images at different compression levels and jam their bytes into buffers */
        let mut test_fname: String;

        /* Set all to NULL */
        let mut files: [Option<File>; 10] = Default::default();

        for i in 0..10 {
            test_fname = format!("test_pngs/{}.png", i);
            let Ok(in_img) = File::open(&test_fname) else {
                /* For proper cleanup */
                for j in i..10 {
                    this.base.inpng[i] = png_dat { buf: null_mut(), len: 0, buf_rem: 0 };
                }

                return this;
            };
            files[i] = Some(in_img);
        }

        this.test_files_found = true;
        /* Now that we've established we have all the png files, let's read all of their bytes into buffers */
        for i in 0..10 {
            let mut in_file: File = files[i].take().unwrap();
            let num_bytes = in_file.seek(SeekFrom::End(0)).unwrap_or(0) as usize;
            let _ = in_file.rewind();

            let raw_file = malloc(num_bytes) as *mut u8;
            if raw_file.is_null() {
                abort();
            }

            this.base.inpng[i].buf = raw_file;
            this.base.inpng[i].len = num_bytes as i64;
            this.base.inpng[i].buf_rem = 0;

            raw_file.write_bytes(0, num_bytes);
            if in_file.read_exact(slice::from_raw_parts_mut(raw_file, num_bytes)).is_err() {
                eprint!("couldn't read all of the bytes for file test_pngs/{}.png", i);
                abort();
            }
        }
        this
    }

    unsafe fn bench(&mut self, state: &mut State) {
        if !self.test_files_found {
            state.skip_with_error("Test imagery in test_pngs not found");
            return;
        }

        self.base.bench(state);
    }
}

unsafe fn bench_png_decode(state: &mut State) {
    let mut fixture = png_decode::new(state);
    fixture.bench(state);
    fixture.tear_down(state);
}

unsafe fn bench_png_decode_realistic(state: &mut State) {
    let mut fixture = png_decode_realistic::new(state);
    fixture.bench(state);
    fixture.base.tear_down(state);
}

pub fn register(list: &mut Vec<Benchmark>) {
    list.push(Benchmark { name: "png_decode/png_decode".to_string(), args: (0..=9).collect(), func: Box::new(|state| unsafe { bench_png_decode(state) }) });
    list.push(Benchmark { name: "png_decode_realistic/png_decode_realistic".to_string(), args: (0..=9).collect(), func: Box::new(|state| unsafe { bench_png_decode_realistic(state) }) });
}
