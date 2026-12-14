//! PathFinder order with two deliberate over-approximations: a pytest basedir
//! can win in another batch, and an external winner never cuts off candidates.
use super::{
    Finder, Location, SearchPath,
    paths::{Id, Paths},
};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

struct Spec {
    origin: Option<PathBuf>,
    sub: Vec<PathBuf>,
}
impl Spec {
    fn namespace(sub: Vec<PathBuf>) -> Self {
        Self { origin: None, sub }
    }
    fn file(path: PathBuf) -> Self {
        let mut sub = vec![];
        if path.ends_with("__init__.py")
            && let Some(parent) = path.parent()
        {
            sub.push(parent.to_owned());
        }
        Self {
            origin: Some(path),
            sub,
        }
    }
}

#[derive(Default)]
struct Found {
    specs: Vec<Spec>,
    files: Vec<Id>,
    candidates: Vec<Id>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    File,
    Dir,
    Absent,
}

#[derive(Default)]
struct Stats(HashMap<PathBuf, Kind>);
impl Stats {
    fn kind(&mut self, path: &Path) -> Kind {
        if let Some(k) = self.0.get(path) {
            return *k;
        }
        let kind = match fs::metadata(path) {
            Ok(m) if m.is_file() => Kind::File,
            Ok(m) if m.is_dir() => Kind::Dir,
            _ => Kind::Absent,
        };
        self.0.insert(path.to_owned(), kind);
        kind
    }
    fn look(&mut self, dir: &Path, last: &str, portions: &mut Vec<PathBuf>) -> Option<Spec> {
        let pkg = dir.join(last);
        let init = pkg.join("__init__.py");
        if self.kind(&init) == Kind::File {
            return Some(Spec::file(init));
        }
        let module = dir.join(format!("{last}.py"));
        if self.kind(&module) == Kind::File {
            return Some(Spec::file(module));
        }
        if self.kind(&pkg) == Kind::Dir {
            portions.push(pkg);
        }
        None
    }
    fn absent<'a>(
        &mut self,
        paths: &mut Paths,
        locations: impl Iterator<Item = &'a PathBuf>,
        last: &str,
        won: Option<&Spec>,
        out: &mut Vec<Id>,
    ) {
        let at = won
            .and_then(|s| s.origin.as_ref())
            .filter(|p| paths.inside(p))
            .and_then(|p| p.parent());
        for dir in locations {
            if at.is_some_and(|p| p == dir || p == dir.join(last)) {
                break;
            }
            if dir != paths.root() && !paths.inside(dir) {
                continue;
            }
            for path in [
                dir.join(format!("{last}.py")),
                dir.join(last).join("__init__.py"),
            ] {
                if self.kind(&path) != Kind::File
                    && let Some(id) = paths.intern(&path)
                {
                    out.push(id);
                }
            }
        }
    }
    fn top(&mut self, paths: &mut Paths, search: &SearchPath, name: &str) -> Found {
        let mut out = Found::default();
        let mut portions = vec![];
        let mut winner = None;
        for loc in &search.locations {
            match loc {
                Location::Stdlib(names) if names.contains(name) => {
                    winner = Some(Spec::namespace(vec![]))
                }
                Location::Stdlib(_) => {}
                Location::Dir { dir, basedir } => {
                    if let Some(spec) = self.look(dir, name, &mut portions) {
                        if *basedir {
                            out.specs.push(spec);
                        } else {
                            winner = Some(spec);
                        }
                    }
                }
            }
            if winner.is_some() {
                break;
            }
        }
        if winner.is_none() {
            winner = search.mapped.iter().find(|m| m.module == name).map(|m| {
                let path = if m.finder == Finder::Setuptools && self.kind(&m.path) == Kind::Dir {
                    m.path.join("__init__.py")
                } else {
                    m.path.clone()
                };
                Spec::file(path)
            });
        }
        if winner.is_none() && !portions.is_empty() {
            winner = Some(Spec::namespace(portions));
        }
        let dirs = search.locations.iter().filter_map(|l| match l {
            Location::Dir { dir, .. } => Some(dir),
            _ => None,
        });
        self.absent(paths, dirs, name, winner.as_ref(), &mut out.candidates);
        out.specs.extend(winner);
        out
    }
    fn child(&mut self, paths: &mut Paths, parent: &Found, last: &str) -> Found {
        let mut out = Found::default();
        for spec in &parent.specs {
            let mut portions = vec![];
            let winner = spec
                .sub
                .iter()
                .find_map(|dir| self.look(dir, last, &mut portions))
                .or_else(|| (!portions.is_empty()).then_some(Spec::namespace(portions)));
            self.absent(
                paths,
                spec.sub.iter(),
                last,
                winner.as_ref(),
                &mut out.candidates,
            );
            out.specs.extend(winner);
        }
        out
    }
}

#[derive(Default)]
pub(super) struct Resolver {
    stats: Stats,
    specs: HashMap<String, Found>,
}

impl Resolver {
    pub fn is_file(&mut self, path: &Path) -> bool {
        self.stats.kind(path) == Kind::File
    }

    /// Add each prefix once, including the candidates of the first miss.
    /// A from-import member lookup shares the already cached parent chain.
    pub fn resolve(
        &mut self,
        paths: &mut Paths,
        search: &SearchPath,
        name: &str,
        files: &mut HashSet<Id>,
        candidates: &mut HashSet<Id>,
    ) -> bool {
        if name.contains('/') {
            return false;
        }
        for end in name.match_indices('.').map(|(i, _)| i).chain([name.len()]) {
            let prefix = &name[..end];
            if !self.specs.contains_key(prefix) {
                let mut found = if let Some((parent, last)) = prefix.rsplit_once('.') {
                    self.stats.child(paths, &self.specs[parent], last)
                } else {
                    self.stats.top(paths, search, prefix)
                };
                found.files.extend(
                    found
                        .specs
                        .iter()
                        .filter_map(|s| paths.intern(s.origin.as_ref()?)),
                );
                self.specs.insert(prefix.into(), found);
            }
            let found = &self.specs[prefix];
            candidates.extend(&found.candidates);
            if found.specs.is_empty() {
                return false;
            }
            files.extend(&found.files);
        }
        true
    }
}
