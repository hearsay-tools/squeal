use super::*;

pub(super) fn run(_ctx: &mut Live<'_>, _step: Step<'_>) -> Result<Reply> {
    Err(Refusal::Unavailable)
}
