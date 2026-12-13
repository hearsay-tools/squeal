//! Event business logic is installed by the assembly row, not the registry.
use super::{Live, Result};
use crate::socket::Refusal;
use squeal_hooks::{Hook, Reply};

pub(in crate::service) fn drive(_ctx: &mut Live<'_>, _hook: &Hook) -> Result<Reply> {
    Err(Refusal::Unavailable)
}
