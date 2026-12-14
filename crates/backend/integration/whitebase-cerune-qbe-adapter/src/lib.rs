//! Cerune QBE artifactをWhitebaseの計算経路へ接続するためのアダプターです。

#![deny(unsafe_op_in_unsafe_fn)]

use std::{error::Error, fmt};

use cerune_lang::{codegen::qbe::Target, compile_to_qbe_with_target};

#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
))]
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
))]
use libloading::Library;

#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
))]
use tempfile::TempDir;

const ADD_SCALAR_F64_SOURCE: &str = include_str!("../../add_scalar_f64.ceru");

#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
))]
const ADD_SCALAR_F64_SYMBOL: &[u8] = b"whitebase_cerune_add_scalar_f64\0";

#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
))]
type AddScalarF64Function = unsafe extern "C" fn(f64, f64) -> f64;

/// WhitebaseがCerune QBE生成時に選択するターゲットです。
///
/// 実行する OS に対応する呼出し規約を QBE とリンカの両方に指定します。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CeruneQbeTarget {
    /// Linux x86-64 / GNU ABI。
    X86_64UnknownLinuxGnu,
    X86_64PcWindowsMsvc,
}

impl CeruneQbeTarget {
    /// Cerune側のtarget tripleを返します。
    #[must_use]
    pub const fn triple(self) -> &'static str {
        match self {
            Self::X86_64UnknownLinuxGnu => "x86_64-unknown-linux-gnu",
            Self::X86_64PcWindowsMsvc => "x86_64-pc-windows-msvc",
        }
    }

    const fn cerune_target(self) -> Target {
        match self {
            Self::X86_64UnknownLinuxGnu => Target::X86_64UnknownLinuxGnu,
            Self::X86_64PcWindowsMsvc => Target::X86_64PcWindowsMsvc,
        }
    }
}

/// Cerune QBE adapterで発生したエラーです。
#[derive(Debug)]
pub enum CeruneQbeAdapterError {
    /// CeruneソースからQBE IRを生成できませんでした。
    Compilation { message: String },

    /// 現在のホストではQBE native実行を提供しません。
    UnsupportedHost {
        architecture: &'static str,
        operating_system: &'static str,
    },

    /// QBE実行ファイルを見つけられませんでした。
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
    ))]
    QbeUnavailable,

    /// C compilerを見つけられませんでした。
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
    ))]
    CompilerUnavailable,

    /// ファイルまたはプロセス操作に失敗しました。
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
    ))]
    Io {
        operation: &'static str,
        source: io::Error,
    },

    /// QBEによるassembly生成に失敗しました。
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
    ))]
    QbeFailed {
        program: String,
        status: String,
        stderr: String,
    },

    /// C compilerによる共有ライブラリ生成に失敗しました。
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
    ))]
    CompilerFailed {
        program: String,
        status: String,
        stderr: String,
    },

    /// 生成した共有ライブラリを読み込めませんでした。
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
    ))]
    LibraryLoad { message: String },

    /// Whitebase用symbolを解決できませんでした。
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
    ))]
    SymbolLoad { message: String },
}

impl fmt::Display for CeruneQbeAdapterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Compilation { message } => {
                write!(
                    formatter,
                    "failed to compile Cerune source to QBE: {message}"
                )
            }
            Self::UnsupportedHost {
                architecture,
                operating_system,
            } => {
                write!(
                    formatter,
                    "Cerune QBE native execution is unsupported on \
                     {architecture}-{operating_system}"
                )
            }

            #[cfg(all(
                target_arch = "x86_64",
                any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
            ))]
            Self::QbeUnavailable => {
                write!(formatter, "QBE executable is unavailable")
            }

            #[cfg(all(
                target_arch = "x86_64",
                any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
            ))]
            Self::CompilerUnavailable => {
                write!(formatter, "C compiler is unavailable")
            }

            #[cfg(all(
                target_arch = "x86_64",
                any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
            ))]
            Self::Io { operation, source } => {
                write!(formatter, "{operation} failed: {source}")
            }

            #[cfg(all(
                target_arch = "x86_64",
                any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
            ))]
            Self::QbeFailed {
                program,
                status,
                stderr,
            } => {
                write!(formatter, "QBE failed ({program}, {status}): {stderr}")
            }

            #[cfg(all(
                target_arch = "x86_64",
                any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
            ))]
            Self::CompilerFailed {
                program,
                status,
                stderr,
            } => {
                write!(
                    formatter,
                    "C compiler failed ({program}, {status}): {stderr}"
                )
            }

            #[cfg(all(
                target_arch = "x86_64",
                any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
            ))]
            Self::LibraryLoad { message } => {
                write!(formatter, "failed to load QBE shared library: {message}")
            }

            #[cfg(all(
                target_arch = "x86_64",
                any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
            ))]
            Self::SymbolLoad { message } => {
                write!(formatter, "failed to load QBE symbol: {message}")
            }
        }
    }
}

