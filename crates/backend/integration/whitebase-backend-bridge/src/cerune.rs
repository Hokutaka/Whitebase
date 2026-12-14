use whitebase_backend_contract::{
    BackendCapabilities, BackendKind, ComputeBackend, ComputeError, OperationKind,
};

use whitebase_cerune_vm_adapter::{CeruneFunctionAdapter, CeruneVmAdapterError, IrRoute};

#[cfg(not(target_arch = "wasm32"))]
use whitebase_cerune_c_adapter::{CeruneCAdapter, CeruneCAdapterError};

#[cfg(not(target_arch = "wasm32"))]
use whitebase_cerune_llvm_adapter::{CeruneLlvmAdapter, CeruneLlvmAdapterError};

#[cfg(not(target_arch = "wasm32"))]
use whitebase_cerune_qbe_adapter::{CeruneQbeAdapter, CeruneQbeAdapterError};

#[cfg(not(target_arch = "wasm32"))]
use whitebase_cerune_wat_adapter::{CeruneWatAdapter, CeruneWatAdapterError};

#[cfg(not(target_arch = "wasm32"))]
use whitebase_cerune_asm_adapter::{CeruneAsmAdapter, CeruneAsmAdapterError};

#[cfg(not(target_arch = "wasm32"))]
use whitebase_cerune_native_adapter::{CeruneNativeAdapter, CeruneNativeAdapterError};

use crate::backend_failure;

/// 準備済みの関数をホストから直接呼ぶ経路です。
#[derive(Debug, Clone)]
pub struct CeruneFunctionBackend {
    kind: BackendKind,
    adapter: Result<CeruneFunctionAdapter, CeruneVmAdapterError>,
}

pub type CeruneVmBackend = CeruneFunctionBackend;

impl CeruneFunctionBackend {
    #[must_use]
    pub fn new() -> Self {
        Self {
            kind: BackendKind::CeruneVm,
            adapter: CeruneFunctionAdapter::new(),
        }
    }
    #[must_use]
    pub fn ir_backends() -> [Self; 7] {
        use BackendKind::*;
        [
            (CeruneHir, IrRoute::Hir),
            (CeruneMir, IrRoute::Mir),
            (CeruneSsa, IrRoute::Ssa),
            (CeruneSsaConstFoldV1, IrRoute::SsaConstFoldV1),
            (CeruneSsaCopyElimV1, IrRoute::SsaCopyElimV1),
            (CeruneSsaSccpV1, IrRoute::SsaSccpV1),
            (CeruneSsaLicmV1, IrRoute::SsaLicmV1),
        ]
        .map(|(kind, route)| Self {
            kind,
            adapter: CeruneFunctionAdapter::from_ir(route),
        })
    }
}

impl Default for CeruneFunctionBackend {
    fn default() -> Self {
        Self::new()
    }
}

/// Cerune C artifactによる計算バックエンドです。
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub struct CeruneCBackend {
    adapter: Result<CeruneCAdapter, CeruneCAdapterError>,
}

