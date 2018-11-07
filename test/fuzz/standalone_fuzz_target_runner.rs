use std::ffi::c_int;
use std::fs::OpenOptions;
use std::io::Read;

unsafe extern "C" {
    fn LLVMFuzzerTestOneInput(data: *const u8, size: usize) -> c_int;
}

pub fn main() {
    let argv: Vec<_> = std::env::args_os().collect();
    eprintln!("StandaloneFuzzTargetMain: running {} inputs", argv.len() - 1);

    for arg in &argv[1..] {
        let Ok(mut f) = OpenOptions::new().read(true).write(true).open(arg) else {
            /* Failed to open this file: it may be a directory. */
            eprintln!("Skipping: {}", arg.display());
            continue;
        };
        eprintln!("Running: {} {}", argv[0].display(), arg.display());
        let len = f.metadata().unwrap().len() as usize;
        let mut buf: Vec<u8> = vec![0; len.max(1)]; /* like malloc(0), never a null pointer */
        f.read_exact(&mut buf[..len]).unwrap();
        unsafe { LLVMFuzzerTestOneInput(buf.as_ptr(), len) };
        eprintln!("Done:    {}: ({} bytes)", arg.display(), len);
    }
}
