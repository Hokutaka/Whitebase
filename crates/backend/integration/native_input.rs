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
}

impl NativeInput {
    pub(super) fn lower(self, source: &str) -> Result<mir::Program, Diagnostic> {
        let hir = compile_to_ir(source)?;
        let mir = mir::lower(&hir).map_err(|e| e.diagnostic())?;
        if matches!(self, Self::Mir) {
            return Ok(mir);
        }
        let ssa = ssa::construct(&mir).map_err(|e| e.diagnostic())?;
        let code = if matches!(self, Self::SsaConstFoldV1) {
            ssa::fold::fold(&ssa).map_err(|e| e.diagnostic())?.program
        } else {
            ssa
        };
        Ok(ssa::lower(&code).map_err(|e| e.diagnostic())?.program)
    }
}
