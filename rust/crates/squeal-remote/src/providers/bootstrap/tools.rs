use crate::{provider::SshTarget, ssh::SshResult};
pub const MISSING_EXIT: i32 = 4;
pub fn missing_tool(target: &SshTarget, result: &SshResult) -> Option<String> {
    if result.code != Some(MISSING_EXIT) {
        return None;
    }
    let stderr = result.stderr.to_string_lossy();
    let tool = stderr
        .split_once("squeal-missing ")?
        .1
        .split_whitespace()
        .next()?;
    Some(format!(
        "{} has no {tool}: the SSH bootstrap needs it before remote.setup runs; add it to the machine's image or template",
        target.destination
    ))
}
