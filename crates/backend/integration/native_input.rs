//! Prepare the same native instructions for assembly and object generation.
use cerune_lang::{
    codegen::x86_64::{
        self, NativeProgram, Target,
        library::{self, Abi, Options},
    },
    compile_to_ir,
    diagnostic::Diagnostic,
    ir::Type,
    mir::{self, ssa},
    modules,
};

#[path = "scalar_library.rs"]
mod scalar_library;

pub(super) const LINUX_ADD_SYMBOL: &str = "cerune_export_add";

#[derive(Clone, Copy, Debug)]
pub enum NativeInput {
    Mir,
    Ssa,
    SsaConstFoldV1,
    SsaCopyElimV1,
    SsaSccpV1,
    SsaLicmV1,
    MirReuse,
    SsaReuse,
    SsaConstFoldV1Reuse,
    SsaCopyElimV1Reuse,
    SsaSccpV1Reuse,
    SsaLicmV1Reuse,
}

impl NativeInput {
    fn uses_ssa(self) -> bool {
        !matches!(self, Self::Mir | Self::MirReuse)
    }

    fn pass(self) -> Option<ssa::Pass> {
        use NativeInput::*;
        match self {
            SsaConstFoldV1 | SsaConstFoldV1Reuse => Some(ssa::Pass::ConstFold),
            SsaCopyElimV1 | SsaCopyElimV1Reuse => Some(ssa::Pass::CopyElim),
            SsaSccpV1 | SsaSccpV1Reuse => Some(ssa::Pass::Sccp),
            SsaLicmV1 | SsaLicmV1Reuse => Some(ssa::Pass::Licm),
            Ssa | SsaReuse | Mir | MirReuse => None,
        }
    }

    fn reuse_loads(self) -> bool {
        use NativeInput::*;
        matches!(
            self,
            MirReuse
                | SsaReuse
                | SsaConstFoldV1Reuse
                | SsaCopyElimV1Reuse
                | SsaSccpV1Reuse
                | SsaLicmV1Reuse
        )
    }

    /// Inspect the exact program used for the Linux shared library before linking.
    pub fn linux_library(self) -> Result<library::Library, Diagnostic> {
        self.compile_library(scalar_library::SOURCE)
    }

    fn compile_library(self, source: &str) -> Result<library::Library, Diagnostic> {
        let compilation = modules::from_source(source).map_err(|err| err.diagnostic)?;
        let mut options = Options::new(Target::X86_64UnknownLinuxGnu, Abi::Direct);
        options.ssa = self.uses_ssa();
        options.reuse_loads = self.reuse_loads();
        let names = &[scalar_library::NAME];
        let lib = match self.pass() {
            Some(pass) => {
                library::emit_library_with_pass(&compilation, names, options, pass)?.library
            }
            None => library::emit_library(&compilation, names, options)?,
        };
        // Both adapters resolve an unsafe extern "C" fn(f64, f64) -> f64.
        // Refuse a changed declaration before linking or loading a function pointer.
        match lib.exports() {
            [add]
                if add.symbol() == LINUX_ADD_SYMBOL
                    && add.parameters() == [Type::F64, Type::F64]
                    && add.result() == &Type::F64 =>
            {
                Ok(lib)
            }
            _ => Err(Diagnostic::without_span(
                "expected a single cerune_export_add(f64, f64) -> f64 export",
            )),
        }
    }

    pub(super) fn select(self, source: &str, target: Target) -> Result<NativeProgram, Diagnostic> {
        let hir = compile_to_ir(source)?;
        let mir = mir::lower(&hir).map_err(|e| e.diagnostic())?;
        let mir = if !self.uses_ssa() {
            mir
        } else {
            let ssa = ssa::construct(&mir).map_err(|e| e.diagnostic())?;
            let code = if let Some(p) = self.pass() {
                p.apply(&ssa).map_err(|e| e.diagnostic())?.into_program()
            } else {
                ssa
            };
            ssa::lower(&code).map_err(|e| e.diagnostic())?.program
        };
        let lir = x86_64::lower_mir(&mir, target)?;
        if self.reuse_loads() {
            x86_64::build_program_with_register_reuse(&lir, false, false)
        } else {
            x86_64::build_program_from_lir(&lir, false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NativeInput::*, NativeProgram, Target};

    #[test]
    fn checked_linux_export_refers_to_the_public_source() {
        let lib = Mir.linux_library().unwrap();
        let span = lib.exports()[0].span();
        assert_eq!(
            &super::scalar_library::SOURCE[span.start()..span.end()],
            "add"
        );
        for src in [
            "pub fn add(x: f64) -> f64 { return x; }",
            "pub fn add(x: f64, y: i32) -> f64 { return x; }",
            "pub fn add(x: f64, y: f64) -> i32 { return 1; }",
        ] {
            let err = Mir.compile_library(src).unwrap_err();
            assert!(err.message().contains("cerune_export_add(f64, f64) -> f64"));
        }
    }

    #[test]
    fn each_selection_preserves_origins_and_can_remove_real_loads() {
        let source = super::super::ADD_SCALAR_F64_SOURCE;
        for (plain, reuse) in [
            (Mir, MirReuse),
            (Ssa, SsaReuse),
            (SsaConstFoldV1, SsaConstFoldV1Reuse),
            (SsaCopyElimV1, SsaCopyElimV1Reuse),
            (SsaSccpV1, SsaSccpV1Reuse),
            (SsaLicmV1, SsaLicmV1Reuse),
        ] {
            for target in [Target::X86_64PcWindowsMsvc, Target::X86_64UnknownLinuxGnu] {
                check_reuse(
                    &plain.select(source, target).unwrap(),
                    &reuse.select(source, target).unwrap(),
                );
            }
            let reference = plain.linux_library().unwrap();
            let selected = reuse.linux_library().unwrap();
            let a = &reference.exports()[0];
            let b = &selected.exports()[0];
            assert_eq!(a.name(), b.name());
            assert_eq!(a.function_id(), b.function_id());
            assert_eq!(a.span(), b.span());
            check_reuse(reference.native_program(), selected.native_program());
        }
    }

    #[track_caller]
    fn check_reuse(reference: &NativeProgram, selected: &NativeProgram) {
        assert_eq!(reference.origins(), selected.origins());
        assert!(reference.reused_loads().is_none());
        assert_eq!(selected.reused_loads().unwrap().len(), 2);
        assert_ne!(
            reference.render_asm().unwrap(),
            selected.render_asm().unwrap()
        );
        assert_ne!(
            reference.assemble().unwrap().object,
            selected.assemble().unwrap().object
        );
    }
}