#[cfg(not(target_arch = "wasm32"))]
impl CeruneCBackend {
    /// Cerune C artifactの実行対象を準備します。
    ///
    /// C生成、native compilerによる共有ライブラリ生成、symbol解決は
    /// ここで完了し、演算呼び出し中には行いません。
    #[must_use]
    pub fn new() -> Self {
        Self {
            adapter: CeruneCAdapter::new(),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for CeruneCBackend {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl ComputeBackend for CeruneCBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::CeruneC
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::empty().with_add_scalar_f64()
    }

    fn is_available(&self) -> bool {
        self.adapter.is_ok()
    }

    fn add_f32(&self, _lhs: &[f32], _rhs: &[f32], _output: &mut [f32]) -> Result<(), ComputeError> {
        Err(ComputeError::OperationUnsupported {
            backend: self.kind(),
            operation: OperationKind::AddF32,
        })
    }

    fn add_scalar_f64(&self, lhs: f64, rhs: f64) -> Result<f64, ComputeError> {
        let adapter = self
            .adapter
            .as_ref()
            .map_err(|error| backend_failure(self.kind(), error))?;

        Ok(adapter.add_scalar_f64(lhs, rhs))
    }
}

/// Cerune LLVM artifactによる計算バックエンドです。
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub struct CeruneLlvmBackend {
    adapter: Result<CeruneLlvmAdapter, CeruneLlvmAdapterError>,
}

#[cfg(not(target_arch = "wasm32"))]
impl CeruneLlvmBackend {
    /// Cerune LLVM artifactの実行対象を準備します。
    ///
    /// LLVM生成、Clang/LLDによる共有ライブラリ生成、symbol解決は
    /// ここで完了し、演算呼び出し中には行いません。
    #[must_use]
    pub fn new() -> Self {
        Self {
            adapter: CeruneLlvmAdapter::new(),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for CeruneLlvmBackend {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl ComputeBackend for CeruneLlvmBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::CeruneLlvm
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::empty().with_add_scalar_f64()
    }

    fn is_available(&self) -> bool {
        self.adapter.is_ok()
    }

    fn add_f32(&self, _lhs: &[f32], _rhs: &[f32], _output: &mut [f32]) -> Result<(), ComputeError> {
        Err(ComputeError::OperationUnsupported {
            backend: self.kind(),
            operation: OperationKind::AddF32,
        })
    }

    fn add_scalar_f64(&self, lhs: f64, rhs: f64) -> Result<f64, ComputeError> {
        let adapter = self
            .adapter
            .as_ref()
            .map_err(|error| backend_failure(self.kind(), error))?;

        Ok(adapter.add_scalar_f64(lhs, rhs))
    }
}

/// Cerune QBE artifactによる計算バックエンドです。
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub struct CeruneQbeBackend {
    adapter: Result<CeruneQbeAdapter, CeruneQbeAdapterError>,
}

#[cfg(not(target_arch = "wasm32"))]
impl CeruneQbeBackend {
    /// Cerune QBE artifactの実行対象を準備します。
    ///
    /// QBE生成、native共有ライブラリ生成、関数解決はここで完了し、
    /// 演算呼び出し中には行いません。
    #[must_use]
    pub fn new() -> Self {
        Self {
            adapter: CeruneQbeAdapter::new(),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for CeruneQbeBackend {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl ComputeBackend for CeruneQbeBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::CeruneQbe
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::empty().with_add_scalar_f64()
    }

    fn is_available(&self) -> bool {
        self.adapter.is_ok()
    }

    fn add_f32(&self, _lhs: &[f32], _rhs: &[f32], _output: &mut [f32]) -> Result<(), ComputeError> {
        Err(ComputeError::OperationUnsupported {
            backend: self.kind(),
            operation: OperationKind::AddF32,
        })
    }

    fn add_scalar_f64(&self, lhs: f64, rhs: f64) -> Result<f64, ComputeError> {
        let adapter = self
            .adapter
            .as_ref()
            .map_err(|error| backend_failure(self.kind(), error))?;

        Ok(adapter.add_scalar_f64(lhs, rhs))
    }
}

/// Cerune WAT artifactによる計算バックエンドです。
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub struct CeruneWatBackend {
    adapter: Result<CeruneWatAdapter, CeruneWatAdapterError>,
}

#[cfg(not(target_arch = "wasm32"))]
impl CeruneWatBackend {
    /// Cerune WAT artifactの実行対象を準備します。
    ///
    /// WAT生成、Wasm module準備、関数解決はここで完了し、
    /// 演算呼び出し中には行いません。
    #[must_use]
    pub fn new() -> Self {
        Self {
            adapter: CeruneWatAdapter::new(),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for CeruneWatBackend {
    fn default() -> Self {
        Self::new()
    }
}

/// Cerune Native Object artifactによる計算バックエンドです。
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub struct CeruneNativeBackend {
    kind: BackendKind,
    adapter: Result<CeruneNativeAdapter, CeruneNativeAdapterError>,
}

#[cfg(not(target_arch = "wasm32"))]
impl CeruneNativeBackend {
    /// Cerune Native Object artifactの実行対象を準備します。
    ///
    /// Native Object生成、artifact adaptation、共有ライブラリ構築、
    /// 関数解決はここで完了し、演算呼び出し中には行いません。
    #[must_use]
    pub fn new() -> Self {
        Self {
            kind: BackendKind::CeruneNative,
            adapter: CeruneNativeAdapter::new(),
        }
    }
    #[must_use]
    pub fn ssa_backends() -> [Self; 5] {
        use whitebase_cerune_native_adapter::NativeInput;
        [
            (BackendKind::CeruneNativeSsa, NativeInput::Ssa),
            (
                BackendKind::CeruneNativeSsaConstFoldV1,
                NativeInput::SsaConstFoldV1,
            ),
            (
                BackendKind::CeruneNativeSsaCopyElimV1,
                NativeInput::SsaCopyElimV1,
            ),
            (BackendKind::CeruneNativeSsaSccpV1, NativeInput::SsaSccpV1),
            (BackendKind::CeruneNativeSsaLicmV1, NativeInput::SsaLicmV1),
        ]
        .map(|(kind, input)| Self {
            kind,
            adapter: CeruneNativeAdapter::with_input(input),
        })
    }
    #[must_use]
    pub fn register_reuse_backends() -> [Self; 6] {
        use whitebase_cerune_native_adapter::NativeInput;
        [
            (BackendKind::CeruneNativeMirReuse, NativeInput::MirReuse),
            (BackendKind::CeruneNativeSsaReuse, NativeInput::SsaReuse),
            (
                BackendKind::CeruneNativeSsaConstFoldV1Reuse,
                NativeInput::SsaConstFoldV1Reuse,
            ),
            (
                BackendKind::CeruneNativeSsaCopyElimV1Reuse,
                NativeInput::SsaCopyElimV1Reuse,
            ),
            (
                BackendKind::CeruneNativeSsaSccpV1Reuse,
                NativeInput::SsaSccpV1Reuse,
            ),
            (
                BackendKind::CeruneNativeSsaLicmV1Reuse,
                NativeInput::SsaLicmV1Reuse,
            ),
        ]
        .map(|(kind, input)| Self {
            kind,
            adapter: CeruneNativeAdapter::with_input(input),
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for CeruneNativeBackend {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl ComputeBackend for CeruneNativeBackend {
    fn kind(&self) -> BackendKind {
        self.kind
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::empty().with_add_scalar_f64()
    }

    fn is_available(&self) -> bool {
        self.adapter.is_ok()
    }

    fn add_f32(&self, _lhs: &[f32], _rhs: &[f32], _output: &mut [f32]) -> Result<(), ComputeError> {
        Err(ComputeError::OperationUnsupported {
            backend: self.kind(),
            operation: OperationKind::AddF32,
        })
    }

    fn add_scalar_f64(&self, lhs: f64, rhs: f64) -> Result<f64, ComputeError> {
        let adapter = self
            .adapter
            .as_ref()
            .map_err(|error| backend_failure(self.kind(), error))?;

        adapter
            .add_scalar_f64(lhs, rhs)
            .map_err(|error| backend_failure(self.kind(), error))
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl ComputeBackend for CeruneWatBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::CeruneWat
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::empty().with_add_scalar_f64()
    }

    fn is_available(&self) -> bool {
        self.adapter.is_ok()
    }

    fn add_f32(&self, _lhs: &[f32], _rhs: &[f32], _output: &mut [f32]) -> Result<(), ComputeError> {
        Err(ComputeError::OperationUnsupported {
            backend: self.kind(),
            operation: OperationKind::AddF32,
        })
    }

    fn add_scalar_f64(&self, lhs: f64, rhs: f64) -> Result<f64, ComputeError> {
        let adapter = self
            .adapter
            .as_ref()
            .map_err(|error| backend_failure(self.kind(), error))?;

        adapter
            .add_scalar_f64(lhs, rhs)
            .map_err(|error| backend_failure(self.kind(), error))
    }
}

/// Cerune ASM artifactによる計算バックエンドです。
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub struct CeruneAsmBackend {
    kind: BackendKind,
    adapter: Result<CeruneAsmAdapter, CeruneAsmAdapterError>,
}

#[cfg(not(target_arch = "wasm32"))]
impl CeruneAsmBackend {
    /// Cerune ASM artifactの実行対象を準備します。
    ///
    /// ASM生成、共有ライブラリ構築、関数解決はここで完了し、
    /// 演算呼び出し中には行いません。
    #[must_use]
    pub fn new() -> Self {
        Self {
            kind: BackendKind::CeruneAsm,
            adapter: CeruneAsmAdapter::new(),
        }
    }
    #[must_use]
    pub fn ssa_backends() -> [Self; 5] {
        use whitebase_cerune_asm_adapter::NativeInput;
        [
            (BackendKind::CeruneAsmSsa, NativeInput::Ssa),
            (
                BackendKind::CeruneAsmSsaConstFoldV1,
                NativeInput::SsaConstFoldV1,
            ),
            (
                BackendKind::CeruneAsmSsaCopyElimV1,
                NativeInput::SsaCopyElimV1,
            ),
            (BackendKind::CeruneAsmSsaSccpV1, NativeInput::SsaSccpV1),
            (BackendKind::CeruneAsmSsaLicmV1, NativeInput::SsaLicmV1),
        ]
        .map(|(kind, input)| Self {
            kind,
            adapter: CeruneAsmAdapter::with_input(input),
        })
    }
    #[must_use]
    pub fn register_reuse_backends() -> [Self; 6] {
        use whitebase_cerune_asm_adapter::NativeInput;
        [
            (BackendKind::CeruneAsmMirReuse, NativeInput::MirReuse),
            (BackendKind::CeruneAsmSsaReuse, NativeInput::SsaReuse),
            (
                BackendKind::CeruneAsmSsaConstFoldV1Reuse,
                NativeInput::SsaConstFoldV1Reuse,
            ),
            (
                BackendKind::CeruneAsmSsaCopyElimV1Reuse,
                NativeInput::SsaCopyElimV1Reuse,
            ),
            (
                BackendKind::CeruneAsmSsaSccpV1Reuse,
                NativeInput::SsaSccpV1Reuse,
            ),
            (
                BackendKind::CeruneAsmSsaLicmV1Reuse,
                NativeInput::SsaLicmV1Reuse,
            ),
        ]
        .map(|(kind, input)| Self {
            kind,
            adapter: CeruneAsmAdapter::with_input(input),
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for CeruneAsmBackend {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl ComputeBackend for CeruneAsmBackend {
    fn kind(&self) -> BackendKind {
        self.kind
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::empty().with_add_scalar_f64()
    }

    fn is_available(&self) -> bool {
        self.adapter.is_ok()
    }

    fn add_f32(&self, _lhs: &[f32], _rhs: &[f32], _output: &mut [f32]) -> Result<(), ComputeError> {
        Err(ComputeError::OperationUnsupported {
            backend: self.kind(),
            operation: OperationKind::AddF32,
        })
    }

    fn add_scalar_f64(&self, lhs: f64, rhs: f64) -> Result<f64, ComputeError> {
        let adapter = self
            .adapter
            .as_ref()
            .map_err(|error| backend_failure(self.kind(), error))?;

        adapter
            .add_scalar_f64(lhs, rhs)
            .map_err(|error| backend_failure(self.kind(), error))
    }
}

impl ComputeBackend for CeruneFunctionBackend {
    fn kind(&self) -> BackendKind {
        self.kind
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::empty().with_add_scalar_f64()
    }

    fn is_available(&self) -> bool {
        self.adapter.is_ok()
    }

    fn add_f32(&self, _lhs: &[f32], _rhs: &[f32], _output: &mut [f32]) -> Result<(), ComputeError> {
        Err(ComputeError::OperationUnsupported {
            backend: self.kind(),
            operation: OperationKind::AddF32,
        })
    }

    fn add_scalar_f64(&self, lhs: f64, rhs: f64) -> Result<f64, ComputeError> {
        let adapter = self
            .adapter
            .as_ref()
            .map_err(|error| backend_failure(self.kind(), error))?;

        adapter
            .add_scalar_f64(lhs, rhs)
            .map_err(|error| backend_failure(self.kind(), error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_cerune_vm_capabilities() {
        let backend = CeruneVmBackend::new();
        let capabilities = backend.capabilities();

        assert!(backend.is_available());
        assert!(capabilities.supports(OperationKind::AddScalarF64));
        assert!(!capabilities.supports(OperationKind::AddF32));
        assert!(!capabilities.supports(OperationKind::AddF64));
        assert!(!capabilities.supports(OperationKind::SumF64));
    }

    #[test]
    fn adds_f64_scalars_through_compute_backend() {
        let backend = CeruneVmBackend::new();

        let result = backend.add_scalar_f64(0.1, 0.2).unwrap();

        assert_eq!(result.to_bits(), 0x3fd3_3333_3333_3334);
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn reports_cerune_c_capabilities() {
        let backend = CeruneCBackend::new();
        let capabilities = backend.capabilities();

        assert!(backend.is_available());
        assert!(capabilities.supports(OperationKind::AddScalarF64));
        assert!(!capabilities.supports(OperationKind::AddF32));
        assert!(!capabilities.supports(OperationKind::AddF64));
        assert!(!capabilities.supports(OperationKind::SumF64));
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn adds_f64_scalars_through_c_compute_backend() {
        let backend = CeruneCBackend::new();

        let result = backend.add_scalar_f64(0.1, 0.2).unwrap();

        assert_eq!(result.to_bits(), 0x3fd3_3333_3333_3334);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn reports_cerune_llvm_capabilities() {
        let backend = CeruneLlvmBackend::new();
        let capabilities = backend.capabilities();

        assert!(backend.is_available());
        assert!(capabilities.supports(OperationKind::AddScalarF64));
        assert!(!capabilities.supports(OperationKind::AddF32));
        assert!(!capabilities.supports(OperationKind::AddF64));
        assert!(!capabilities.supports(OperationKind::SumF64));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn adds_f64_scalars_through_llvm_compute_backend() {
        let backend = CeruneLlvmBackend::new();

        let result = backend.add_scalar_f64(0.1, 0.2).unwrap();

        assert_eq!(result.to_bits(), 0x3fd3_3333_3333_3334);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn reports_cerune_qbe_capabilities() {
        let backend = CeruneQbeBackend::new();
        let capabilities = backend.capabilities();

        assert!(capabilities.supports(OperationKind::AddScalarF64));
        assert!(!capabilities.supports(OperationKind::AddF32));
        assert!(!capabilities.supports(OperationKind::AddF64));
        assert!(!capabilities.supports(OperationKind::SumF64));
    }

    #[cfg(all(target_arch = "x86_64", target_os = "linux"))]
    #[test]
    fn adds_f64_scalars_through_cerune_qbe_backend() {
        let backend = CeruneQbeBackend::new();

        if !backend.is_available() {
            return;
        }

        let result = backend.add_scalar_f64(0.1, 0.2).unwrap();

        assert_eq!(result.to_bits(), 0x3fd3_3333_3333_3334);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn reports_cerune_wat_capabilities() {
        let backend = CeruneWatBackend::new();
        let capabilities = backend.capabilities();

        assert!(backend.is_available());
        assert!(capabilities.supports(OperationKind::AddScalarF64));
        assert!(!capabilities.supports(OperationKind::AddF32));
        assert!(!capabilities.supports(OperationKind::AddF64));
        assert!(!capabilities.supports(OperationKind::SumF64));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn adds_f64_scalars_through_cerune_wat_backend() {
        let backend = CeruneWatBackend::new();

        let result = backend.add_scalar_f64(0.1, 0.2).unwrap();

        assert_eq!(result.to_bits(), 0x3fd3_3333_3333_3334);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn reports_cerune_asm_capabilities() {
        let backend = CeruneAsmBackend::new();
        let capabilities = backend.capabilities();

        assert!(capabilities.supports(OperationKind::AddScalarF64));
        assert!(!capabilities.supports(OperationKind::AddF32));
        assert!(!capabilities.supports(OperationKind::AddF64));
        assert!(!capabilities.supports(OperationKind::SumF64));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn adds_f64_scalars_through_cerune_asm_backend_when_available() {
        let backend = CeruneAsmBackend::new();

        if !backend.is_available() {
            return;
        }

        let result = backend.add_scalar_f64(0.1, 0.2).unwrap();

        assert_eq!(result.to_bits(), 0x3fd3_3333_3333_3334);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn reports_cerune_native_capabilities() {
        let backend = CeruneNativeBackend::new();
        let capabilities = backend.capabilities();

        assert!(capabilities.supports(OperationKind::AddScalarF64));
        assert!(!capabilities.supports(OperationKind::AddF32));
        assert!(!capabilities.supports(OperationKind::AddF64));
        assert!(!capabilities.supports(OperationKind::SumF64));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn adds_f64_scalars_through_cerune_native_backend_when_available() {
        let backend = CeruneNativeBackend::new();

        if !backend.is_available() {
            return;
        }

        let result = backend.add_scalar_f64(0.1, 0.2).unwrap();

        assert_eq!(result.to_bits(), 0x3fd3_3333_3333_3334);
    }
}
