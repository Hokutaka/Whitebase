use crate::{BackendCapabilities, ComputeError, OperationKind};

/// Whitebaseで利用できる計算バックエンドの種類です。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackendKind {
    /// RustによるScalar実装。
    RustScalar,

    /// RustによるSIMD実装。
    RustSimd,

    /// Cerune runs its typed functions directly.
    CeruneHir,
    CeruneMir,
    CeruneSsa,
    CeruneSsaConstFoldV1,
    CeruneSsaCopyElimV1,
    CeruneSsaSccpV1,
    CeruneSsaLicmV1,

    /// Cerune VMによる実装。
    CeruneVm,

    /// Cerune C artifactによる実装。
    CeruneC,

    /// Cerune LLVM artifactによる実装。
    CeruneLlvm,

    /// Cerune QBE artifactによる実装。
    CeruneQbe,

    /// Cerune WAT artifactによる実装。
    CeruneWat,

    /// Cerune ASM artifactによる実装。
    CeruneAsm,
    CeruneAsmSsa,
    CeruneAsmSsaConstFoldV1,
    CeruneAsmSsaCopyElimV1,
    CeruneAsmSsaSccpV1,
    CeruneAsmSsaLicmV1,
    CeruneAsmMirReuse,
    CeruneAsmSsaReuse,
    CeruneAsmSsaConstFoldV1Reuse,
    CeruneAsmSsaCopyElimV1Reuse,
    CeruneAsmSsaSccpV1Reuse,
    CeruneAsmSsaLicmV1Reuse,

    /// Cerune Native Object artifactによる実装。
    CeruneNative,
    CeruneNativeSsa,
    CeruneNativeSsaConstFoldV1,
    CeruneNativeSsaCopyElimV1,
    CeruneNativeSsaSccpV1,
    CeruneNativeSsaLicmV1,
    CeruneNativeMirReuse,
    CeruneNativeSsaReuse,
    CeruneNativeSsaConstFoldV1Reuse,
    CeruneNativeSsaCopyElimV1Reuse,
    CeruneNativeSsaSccpV1Reuse,
    CeruneNativeSsaLicmV1Reuse,

    /// C++によるScalar実装。
    CppScalar,

    /// C++によるAVX実装。
    CppAvx,

    /// AssemblyによるScalar実装。
    AssemblyScalar,

    /// AssemblyによるAVX実装。
    AssemblyAvx,

    /// Windows GNU環境のGCCによるScalar実装。
    WindowsGnuCppScalar,

    /// Windows GNU環境のGCCによるAVX実装。
    WindowsGnuCppAvx,

    /// Windows GNU環境のNASMによるScalar実装。
    WindowsGnuAssemblyScalar,

    /// Windows GNU環境のNASMによるAVX実装。
    WindowsGnuAssemblyAvx,
}

