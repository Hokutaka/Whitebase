#![forbid(unsafe_code)]

use std::{error::Error, fmt};

use cerune_lang::compile_to_wat;

#[cfg(not(target_arch = "wasm32"))]
use std::sync::Mutex;

#[cfg(not(target_arch = "wasm32"))]
use wasmi::{Engine, F64, Linker, Module, Store, TypedFunc};

#[cfg(not(target_arch = "wasm32"))]
#[path = "../../scalar_library.rs"]
mod scalar_library;

const ADD_SCALAR_F64_SOURCE: &str = include_str!("../../add_scalar_f64.ceru");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CeruneWatAdapterError {
    /// CeruneソースからWATを生成できませんでした。
    Compilation(String),

    /// Whitebase用WAT glueを生成できませんでした。
    HostGlue(String),

    /// Wasm runtimeを準備できませんでした。
    RuntimePreparation(String),

    /// Wasm関数の実行に失敗しました。
    RuntimeExecution(String),

    /// Wasm storeのロックを取得できませんでした。
    StoreUnavailable,
}

impl fmt::Display for CeruneWatAdapterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Compilation(message) => {
                write!(formatter, "Cerune WAT compilation failed: {message}")
            }

            Self::HostGlue(message) => {
                write!(formatter, "Cerune WAT host glue failed: {message}")
            }
            Self::RuntimePreparation(message) => {
                write!(
                    formatter,
                    "Cerune WAT runtime preparation failed: {message}"
                )
            }
            Self::RuntimeExecution(message) => {
                write!(formatter, "Cerune WAT runtime execution failed: {message}")
            }
            Self::StoreUnavailable => {
                write!(formatter, "Cerune WAT runtime store is unavailable")
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn add_scalar_library() -> Result<cerune_lang::codegen::wat::library::Library, CeruneWatAdapterError>
{
    let compilation = cerune_lang::modules::from_source(scalar_library::SOURCE)
        .map_err(|e| CeruneWatAdapterError::Compilation(e.diagnostic.message().to_owned()))?;
    cerune_lang::codegen::wat::emit_library(&compilation, &[scalar_library::NAME])
        .map_err(|e| CeruneWatAdapterError::HostGlue(e.message().to_owned()))
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub struct CeruneWatAdapter {
    store: Mutex<Store<()>>,
    add_scalar_f64: TypedFunc<(F64, F64), F64>,
}

#[cfg(not(target_arch = "wasm32"))]
impl CeruneWatAdapter {
    pub fn new() -> Result<Self, CeruneWatAdapterError> {
        let library = add_scalar_library()?;

        let engine = Engine::default();

        let module = Module::new(&engine, library.wat().as_bytes())
            .map_err(|error| CeruneWatAdapterError::RuntimePreparation(error.to_string()))?;

        let mut store = Store::new(&engine, ());
        let linker = Linker::new(&engine);
        let instance = linker
            .instantiate_and_start(&mut store, &module)
            .map_err(|error| CeruneWatAdapterError::RuntimePreparation(error.to_string()))?;

        let add_scalar_f64 = instance
            .get_typed_func::<(F64, F64), F64>(&store, scalar_library::NAME)
            .map_err(|error| CeruneWatAdapterError::RuntimePreparation(error.to_string()))?;

        Ok(Self {
            store: Mutex::new(store),
            add_scalar_f64,
        })
    }

    pub fn add_scalar_f64(&self, lhs: f64, rhs: f64) -> Result<f64, CeruneWatAdapterError> {
        let mut store = self
            .store
            .lock()
            .map_err(|_| CeruneWatAdapterError::StoreUnavailable)?;

        let result = self
            .add_scalar_f64
            .call(&mut *store, (lhs.into(), rhs.into()))
            .map_err(|error| CeruneWatAdapterError::RuntimeExecution(error.to_string()))?;

        Ok(result.into())
    }
}

impl Error for CeruneWatAdapterError {}

/// `f64 + f64 -> f64` のCerune関数をWAT artifactとして生成します。
pub fn emit_add_scalar_f64_wat() -> Result<String, CeruneWatAdapterError> {
    compile_to_wat(ADD_SCALAR_F64_SOURCE)
        .map_err(|error| CeruneWatAdapterError::Compilation(error.message().to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_add_scalar_f64_wat_artifact() {
        let wat = emit_add_scalar_f64_wat().unwrap();

        assert!(wat.contains("f64.add"));
        assert!(wat.contains(r#"(export "main" (func $main))"#));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn library_exports_only_the_typed_add_function() {
        use cerune_lang::codegen::wat::library::ScalarType::F64;
        let library = add_scalar_library().unwrap();
        let [add] = library.exports() else {
            panic!("expected one WAT export")
        };
        assert_eq!(add.parameters(), &[F64, F64]);
        assert_eq!(add.result(), F64);
        let span = add.span();
        assert_eq!(&scalar_library::SOURCE[span.start()..span.end()], "add");
        let wat = library.wat();
        assert!(wat.contains(r#"(export "add" "#));
        assert_eq!(wat.matches("(export ").count(), 1);
        assert!(!wat.contains("(import "));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn prepares_and_executes_add_scalar_f64_wat() {
        let adapter = CeruneWatAdapter::new().unwrap();

        let result = adapter.add_scalar_f64(0.1, 0.2).unwrap();

        assert_eq!(result.to_bits(), 0x3fd3_3333_3333_3334);
    }
}
