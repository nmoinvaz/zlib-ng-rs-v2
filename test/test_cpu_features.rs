use std::mem::zeroed;
use std::sync::LazyLock;
pub use z::cpu_features::*;

#[allow(dead_code)]
pub static test_cpu_features: LazyLock<cpu_features> = LazyLock::new(|| unsafe {
    let mut features: cpu_features = zeroed();
    cpu_check_features(&mut features);
    features
});
