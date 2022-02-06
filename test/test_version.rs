/* test_version.rs - Test zVersion() and zlibCompileFlags() */

use std::ffi::CStr;
use z::zbuild::*;
use z::zlib::*;

#[test]
fn version_basic() {
    unsafe {
        static my_version: &CStr = z::PREFIX2!(VERSION);

        assert_eq!(*zVersion(), *my_version.as_ptr());
        assert_eq!(CStr::from_ptr(zVersion()), z::PREFIX2!(VERSION));

        println!("zlib-ng version {} = 0x{:08x}, compile flags = 0x{:x}",
                 ZLIBNG_VERSION.to_string_lossy(), ZLIBNG_VERNUM, zlibCompileFlags());
    }
}
