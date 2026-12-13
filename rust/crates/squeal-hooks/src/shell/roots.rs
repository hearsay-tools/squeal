use super::{Input, JsString};

/// Canonical, validated scratch location. A path from stdin alone is never authority.
#[derive(Clone)]
pub struct Location {
    pub root: String,
    pub common_dir: String,
}

/// Injected scratch namespace. Revalidate saved locations on read. Forgetting the parent
/// also clears its children. The key of a child is session + NUL + agent.
pub trait Roots {
    fn locate(&mut self, cwd: &JsString) -> Option<Location>;
    fn get(&mut self, key: &JsString) -> Option<Location>;
    fn set(&mut self, key: &JsString, at: &Location);
    fn forget(&mut self, key: &JsString);
}

pub(super) fn resolve(
    roots: &mut impl Roots,
    input: &Input,
    cwd: &JsString,
    start: bool,
) -> Option<Location> {
    if input.agent.is_some() {
        let key = input.root_key();
        if start {
            if let Some(own) = roots.locate(cwd) {
                roots.set(&key, &own);
                return Some(own);
            }
        } else if let Some(own) = roots.get(&key) {
            return Some(own);
        }
    }
    let restart = start
        && input.agent.is_none()
        && input
            .source
            .as_ref()
            .is_none_or(|s| s == "startup" || s == "resume");
    if !restart && let Some(kept) = roots.get(&input.session) {
        return Some(kept);
    }
    let located = roots.locate(cwd);
    if let Some(at) = &located {
        roots.set(&input.session, at);
    } else if restart {
        roots.forget(&input.session);
    }
    located
}
