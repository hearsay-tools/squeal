use super::{Entry, JsString, input::Parsed};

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
    /// A departing child may retire an existing consumer, never initialize a store.
    /// Injected roots without a create path use the ordinary lookup.
    fn locate_existing(&mut self, cwd: &JsString) -> Option<Location> {
        self.locate(cwd)
    }
    fn get(&mut self, key: &JsString) -> Option<Location>;
    fn set(&mut self, key: &JsString, at: &Location);
    fn forget(&mut self, key: &JsString);
}

pub(super) fn resolve(roots: &mut impl Roots, parsed: &Parsed, entry: Entry) -> Option<Location> {
    let start = matches!(entry, Entry::Start | Entry::ChildStart);
    let input = &parsed.input;
    if input.agent.is_some() {
        let key = input.root_key();
        if start {
            if let Some(own) = roots.locate(&parsed.cwd) {
                roots.set(&key, &own);
                return Some(own);
            }
        } else if let Some(own) = roots.get(&key) {
            return Some(own);
        }
    }
    let restart = start
        && input.agent.is_none()
        && parsed
            .source
            .as_ref()
            .is_none_or(|s| s == "startup" || s == "resume");
    if !restart && let Some(kept) = roots.get(&input.session) {
        return Some(kept);
    }
    let located = if input.agent.is_some() && matches!(entry, Entry::Stop | Entry::ChildStop) {
        roots.locate_existing(&parsed.cwd)
    } else {
        roots.locate(&parsed.cwd)
    };
    if let Some(at) = &located {
        roots.set(&input.session, at);
    } else if restart {
        roots.forget(&input.session);
    }
    located
}
