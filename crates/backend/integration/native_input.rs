//! Prepare the same native instructions for assembly and object generation.
use cerune_lang::{
    codegen::x86_64::{self, NativeProgram, Target},
    compile_to_ir,
    diagnostic::Diagnostic,
    mir::{self, ssa},
};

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
    pub(super) fn select(self, source: &str, target: Target) -> Result<NativeProgram, Diagnostic> {
        use NativeInput::*;
        let hir = compile_to_ir(source)?;
        let mir = mir::lower(&hir).map_err(|e| e.diagnostic())?;
        let mir = if matches!(self, Mir | MirReuse) {
            mir
        } else {
            let ssa = ssa::construct(&mir).map_err(|e| e.diagnostic())?;
            let pass = match self {
                SsaConstFoldV1 | SsaConstFoldV1Reuse => Some(ssa::Pass::ConstFold),
                SsaCopyElimV1 | SsaCopyElimV1Reuse => Some(ssa::Pass::CopyElim),
                SsaSccpV1 | SsaSccpV1Reuse => Some(ssa::Pass::Sccp),
                SsaLicmV1 | SsaLicmV1Reuse => Some(ssa::Pass::Licm),
                Ssa | SsaReuse | Mir | MirReuse => None,
            };
            let code = if let Some(p) = pass {
                p.apply(&ssa).map_err(|e| e.diagnostic())?.into_program()
            } else {
                ssa
            };
            ssa::lower(&code).map_err(|e| e.diagnostic())?.program
        };
        let lir = x86_64::lower_mir(&mir, target)?;
        match self {
            MirReuse | SsaReuse | SsaConstFoldV1Reuse | SsaCopyElimV1Reuse | SsaSccpV1Reuse
            | SsaLicmV1Reuse => x86_64::build_program_with_register_reuse(&lir, false, false),
            Mir | Ssa | SsaConstFoldV1 | SsaCopyElimV1 | SsaSccpV1 | SsaLicmV1 => {
                x86_64::build_program_from_lir(&lir, false)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NativeInput::*, Target};

    #[test]
    fn each_selection_preserves_origins_and_can_remove_real_loads() {
        let source = super::super::ADD_SCALAR_F64_SOURCE;
        for target in [Target::X86_64PcWindowsMsvc, Target::X86_64UnknownLinuxGnu] {
            for (plain, reuse) in [
                (Mir, MirReuse),
                (Ssa, SsaReuse),
                (SsaConstFoldV1, SsaConstFoldV1Reuse),
                (SsaCopyElimV1, SsaCopyElimV1Reuse),
                (SsaSccpV1, SsaSccpV1Reuse),
                (SsaLicmV1, SsaLicmV1Reuse),
            ] {
                let reference = plain.select(source, target).unwrap();
                let selected = reuse.select(source, target).unwrap();
                assert_eq!(
                    reference.origins(),
                    selected.origins(),
                    "{target:?}/{reuse:?}"
                );
                assert!(reference.reused_loads().is_none());
                assert_eq!(
                    selected.reused_loads().unwrap().len(),
                    2,
                    "{target:?}/{reuse:?}"
                );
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
    }
}