impl Error for CeruneQbeAdapterError {
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
    ))]
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// `AddScalarF64`用のCerune QBE artifactを生成します。
///
/// # Errors
///
/// CeruneソースからQBE IRを生成できない場合は
/// [`CeruneQbeAdapterError`]を返します。
pub fn emit_add_scalar_f64_qbe(target: CeruneQbeTarget) -> Result<String, CeruneQbeAdapterError> {
    compile_to_qbe_with_target(ADD_SCALAR_F64_SOURCE, Some(target.cerune_target())).map_err(
        |error| CeruneQbeAdapterError::Compilation {
            message: error.message().to_owned(),
        },
    )
}

/// Cerune QBE artifactをnative共有ライブラリとして実行します。
#[derive(Debug)]
pub struct CeruneQbeAdapter {
    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
    ))]
    add_scalar_f64: AddScalarF64Function,

    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
    ))]
    _library: Library,

    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
    ))]
    _workspace: TempDir,
}

impl CeruneQbeAdapter {
    /// QBE artifact生成、assembly生成、共有ライブラリ生成、
    /// symbol解決までを完了したadapterを生成します。
    ///
    /// # Errors
    ///
    /// QBE native実行に必要なtoolchainを準備できない場合は
    /// [`CeruneQbeAdapterError`]を返します。
    pub fn new() -> Result<Self, CeruneQbeAdapterError> {
        #[cfg(all(
            target_arch = "x86_64",
            any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
        ))]
        {
            Self::prepare(if cfg!(windows) {
                CeruneQbeTarget::X86_64PcWindowsMsvc
            } else {
                CeruneQbeTarget::X86_64UnknownLinuxGnu
            })
        }

        #[cfg(not(all(
            target_arch = "x86_64",
            any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
        )))]
        {
            Err(CeruneQbeAdapterError::UnsupportedHost {
                architecture: std::env::consts::ARCH,
                operating_system: std::env::consts::OS,
            })
        }
    }

    /// 準備済みのQBE native関数で`f64`スカラー値を加算します。
    #[must_use]
    pub fn add_scalar_f64(&self, lhs: f64, rhs: f64) -> f64 {
        #[cfg(all(
            target_arch = "x86_64",
            any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
        ))]
        {
            // SAFETY:
            // `new`でWhitebase所有の固定symbolを解決し、
            // libraryとworkspaceをadapterの生存期間中保持しています。
            unsafe { (self.add_scalar_f64)(lhs, rhs) }
        }

        #[cfg(not(all(
            target_arch = "x86_64",
            any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
        )))]
        {
            let _ = (lhs, rhs);
            unreachable!("CeruneQbeAdapter cannot be constructed on an unsupported host");
        }
    }

    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
    ))]
    fn prepare(target: CeruneQbeTarget) -> Result<Self, CeruneQbeAdapterError> {
        let workspace = tempfile::tempdir().map_err(|source| CeruneQbeAdapterError::Io {
            operation: "create QBE temporary directory",
            source,
        })?;

        let qbe_path = workspace.path().join("add_scalar_f64.ssa");
        let assembly_path = workspace.path().join("add_scalar_f64.s");
        let library_path = workspace.path().join(format!(
            "whitebase_cerune_qbe.{}",
            env::consts::DLL_EXTENSION
        ));

        let mut qbe = emit_add_scalar_f64_qbe(target)?;

        qbe.push_str(qbe_host_glue());

        fs::write(&qbe_path, qbe).map_err(|source| CeruneQbeAdapterError::Io {
            operation: "write QBE artifact",
            source,
        })?;

        compile_qbe_to_assembly(target, &qbe_path, &assembly_path)?;
        compile_shared_library(&assembly_path, &library_path)?;

        // SAFETY:
        // `library_path` is the shared object generated immediately above,
        // and `Library` is retained by the adapter.
        let library = unsafe { Library::new(&library_path) }.map_err(|error| {
            CeruneQbeAdapterError::LibraryLoad {
                message: error.to_string(),
            }
        })?;

        // SAFETY:
        // The symbol is emitted by the fixed Whitebase-owned QBE wrapper
        // with the exact C ABI signature declared by AddScalarF64Function.
        let add_scalar_f64 = unsafe {
            let symbol = library
                .get::<AddScalarF64Function>(ADD_SCALAR_F64_SYMBOL)
                .map_err(|error| CeruneQbeAdapterError::SymbolLoad {
                    message: error.to_string(),
                })?;

            *symbol
        };

        Ok(Self {
            add_scalar_f64,
            _library: library,
            _workspace: workspace,
        })
    }
}

#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
))]
fn qbe_host_glue() -> &'static str {
    r#"

export function d $whitebase_cerune_add_scalar_f64(d %lhs, d %rhs) {
@start
  %result =d call $cerune_fn_add_0(d %lhs, d %rhs)
  ret %result
}
"#
}

