use z::zlib::ZLIBNG_VERSION;

fn main() {
    println!("zlib-ng: {}", ZLIBNG_VERSION.to_str().unwrap());
}
