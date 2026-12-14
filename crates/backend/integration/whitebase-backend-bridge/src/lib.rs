//! Whitebaseの共通インターフェースと各計算実装を接続します。
#![forbid(unsafe_code)]

#[cfg(any(
    all(target_arch = "x86_64", target_os = "windows", target_env = "msvc"),
    all(target_arch = "x86_64", target_os = "linux", target_env = "gnu")
))]
mod assembly;

mod cerune;
#[cfg(any(
    all(target_arch = "x86_64", target_os = "windows", target_env = "msvc"),
    all(target_arch = "x86_64", target_os = "linux", target_env = "gnu")
))]
mod cpp;
mod rust;

#[cfg(all(target_arch = "x86_64", target_os = "windows", target_env = "msvc"))]
mod windows_gnu;

#[cfg(not(any(
    all(target_arch = "x86_64", target_os = "windows", target_env = "msvc"),
    all(target_arch = "x86_64", target_os = "linux", target_env = "gnu")
)))]
mod unavailable;

use std::fmt;

use whitebase_backend_contract::{BackendKind, ComputeError};

#[cfg(any(
    all(target_arch = "x86_64", target_os = "windows", target_env = "msvc"),
    all(target_arch = "x86_64", target_os = "linux", target_env = "gnu")
))]
pub use assembly::{AssemblyAvxBackend, AssemblyScalarBackend};

pub use cerune::{CeruneFunctionBackend, CeruneVmBackend};

#[cfg(not(target_arch = "wasm32"))]
pub use cerune::CeruneCBackend;

#[cfg(not(target_arch = "wasm32"))]
pub use cerune::CeruneLlvmBackend;

#[cfg(not(target_arch = "wasm32"))]
pub use cerune::CeruneQbeBackend;

#[cfg(not(target_arch = "wasm32"))]
pub use cerune::CeruneWatBackend;

#[cfg(not(target_arch = "wasm32"))]
pub use cerune::CeruneAsmBackend;

#[cfg(not(target_arch = "wasm32"))]
pub use cerune::CeruneNativeBackend;

#[cfg(any(
    all(target_arch = "x86_64", target_os = "windows", target_env = "msvc"),
    all(target_arch = "x86_64", target_os = "linux", target_env = "gnu")
))]
pub use cpp::{CppAvxBackend, CppScalarBackend};
pub use rust::{RustScalarBackend, RustSimdBackend};

#[cfg(all(target_arch = "x86_64", target_os = "windows", target_env = "msvc"))]
pub use windows_gnu::{
    WindowsGnuAssemblyAvxBackend, WindowsGnuAssemblyScalarBackend, WindowsGnuCppAvxBackend,
    WindowsGnuCppScalarBackend,
};

#[cfg(not(any(
    all(target_arch = "x86_64", target_os = "windows", target_env = "msvc"),
    all(target_arch = "x86_64", target_os = "linux", target_env = "gnu")
)))]
pub use unavailable::{AssemblyAvxBackend, AssemblyScalarBackend, CppAvxBackend, CppScalarBackend};

pub(crate) fn backend_failure(backend: BackendKind, error: impl fmt::Display) -> ComputeError {
    ComputeError::BackendFailure {
        backend,
        message: error.to_string(),
    }
}
