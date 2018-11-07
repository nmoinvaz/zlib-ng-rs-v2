#![cfg_attr(feature = "lib_fuzzing_engine", no_main)]

#[cfg(not(feature = "lib_fuzzing_engine"))]
#[path = "standalone_fuzz_target_runner.rs"]
mod standalone_fuzz_target_runner;

use std::ffi::c_int;
use std::ptr::null;
use z::zlib::*;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn LLVMFuzzerTestOneInput(data: *const u8, dataLen: usize) -> c_int {
    let mut crc1: u32 = crc32(0, null(), 0);
    let mut crc2: u32 = crc32(0, null(), 0);
    let mut adler1: u32 = adler32(0, null(), 0);
    let mut adler2: u32 = adler32(0, null(), 0);
    /* Checksum with a buffer of size equal to the first byte in the input. */
    let mut buffSize: u32 = *data as u32;
    let mut offset: u32;

    /* Discard inputs larger than 1Mb. */
    static kMaxSize: usize = 1024 * 1024;
    if dataLen < 1 || dataLen > kMaxSize {
        return 0;
    }

    /* Make sure the buffer has at least a byte. */
    if buffSize == 0 {
        buffSize += 1;
    }

    /* CRC32 */
    offset = 0;
    while (offset + buffSize) as usize <= dataLen {
        crc1 = crc32_z(crc1, data.add(offset as usize), buffSize as usize);
        offset += buffSize;
    }
    crc1 = crc32_z(crc1, data.add(offset as usize), dataLen % buffSize as usize);

    crc2 = crc32_z(crc2, data, dataLen);

    assert!(crc1 == crc2);
    assert!(crc32_combine(crc1, crc2, dataLen as z_off_t as _) ==
            crc32_combine(crc1, crc1, dataLen as z_off_t as _));

    /* Adler32 */
    offset = 0;
    while (offset + buffSize) as usize <= dataLen {
        adler1 = adler32_z(adler1, data.add(offset as usize), buffSize as usize);
        offset += buffSize;
    }
    adler1 = adler32_z(adler1, data.add(offset as usize), dataLen % buffSize as usize);

    adler2 = adler32_z(adler2, data, dataLen);

    assert!(adler1 == adler2);
    assert!(adler32_combine(adler1, adler2, dataLen as z_off_t as _) ==
            adler32_combine(adler1, adler1, dataLen as z_off_t as _));

    /* This function must return 0. */
    0
}

#[cfg(not(feature = "lib_fuzzing_engine"))]
fn main() {
    standalone_fuzz_target_runner::main();
}