impl BackendKind {
    /// 表示用の安定した名前を返します。
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::RustScalar => "Rust Scalar",
            Self::RustSimd => "Rust SIMD",
            Self::CeruneHir => "Cerune HIR",
            Self::CeruneMir => "Cerune MIR",
            Self::CeruneSsa => "Cerune SSA",
            Self::CeruneSsaConstFoldV1 => "Cerune SSA (ssa-const-fold-v1)",
            Self::CeruneSsaCopyElimV1 => "Cerune SSA (ssa-copy-elim-v1)",
            Self::CeruneSsaSccpV1 => "Cerune SSA (ssa-sccp-v1)",
            Self::CeruneSsaLicmV1 => "Cerune SSA (ssa-licm-v1)",
            Self::CeruneVm => "Cerune VM",
            Self::CeruneC => "Cerune C",
            Self::CeruneLlvm => "Cerune LLVM",
            Self::CeruneQbe => "Cerune QBE",
            Self::CeruneWat => "Cerune WAT",
            Self::CeruneAsm => "Cerune ASM",
            Self::CeruneAsmSsa => "Cerune ASM (SSA)",
            Self::CeruneAsmSsaConstFoldV1 => "Cerune ASM (SSA, ssa-const-fold-v1)",
            Self::CeruneAsmSsaCopyElimV1 => "Cerune ASM (SSA, ssa-copy-elim-v1)",
            Self::CeruneAsmSsaSccpV1 => "Cerune ASM (SSA, ssa-sccp-v1)",
            Self::CeruneAsmSsaLicmV1 => "Cerune ASM (SSA, ssa-licm-v1)",
            Self::CeruneAsmMirReuse => "Cerune ASM (MIR, register reuse)",
            Self::CeruneAsmSsaReuse => "Cerune ASM (SSA, register reuse)",
            Self::CeruneAsmSsaConstFoldV1Reuse => {
                "Cerune ASM (SSA, ssa-const-fold-v1, register reuse)"
            }
            Self::CeruneAsmSsaCopyElimV1Reuse => {
                "Cerune ASM (SSA, ssa-copy-elim-v1, register reuse)"
            }
            Self::CeruneAsmSsaSccpV1Reuse => "Cerune ASM (SSA, ssa-sccp-v1, register reuse)",
            Self::CeruneAsmSsaLicmV1Reuse => "Cerune ASM (SSA, ssa-licm-v1, register reuse)",
            Self::CeruneNative => "Cerune Native Object",
            Self::CeruneNativeSsa => "Cerune Native Object (SSA)",
            Self::CeruneNativeSsaConstFoldV1 => "Cerune Native Object (SSA, ssa-const-fold-v1)",
            Self::CeruneNativeSsaCopyElimV1 => "Cerune Native Object (SSA, ssa-copy-elim-v1)",
            Self::CeruneNativeSsaSccpV1 => "Cerune Native Object (SSA, ssa-sccp-v1)",
            Self::CeruneNativeSsaLicmV1 => "Cerune Native Object (SSA, ssa-licm-v1)",
            Self::CeruneNativeMirReuse => "Cerune Native Object (MIR, register reuse)",
            Self::CeruneNativeSsaReuse => "Cerune Native Object (SSA, register reuse)",
            Self::CeruneNativeSsaConstFoldV1Reuse => {
                "Cerune Native Object (SSA, ssa-const-fold-v1, register reuse)"
            }
            Self::CeruneNativeSsaCopyElimV1Reuse => {
                "Cerune Native Object (SSA, ssa-copy-elim-v1, register reuse)"
            }
            Self::CeruneNativeSsaSccpV1Reuse => {
                "Cerune Native Object (SSA, ssa-sccp-v1, register reuse)"
            }
            Self::CeruneNativeSsaLicmV1Reuse => {
                "Cerune Native Object (SSA, ssa-licm-v1, register reuse)"
            }
            Self::CppScalar => "C++ Scalar",
            Self::CppAvx => "C++ AVX",
            Self::AssemblyScalar => "Assembly Scalar",
            Self::AssemblyAvx => "Assembly AVX",
            Self::WindowsGnuCppScalar => "Windows GCC Scalar",
            Self::WindowsGnuCppAvx => "Windows GCC AVX",
            Self::WindowsGnuAssemblyScalar => "Windows NASM Scalar",
            Self::WindowsGnuAssemblyAvx => "Windows NASM AVX",
        }
    }
}

/// 計算バックエンドが満たす共通インターフェースです。
///
/// 時間計測、結果保存、バックエンド間比較は担当しません。
/// それらはRunner層が担当します。
pub trait ComputeBackend: Send + Sync {
    /// バックエンドの種類を返します。
    fn kind(&self) -> BackendKind;

    /// バックエンドの能力を返します。
    fn capabilities(&self) -> BackendCapabilities;

    /// 現在の実行環境で利用可能か返します。
    fn is_available(&self) -> bool;

    /// 2つの`f32`配列を要素ごとに加算します。
    fn add_f32(&self, lhs: &[f32], rhs: &[f32], output: &mut [f32]) -> Result<(), ComputeError>;

    /// 2つの`f64`配列を要素ごとに加算します。
    fn add_f64(&self, _lhs: &[f64], _rhs: &[f64], _output: &mut [f64]) -> Result<(), ComputeError> {
        Err(ComputeError::OperationUnsupported {
            backend: self.kind(),
            operation: OperationKind::AddF64,
        })
    }

    /// 2つの`f64`スカラー値を加算します。
    fn add_scalar_f64(&self, _lhs: f64, _rhs: f64) -> Result<f64, ComputeError> {
        Err(ComputeError::OperationUnsupported {
            backend: self.kind(),
            operation: OperationKind::AddScalarF64,
        })
    }

    /// `f64`配列の要素を合計します。空配列の合計は`0.0`です。
    fn sum_f64(&self, _input: &[f64]) -> Result<f64, ComputeError> {
        Err(ComputeError::OperationUnsupported {
            backend: self.kind(),
            operation: OperationKind::SumF64,
        })
    }
}