#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
))]
fn compile_qbe_to_assembly(
    target: CeruneQbeTarget,
    input: &Path,
    output: &Path,
) -> Result<(), CeruneQbeAdapterError> {
    for program in qbe_candidates() {
        let mut command = Command::new(&program);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x08000000);
        let result = command
            .arg("-t")
            .arg(match target {
                CeruneQbeTarget::X86_64UnknownLinuxGnu => "amd64_sysv",
                CeruneQbeTarget::X86_64PcWindowsMsvc => "amd64_win",
            })
            .arg("-o")
            .arg(output)
            .arg(input)
            .output();

        match result {
            Ok(result) if result.status.success() => return Ok(()),
            Ok(result) => {
                return Err(CeruneQbeAdapterError::QbeFailed {
                    program: program.display().to_string(),
                    status: result.status.to_string(),
                    stderr: String::from_utf8_lossy(&result.stderr).trim().to_owned(),
                });
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(CeruneQbeAdapterError::Io {
                    operation: "launch QBE",
                    source,
                });
            }
        }
    }

    Err(CeruneQbeAdapterError::QbeUnavailable)
}

#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
))]
fn compile_shared_library(input: &Path, output: &Path) -> Result<(), CeruneQbeAdapterError> {
    for program in compiler_candidates() {
        let mut command = Command::new(&program);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x08000000);
        command.arg("-shared");
        if cfg!(windows) {
            command.args([
                "--target=x86_64-pc-windows-msvc",
                "-fuse-ld=lld",
                "-Wl,/export:whitebase_cerune_add_scalar_f64",
            ]);
        } else {
            command.arg("-fPIC");
        }
        let result = command.arg(input).arg("-o").arg(output).output();

        match result {
            Ok(result) if result.status.success() => return Ok(()),
            Ok(result) => {
                return Err(CeruneQbeAdapterError::CompilerFailed {
                    program: program.display().to_string(),
                    status: result.status.to_string(),
                    stderr: String::from_utf8_lossy(&result.stderr).trim().to_owned(),
                });
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(CeruneQbeAdapterError::Io {
                    operation: "launch C compiler",
                    source,
                });
            }
        }
    }

    Err(CeruneQbeAdapterError::CompilerUnavailable)
}

#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
))]
fn qbe_candidates() -> Vec<PathBuf> {
    vec![
        env::var_os("WHITEBASE_QBE")
            .or_else(|| env::var_os("QBE"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("qbe")),
    ]
}

#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
))]
fn compiler_candidates() -> Vec<PathBuf> {
    if cfg!(windows) {
        return vec![
            env::var_os("WHITEBASE_CLANG")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("clang")),
        ];
    }
    let mut candidates = Vec::new();

    if let Some(program) = env::var_os("CC") {
        candidates.push(PathBuf::from(program));
    }

    candidates.push(PathBuf::from("cc"));
    candidates.push(PathBuf::from("gcc"));
    candidates.push(PathBuf::from("clang"));

    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_windows_abi() {
        let qbe = emit_add_scalar_f64_qbe(CeruneQbeTarget::X86_64PcWindowsMsvc).unwrap();
        assert!(qbe.starts_with("# target: x86_64-pc-windows-msvc (qbe -t amd64_win)"));
    }

    #[test]
    fn emits_linux_add_scalar_f64_qbe_artifact() {
        let qbe = emit_add_scalar_f64_qbe(CeruneQbeTarget::X86_64UnknownLinuxGnu).unwrap();

        assert!(qbe.starts_with("# target: x86_64-unknown-linux-gnu (qbe -t amd64_sysv)"));
        assert!(qbe.contains("function d $cerune_fn_add_0(d %arg0, d %arg1)"));
        assert!(qbe.contains("=d add"));
        assert!(qbe.contains("export function w $main()"));
    }

    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
    ))]
    #[test]
    fn prepares_and_executes_qbe_add_scalar_f64() {
        let adapter = match CeruneQbeAdapter::new() {
            Ok(adapter) => adapter,
            Err(CeruneQbeAdapterError::QbeUnavailable)
            | Err(CeruneQbeAdapterError::CompilerUnavailable) => return,
            Err(error) => panic!("failed to prepare QBE adapter: {error}"),
        };

        let result = adapter.add_scalar_f64(0.1, 0.2);

        assert_eq!(result.to_bits(), 0x3fd3_3333_3333_3334);
    }

    #[cfg(all(
        target_arch = "x86_64",
        any(target_os = "linux", all(target_os = "windows", target_env = "msvc"))
    ))]
    #[test]
    fn reuses_prepared_qbe_function() {
        let adapter = match CeruneQbeAdapter::new() {
            Ok(adapter) => adapter,
            Err(CeruneQbeAdapterError::QbeUnavailable)
            | Err(CeruneQbeAdapterError::CompilerUnavailable) => return,
            Err(error) => panic!("failed to prepare QBE adapter: {error}"),
        };

        assert_eq!(adapter.add_scalar_f64(1.25, 2.5), 3.75);
        assert_eq!(adapter.add_scalar_f64(-4.0, 1.5), -2.5);
    }
}
