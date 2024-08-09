use core::ffi::{c_int, c_ulong};

unsafe extern "C" {
    fn getauxval(r#type: c_ulong) -> c_ulong;
}
const AT_HWCAP: c_ulong = 16;
const HWCAP_S390_VXRS: c_ulong = 1 << 11;

pub struct s390_cpu_features {
    pub has_vx: c_int,
}

pub unsafe fn s390_check_features(features: *mut s390_cpu_features) {
    (*features).has_vx = (getauxval(AT_HWCAP) & HWCAP_S390_VXRS) as c_int;
}
