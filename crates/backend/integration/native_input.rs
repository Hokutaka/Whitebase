//! Prepare the same MIR input for assembly and object generation.
use cerune_lang::{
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
}

impl NativeInput {
    pub(super) fn lower(self, source: &str) -> Result<mir::Program, Diagnostic> {
        let hir = compile_to_ir(source)?;
        let mir = mir::lower(&hir).map_err(|e| e.diagnostic())?;
        if matches!(self, Self::Mir) {
            return Ok(mir);
        }
        let ssa = ssa::construct(&mir).map_err(|e| e.diagnostic())?;
        let pass = match self {
            Self::SsaConstFoldV1 => Some(ssa::Pass::ConstFold),
            Self::SsaCopyElimV1 => Some(ssa::Pass::CopyElim),
            Self::SsaSccpV1 => Some(ssa::Pass::Sccp),
            Self::Mir | Self::Ssa => None,
        };
        let code = if let Some(p) = pass {
            p.apply(&ssa).map_err(|e| e.diagnostic())?.into_program()
        } else {
            ssa
        };
        Ok(ssa::lower(&code).map_err(|e| e.diagnostic())?.program)
    }
}
