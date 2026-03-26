use std::ffi::{c_char, c_int, c_void};
use std::process::{abort, exit};
use std::ptr::{copy_nonoverlapping, null_mut};

pub const IMWIDTH: usize = 1024;
pub const IMHEIGHT: usize = 1024;

pub type png_bytep = *mut u8;
pub type png_bytepp = *mut png_bytep;
type png_structp = *mut c_void;
type png_infop = *mut c_void;
type png_rw_ptr = unsafe extern "C" fn(png: png_structp, data: png_bytep, len: usize);

const PNG_COLOR_TYPE_RGB: c_int = 2;
const PNG_INTERLACE_NONE: c_int = 0;
const PNG_COMPRESSION_TYPE_DEFAULT: c_int = 0;
const PNG_FILTER_TYPE_DEFAULT: c_int = 0;
const PNG_FILTER_NONE: c_int = 0x08;

#[link(name = "png")]
unsafe extern "C" {
    fn png_get_libpng_ver(png: png_structp) -> *const c_char;
    fn png_create_write_struct(user_png_ver: *const c_char, error_ptr: *mut c_void, error_fn: *mut c_void,
                               warn_fn: *mut c_void) -> png_structp;
    fn png_create_read_struct(user_png_ver: *const c_char, error_ptr: *mut c_void, error_fn: *mut c_void,
                              warn_fn: *mut c_void) -> png_structp;
    fn png_create_info_struct(png: png_structp) -> png_infop;
    fn png_get_io_ptr(png: png_structp) -> *mut c_void;
    fn png_set_write_fn(png: png_structp, io_ptr: *mut c_void, write_data_fn: Option<png_rw_ptr>, output_flush_fn: *mut c_void);
    fn png_set_read_fn(png: png_structp, io_ptr: *mut c_void, read_data_fn: Option<png_rw_ptr>);
    fn png_set_IHDR(png: png_structp, info: png_infop, width: u32, height: u32, bit_depth: c_int, color_type: c_int,
                    interlace_method: c_int, compression_method: c_int, filter_method: c_int);
    fn png_get_IHDR(png: png_structp, info: png_infop, width: *mut u32, height: *mut u32, bit_depth: *mut c_int,
                    color_type: *mut c_int, interlace_method: *mut c_int, compression_method: *mut c_int,
                    filter_method: *mut c_int) -> u32;
    fn png_write_info(png: png_structp, info: png_infop);
    fn png_read_info(png: png_structp, info: png_infop);
    fn png_set_compression_level(png: png_structp, level: c_int);
    fn png_set_filter(png: png_structp, method: c_int, filters: c_int);
    fn png_write_image(png: png_structp, image: png_bytepp);
    fn png_write_end(png: png_structp, info: png_infop);
    fn png_read_rows(png: png_structp, row: png_bytepp, display_row: png_bytepp, num_rows: u32);
    fn png_destroy_write_struct(png: *mut png_structp, info: *mut png_infop);
    fn png_destroy_read_struct(png: *mut png_structp, info: *mut png_infop, end_info: *mut png_infop);
}

unsafe extern "C" {
    pub fn malloc(size: usize) -> *mut c_void;
    pub fn realloc(ptr: *mut c_void, size: usize) -> *mut c_void;
    pub fn free(ptr: *mut c_void);
}

#[derive(Clone, Copy)]
pub struct png_dat {
    pub buf: *mut u8,
    pub len: i64,
    pub buf_rem: usize,
}

pub struct png_parse_dat {
    pub cur_pos: *mut u8,
}

/* Write a customized write callback so that we write back to an in-memory buffer.
 * This allows the testing to not involve disk IO */
unsafe extern "C" fn png_write_cb(pngp: png_structp, data: png_bytep, len: usize) {
    let dat = png_get_io_ptr(pngp) as *mut png_dat;
    let curSize: usize = (*dat).len as usize + len;

    /* realloc double the requested buffer size to prevent excessive reallocs */
    if (*dat).buf_rem < len {
        (*dat).buf = realloc((*dat).buf as *mut c_void, (*dat).len as usize + (*dat).buf_rem + 2 * len) as *mut u8;

        if (*dat).buf.is_null() {
            /* Pretty unlikely but we'll put it here just in case */
            eprintln!("realloc failed, exiting");
            exit(1);
        }

        (*dat).buf_rem += 2 * len;
    }

    copy_nonoverlapping(data, (*dat).buf.add((*dat).len as usize), len);
    (*dat).len = curSize as i64;
    (*dat).buf_rem -= len;
}

/* Generate pixel data that resembles a real photograph: smooth gradients with per-pixel
 * noise and occasional edges. Produces many short deflate matches and scattered literals */
