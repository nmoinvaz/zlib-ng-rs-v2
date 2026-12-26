#![cfg_attr(feature = "lib_fuzzing_engine", no_main)]

#[cfg(not(feature = "lib_fuzzing_engine"))]
#[path = "standalone_fuzz_target_runner.rs"]
mod standalone_fuzz_target_runner;

use std::ffi::c_int;
use std::ptr::null;
use z::zlib::*;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn LLVMFuzzerTestOneInput(data: *const u8, dataLen: usize) -> c_int {
    let crc0: u32 = crc32(0, null(), 0) as u32;
    let mut crc1: u32 = crc0;
    let mut crc2: u32 = crc0;
    let adler0: u32 = adler32(0, null(), 0) as u32;
    let mut adler1: u32 = adler0;
    let mut adler2: u32 = adler0;
    let (mut combine1, mut combine2): (u32, u32);
    /* Checksum with a buffer of size equal to the first byte in the input. */
    let mut buffSize: u32 = *data as u32;
    let mut offset: u32;
    let mut op: [u32; 32] = [0; 32];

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
    crc32_combine_gen(op.as_mut_ptr(), buffSize as z_off_t as _);
    offset = 0;
    while (offset + buffSize) as usize <= dataLen {
        let crc3: u32 = crc32_z(crc0 as _, data.add(offset as usize), buffSize as usize) as u32;
        let crc4: u32 = crc32_combine_op(crc1, crc3, op.as_ptr());
        crc1 = crc32_z(crc1 as _, data.add(offset as usize), buffSize as usize) as u32;
        assert!(crc1 == crc4);
        offset += buffSize;
    }
    crc1 = crc32_z(crc1 as _, data.add(offset as usize), dataLen % buffSize as usize) as u32;

    crc2 = crc32_z(crc2 as _, data, dataLen) as u32;

    assert!(crc1 == crc2);
    combine1 = crc32_combine(crc1 as _, crc2 as _, dataLen as z_off_t as _) as u32;
    combine2 = crc32_combine(crc1 as _, crc1 as _, dataLen as z_off_t as _) as u32;
    assert!(combine1 == combine2);

    /* Fast CRC32 combine. */
    crc32_combine_gen(op.as_mut_ptr(), dataLen as z_off_t as _);
    combine1 = crc32_combine_op(crc1, crc2, op.as_ptr());
    combine2 = crc32_combine_op(crc2, crc1, op.as_ptr());
    assert!(combine1 == combine2);
    combine1 = crc32_combine(crc1 as _, crc2 as _, dataLen as z_off_t as _) as u32;
    combine2 = crc32_combine_op(crc2, crc1, op.as_ptr());
    assert!(combine1 == combine2);

    /* Adler32 */
    offset = 0;
    while (offset + buffSize) as usize <= dataLen {
        adler1 = adler32_z(adler1 as _, data.add(offset as usize), buffSize as usize) as u32;
        offset += buffSize;
    }
    adler1 = adler32_z(adler1 as _, data.add(offset as usize), dataLen % buffSize as usize) as u32;

    adler2 = adler32_z(adler2 as _, data, dataLen) as u32;

    assert!(adler1 == adler2);
    combine1 = adler32_combine(adler1 as _, adler2 as _, dataLen as z_off_t as _) as u32;
    combine2 = adler32_combine(adler1 as _, adler1 as _, dataLen as z_off_t as _) as u32;
    assert!(combine1 == combine2);

    /* This function must return 0. */
    0
}

#[cfg(not(feature = "lib_fuzzing_engine"))]
fn main() {
    standalone_fuzz_target_runner::main();
}
