//! Whitebaseの統一計算APIを提供します。

#![forbid(unsafe_code)]

use whitebase_backend_bridge::{
    AssemblyAvxBackend, AssemblyScalarBackend, CeruneFunctionBackend, CeruneVmBackend,
    CppAvxBackend, CppScalarBackend, RustScalarBackend, RustSimdBackend,
};

#[cfg(all(target_arch = "x86_64", target_os = "windows", target_env = "msvc"))]
use whitebase_backend_bridge::{
    WindowsGnuAssemblyAvxBackend, WindowsGnuAssemblyScalarBackend, WindowsGnuCppAvxBackend,
    WindowsGnuCppScalarBackend,
};

#[cfg(not(target_arch = "wasm32"))]
use whitebase_backend_bridge::{
    CeruneAsmBackend, CeruneCBackend, CeruneLlvmBackend, CeruneNativeBackend, CeruneQbeBackend,
    CeruneWatBackend,
};

pub use whitebase_backend_contract::{
    BackendCapabilities, BackendKind, ComputeBackend, ComputeError, OperationKind,
};

/// 計算バックエンドの状態を表します。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackendInfo {
    /// バックエンドの種類。
    pub kind: BackendKind,

    /// バックエンドが提供する機能。
    pub capabilities: BackendCapabilities,

    /// 現在の環境で利用可能かどうか。
    pub available: bool,
}

/// Whitebaseの統一計算インターフェースです。
pub struct Whitebase {
    backends: Vec<Box<dyn ComputeBackend>>,
}

impl Whitebase {
    /// 標準バックエンドを登録したインスタンスを生成します。
    #[must_use]
    pub fn new() -> Self {
        Self {
            backends: standard_backends(),
        }
    }

    /// 登録されているバックエンドの情報を返します。
    #[must_use]
    pub fn backends(&self) -> Vec<BackendInfo> {
        self.backends
            .iter()
            .map(|backend| BackendInfo {
                kind: backend.kind(),
                capabilities: backend.capabilities(),
                available: backend.is_available(),
            })
            .collect()
    }

    /// 指定されたバックエンドの情報を返します。
    pub fn backend_info(&self, kind: BackendKind) -> Result<BackendInfo, ComputeError> {
        let backend = self.find_backend(kind)?;

        Ok(BackendInfo {
            kind: backend.kind(),
            capabilities: backend.capabilities(),
            available: backend.is_available(),
        })
    }

    /// 指定されたバックエンドで`f32`配列を加算します。
    pub fn add_f32(
        &self,
        kind: BackendKind,
        lhs: &[f32],
        rhs: &[f32],
        output: &mut [f32],
    ) -> Result<(), ComputeError> {
        let backend = self.find_backend(kind)?;

        if !backend.capabilities().supports(OperationKind::AddF32) {
            return Err(ComputeError::OperationUnsupported {
                backend: kind,
                operation: OperationKind::AddF32,
            });
        }

        if !backend.is_available() {
            return Err(ComputeError::BackendUnavailable { backend: kind });
        }

        backend.add_f32(lhs, rhs, output)
    }

    /// 指定されたバックエンドで`f64`配列を加算します。
    pub fn add_f64(
        &self,
        kind: BackendKind,
        lhs: &[f64],
        rhs: &[f64],
        output: &mut [f64],
    ) -> Result<(), ComputeError> {
        let backend = self.find_backend(kind)?;

        if !backend.capabilities().supports(OperationKind::AddF64) {
            return Err(ComputeError::OperationUnsupported {
                backend: kind,
                operation: OperationKind::AddF64,
            });
        }

        if !backend.is_available() {
            return Err(ComputeError::BackendUnavailable { backend: kind });
        }

        backend.add_f64(lhs, rhs, output)
    }

    /// 指定されたバックエンドで`f64`スカラー値を加算します。
    pub fn add_scalar_f64(
        &self,
        kind: BackendKind,
        lhs: f64,
        rhs: f64,
    ) -> Result<f64, ComputeError> {
        self.prepare_add_scalar_f64(kind)?(lhs, rhs)
    }

    /// 登録順が1回ごとの時間に影響しないよう、計測の前に加算先を選びます。
    pub fn prepare_add_scalar_f64(
        &self,
        kind: BackendKind,
    ) -> Result<impl Fn(f64, f64) -> Result<f64, ComputeError> + '_, ComputeError> {
        let backend = self.find_backend(kind)?;

        if !backend.capabilities().supports(OperationKind::AddScalarF64) {
            return Err(ComputeError::OperationUnsupported {
                backend: kind,
                operation: OperationKind::AddScalarF64,
            });
        }
        if !backend.is_available() {
            return Err(ComputeError::BackendUnavailable { backend: kind });
        }

