#![cfg(any(
    all(target_arch = "x86_64", target_os = "windows", target_env = "msvc"),
    all(target_arch = "x86_64", target_os = "linux", target_env = "gnu")
))]

use whitebase_cerune_native_adapter::{CeruneNativeAdapter as Adapter, NativeInput};

#[path = "../../native_input_checks.rs"]
mod native_input_checks;
