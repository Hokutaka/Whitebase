//! Reopen the same scalar function through every Cerune image executor.
use cerune_lang::{
    embedding::{HostType, IrRoute, ResolvedFunction},
    ir::{Program, image},
    source::SourceFile,
};
use std::error::Error;
use whitebase_core::BackendKind::{self, *};

/// Both examples call a two-argument function whose inputs and result share a type.
pub fn binary(
    program: &Program,
    source: &SourceFile,
    name: &str,
    ty: HostType,
) -> Result<Vec<(BackendKind, ResolvedFunction)>, Box<dyn Error>> {
    let depth = std::num::NonZeroU32::MIN;
    let hir = image::load_ir(image::save_ir(program, source, depth)?.as_slice())?;
    let vm = image::load_vm(image::save_vm(program, source, depth)?.as_slice())?;
    let mut saved = vec![(
        CeruneVm,
        vm.resolve_function(name)
            .map_err(|err| format!("VM image: {err:?}"))?,
    )];
    for (backend, route) in [
        (CeruneHir, IrRoute::Hir),
        (CeruneMir, IrRoute::Mir),
        (CeruneSsa, IrRoute::Ssa),
        (CeruneSsaConstFoldV1, IrRoute::SsaConstFoldV1),
        (CeruneSsaCopyElimV1, IrRoute::SsaCopyElimV1),
        (CeruneSsaSccpV1, IrRoute::SsaSccpV1),
        (CeruneSsaLicmV1, IrRoute::SsaLicmV1),
    ] {
        let f = hir
            .resolve_function(name, route)
            .map_err(|err| format!("{route:?} from IR image: {err:?}"))?;
        saved.push((backend, f));
    }
    for (route, function) in &saved {
        if function.parameter_types() != [ty; 2]
            || function.return_type() != Some(ty)
            || function.call_depth_limit() != Some(depth)
        {
            return Err(format!(
                "{} image changed {name}({ty:?}, {ty:?}) -> {ty:?} or depth 1",
                route.display_name()
            )
            .into());
        }
    }
    Ok(saved)
}