        Ok(move |lhs, rhs| backend.add_scalar_f64(lhs, rhs))
    }

    /// 指定されたバックエンドで`f64`配列の要素を合計します。
    pub fn sum_f64(&self, kind: BackendKind, input: &[f64]) -> Result<f64, ComputeError> {
        let backend = self.find_backend(kind)?;
        if !backend.capabilities().supports(OperationKind::SumF64) {
            return Err(ComputeError::OperationUnsupported {
                backend: kind,
                operation: OperationKind::SumF64,
            });
        }

        if !backend.is_available() {
            return Err(ComputeError::BackendUnavailable { backend: kind });
        }

        backend.sum_f64(input)
    }

    fn find_backend(&self, kind: BackendKind) -> Result<&dyn ComputeBackend, ComputeError> {
        self.backends
            .iter()
            .find(|backend| backend.kind() == kind)
            .map(Box::as_ref)
            .ok_or(ComputeError::BackendNotRegistered { backend: kind })
    }
}

#[cfg(all(target_arch = "x86_64", target_os = "windows", target_env = "msvc"))]
fn standard_backends() -> Vec<Box<dyn ComputeBackend>> {
    let mut backends: Vec<Box<dyn ComputeBackend>> = vec![
        Box::new(RustScalarBackend),
        Box::new(RustSimdBackend),
        Box::new(CeruneVmBackend::new()),
        Box::new(CeruneCBackend::new()),
        Box::new(CeruneLlvmBackend::new()),
        Box::new(CeruneQbeBackend::new()),
        Box::new(CeruneWatBackend::new()),
        Box::new(CeruneAsmBackend::new()),
        Box::new(CeruneNativeBackend::new()),
        Box::new(CppScalarBackend),
        Box::new(CppAvxBackend),
        Box::new(AssemblyScalarBackend),
        Box::new(AssemblyAvxBackend),
        Box::new(WindowsGnuCppScalarBackend),
        Box::new(WindowsGnuCppAvxBackend),
        Box::new(WindowsGnuAssemblyScalarBackend),
        Box::new(WindowsGnuAssemblyAvxBackend),
    ];
    add_cerune_variants(&mut backends);
    backends
}

#[cfg(not(all(target_arch = "x86_64", target_os = "windows", target_env = "msvc")))]
fn standard_backends() -> Vec<Box<dyn ComputeBackend>> {
    let mut backends: Vec<Box<dyn ComputeBackend>> = vec![
        Box::new(RustScalarBackend),
        Box::new(RustSimdBackend),
        Box::new(CeruneVmBackend::new()),
    ];

    #[cfg(not(target_arch = "wasm32"))]
    backends.push(Box::new(CeruneCBackend::new()));

    #[cfg(not(target_arch = "wasm32"))]
    backends.push(Box::new(CeruneLlvmBackend::new()));

    #[cfg(not(target_arch = "wasm32"))]
    backends.push(Box::new(CeruneQbeBackend::new()));

    #[cfg(not(target_arch = "wasm32"))]
    backends.push(Box::new(CeruneWatBackend::new()));

    #[cfg(not(target_arch = "wasm32"))]
    backends.push(Box::new(CeruneAsmBackend::new()));

    #[cfg(not(target_arch = "wasm32"))]
    backends.push(Box::new(CeruneNativeBackend::new()));

    backends.push(Box::new(CppScalarBackend));
    backends.push(Box::new(CppAvxBackend));
    backends.push(Box::new(AssemblyScalarBackend));
    backends.push(Box::new(AssemblyAvxBackend));

    add_cerune_variants(&mut backends);
    backends
}

fn add_cerune_variants(backends: &mut Vec<Box<dyn ComputeBackend>>) {
    for backend in CeruneFunctionBackend::ir_backends() {
        backends.push(Box::new(backend));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        for backend in CeruneAsmBackend::ssa_backends()
            .into_iter()
            .chain(CeruneAsmBackend::register_reuse_backends())
        {
            backends.push(Box::new(backend));
        }
        for backend in CeruneNativeBackend::ssa_backends()
            .into_iter()
            .chain(CeruneNativeBackend::register_reuse_backends())
        {
            backends.push(Box::new(backend));
        }
    }
}

impl Default for Whitebase {
    fn default() -> Self {
        Self::new()
    }
}

pub use whitebase_backend_contract::{
    BackendCapabilities as Capabilities, BackendKind as Backend, ComputeError as Error,
};