pub unsafe fn init_realistic(buf: png_bytep, width: u32, height: u32) {
    let mut seed: u32 = 0x12345678;
    for y in 0..height {
        for x in 0..width {
            let idx: usize = (y as usize * width as usize + x as usize) * 3;
            /* Diagonal gradient as base color */
            let base_r: u8 = ((x + y) * 179 / (width + height)) as u8;
            let base_g: u8 = ((x * 2 + y) * 131 / (width + height)) as u8;
            let base_b: u8 = (y * 241 / height) as u8;
            /* Simple xorshift noise, +/- 15 levels */
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let noise: c_int = (seed & 0x1F) as c_int - 15;
            *buf.add(idx) = (base_r as c_int + noise).clamp(0, 0xFF) as u8;
            *buf.add(idx + 1) = (base_g as c_int + (noise >> 1)).clamp(0, 0xFF) as u8;
            *buf.add(idx + 2) = (base_b as c_int - noise).clamp(0, 0xFF) as u8;
        }
    }
}

/* Generate a highly compressible RGB test image with solid R, G, and B stripes. */
pub unsafe fn init_compressible(buf: png_bytep, num_pix: usize) {
    let mut i: usize = 0;
    let red_stop: usize = num_pix / 3;
    let blue_stop: usize = 2 * num_pix / 3;
    let green_stop: usize = num_pix;

    while i < red_stop {
        let x = 3 * i;
        *buf.add(x) = 255;
        *buf.add(x + 1) = 0;
        *buf.add(x + 2) = 0;
        i += 1;
    }

    while i < blue_stop {
        let x = 3 * i;
        *buf.add(x) = 0;
        *buf.add(x + 1) = 255;
        *buf.add(x + 2) = 0;
        i += 1;
    }

    while i < green_stop {
        let x = 3 * i;
        *buf.add(x) = 0;
        *buf.add(x + 1) = 0;
        *buf.add(x + 2) = 255;
        i += 1;
    }
}

#[inline]
pub unsafe fn encode_png(buf: png_bytep, outpng: *mut png_dat, comp_level: i32, width: u32, height: u32) {
    let mut png: png_structp = png_create_write_struct(png_get_libpng_ver(null_mut()), null_mut(), null_mut(), null_mut());

    /* Most of this error handling is _likely_ not necessary. Likewise it's likely
     * a lot of this stuff can be done in the setup function to avoid measuring this
     * fixed setup time, but for now we'll do it here */
    if png.is_null() {
        abort();
    }

    let mut info: png_infop = png_create_info_struct(png);
    if info.is_null() {
        abort();
    }

    png_set_write_fn(png, outpng as *mut c_void, Some(png_write_cb), null_mut());
    let mut png_row_ptrs: Vec<png_bytep> = vec![null_mut(); height as usize];
    for i in 0..height as usize {
        png_row_ptrs[i] = buf.add(3 * i * width as usize);
    }

    png_set_IHDR(png, info, width, height, 8, PNG_COLOR_TYPE_RGB,
                 PNG_INTERLACE_NONE, PNG_COMPRESSION_TYPE_DEFAULT,
                 PNG_FILTER_TYPE_DEFAULT);
    png_set_compression_level(png, comp_level);
    png_set_filter(png, 0, PNG_FILTER_NONE);

    png_write_info(png, info);
    png_write_image(png, png_row_ptrs.as_mut_ptr());
    png_write_end(png, null_mut());
    png_destroy_write_struct(&mut png, &mut info);
}

unsafe extern "C" fn read_from_pngdat(png: png_structp, out: png_bytep, bytes_to_read: usize) {
    let io = png_get_io_ptr(png) as *mut png_parse_dat;
    copy_nonoverlapping((*io).cur_pos, out, bytes_to_read);
    (*io).cur_pos = (*io).cur_pos.add(bytes_to_read);
}

#[inline]
pub unsafe fn decode_png(dat: *mut png_parse_dat, out_bytes: png_bytepp, in_size: usize, width: &mut u32, height: &mut u32) -> i32 {
    let mut png: png_structp;
    png = png_create_read_struct(png_get_libpng_ver(null_mut()), null_mut(), null_mut(), null_mut());

    if png.is_null() {
        abort();
    }
    let mut info: png_infop;
    info = png_create_info_struct(png);
    if info.is_null() {
        abort();
    }

    png_set_read_fn(png, dat as *mut c_void, Some(read_from_pngdat));
    png_read_info(png, info);

    let (mut bit_depth, mut color_type): (c_int, c_int) = (0, -1);
    png_get_IHDR(png, info, width, height, &mut bit_depth, &mut color_type, null_mut(), null_mut(), null_mut());

    let im_size: usize = (width.wrapping_mul(*height).wrapping_mul(bit_depth as u32) / 8).wrapping_mul(3) as usize;
    if color_type != PNG_COLOR_TYPE_RGB {
        eprintln!("expected an 8 bpp RGB image");
        abort();
    }

    if im_size > in_size {
        *out_bytes = realloc(*out_bytes as *mut c_void, im_size) as png_bytep;
    }

    let mut out_rows: Vec<png_bytep> = vec![null_mut(); *height as usize];
    for i in 0..*height as usize {
        out_rows[i] = (*out_bytes).wrapping_add(*width as usize * i * 3);
    }

    png_read_rows(png, out_rows.as_mut_ptr(), null_mut(), *height);
    png_destroy_read_struct(&mut png, &mut info, null_mut());

    im_size as i32
}
