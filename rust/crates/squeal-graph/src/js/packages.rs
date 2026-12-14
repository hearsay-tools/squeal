use super::{PackageImport, RunnerPackages};
use squeal_json::JsString;
use squeal_keys::js::sort_utf16;
use std::collections::HashSet;

pub(super) fn package(from: &str, name: &str) -> Option<PackageImport> {
    if name.is_empty() || name.starts_with(['.', '/', '\\', '\0', '#']) || name.contains(':') {
        return None;
    }
    let mut parts = name.split('/');
    let first = parts.next()?;
    let mut end = first.len();
    if first.starts_with('@')
        && first.len() > 1
        && let Some(part) = parts.next().filter(|s| !s.is_empty())
    {
        end += 1 + part.len();
    }
    Some(PackageImport {
        from: from.into(),
        name: name[..end].into(),
        manifest: &name[end..] == "/package.json",
    })
}

pub(super) fn installed_package(path: &str) -> Option<PackageImport> {
    let (parent, rest) = path.rsplit_once("node_modules/")?;
    let from = if parent.is_empty() {
        ""
    } else {
        parent.strip_suffix('/')?
    };
    let entry = package(from, rest)?;
    let name = entry.name.as_str()?;
    if name.starts_with('@') && !name.contains('/') {
        return None;
    }
    Some(entry)
}

/// First occurrence wins, in sorted module / source specifier order.
#[derive(Default)]
pub(super) struct PackageSet {
    seen: HashSet<(String, JsString, bool)>,
    entries: Vec<PackageImport>,
    builtins: HashSet<String>,
}

impl PackageSet {
    pub fn add(&mut self, imports: &[PackageImport], builtins: &[String]) {
        for entry in imports {
            if self
                .seen
                .insert((entry.from.clone(), entry.name.clone(), entry.manifest))
            {
                self.entries.push(entry.clone());
            }
        }
        self.builtins.extend(builtins.iter().cloned());
    }
    pub fn finish(mut self, runner: Vec<PackageImport>) -> RunnerPackages {
        self.add(&runner, &[]);
        let mut builtins: Vec<_> = self.builtins.into_iter().collect();
        sort_utf16(&mut builtins);
        RunnerPackages {
            imports: self.entries,
            builtins,
            runner,
        }
    }
}
