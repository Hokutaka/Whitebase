//! WAT and Linux libraries publish the same declaration. Source spans index this text.
pub(super) const NAME: &str = "add";
pub(super) const SOURCE: &str = concat!("pub ", include_str!("add_scalar_f64.ceru"));
