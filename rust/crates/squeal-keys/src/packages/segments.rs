use super::{InstalledDependencies, linked::Place};
use crate::digest::sha256_text;
use squeal_json::{JsString, array, to_string};
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PackageImport {
    /// Directory of the importing file, relative to the worktree.
    pub from: String,
    /// An import specifier can contain unpaired UTF-16 code units.
    pub name: JsString,
    pub manifest: bool,
}

#[derive(Clone, Default, Debug)]
pub struct RunnerPackages {
    pub imports: Vec<PackageImport>,
    pub builtins: Vec<String>,
    pub runner: Vec<PackageImport>,
}

impl RunnerPackages {
    fn opaque(&self) -> bool {
        self.builtins.iter().any(|name| {
            matches!(
                name.as_str(),
                "child_process" | "cluster" | "module" | "worker_threads"
            )
        })
    }
}

// JsString orders identities by UTF-16 code unit, including npm JSON escapes.
pub(super) type Ids = BTreeSet<JsString>;

pub(super) fn absent(from: &str, name: &JsString) -> JsString {
    let mut marker = JsString::from(format!("absent:{from}>"));
    marker.push_js(name);
    marker
}

pub(super) trait Graph {
    fn fresh(&self) -> Box<dyn Graph + '_>;
    fn identities(&mut self, imports: &[PackageImport]) -> Ids;
    fn opaque(&mut self, identity: &JsString) -> bool;

    fn started(&mut self, entry: &PackageImport) -> JsString {
        let mut start = JsString::new();
        for (i, id) in self
            .identities(&[PackageImport {
                manifest: true,
                ..entry.clone()
            }])
            .iter()
            .enumerate()
        {
            if i != 0 {
                start.push_str(",");
            }
            start.push_js(id);
        }
        start
    }
}

/// An environment's installed input and the segment reader for all its files.
pub struct DependencyKeys<'a> {
    pub installed: String,
    pub environment: String,
    graph: Option<Box<dyn Graph + 'a>>,
    shared: Ids,
    runner_starts: Ids,
    /// The segment of each list of imports that was asked for: most tests of a
    /// project load the same packages (032-600).
    known: HashMap<Vec<PackageImport>, String>,
    places: BTreeMap<String, Place>,
}

impl<'a> InstalledDependencies<'a> {
    /// For another project at the same root in this observation. Clone the
    /// pristine graph, never a project's mutable scans or visited identities.
    pub fn project_keys(&self, environment: &RunnerPackages) -> DependencyKeys<'_> {
        let graph = self.graph.as_ref().filter(|_| !environment.opaque());
        let project = InstalledDependencies {
            fingerprint: self.fingerprint.clone(),
            patches: self.patches.clone(),
            note: self.note.clone(),
            places: self.places.clone(),
            graph: graph.map(|g| g.fresh()),
        };
        project.dependency_keys(Some(environment))
    }

    /// Scope only when the environment's non-runner packages are transparent.
    pub fn dependency_keys(self, environment: Option<&RunnerPackages>) -> DependencyKeys<'a> {
        let mut keys = DependencyKeys {
            environment: self.fingerprint.clone(),
            installed: self.fingerprint,
            graph: None,
            shared: Ids::new(),
            runner_starts: Ids::new(),
            known: HashMap::new(),
            places: self.places,
        };
        let (Some(mut graph), Some(env)) = (self.graph, environment.filter(|e| !e.opaque())) else {
            return keys;
        };
        let shared = graph.identities(&env.imports);
        let runner = graph.identities(&env.runner);
        if shared.difference(&runner).any(|id| graph.opaque(id)) {
            return keys;
        }
        keys.runner_starts = env
            .runner
            .iter()
            .map(|entry| graph.started(entry))
            .collect();
        keys.environment = sha256_text(&to_string(&array![
            "squeal-installed-scoped/1",
            shared.iter().collect::<Vec<_>>(),
            self.patches
        ]));
        keys.shared = shared;
        keys.graph = Some(graph);
        keys
    }
}

impl DependencyKeys<'_> {
    pub fn of(&mut self, packages: Option<&RunnerPackages>) -> String {
        let Some(graph) = &mut self.graph else {
            return String::new();
        };
        let Some(packages) = packages.filter(|p| !p.opaque()) else {
            return format!("whole:{}", self.installed);
        };
        // What a read of a manifest alone gives depends on the packages that were
        // looked up before it. Any other answer stands as long as this install.
        let lasting = !packages.imports.iter().any(|entry| entry.manifest);
        if lasting && let Some(segment) = self.known.get(&packages.imports) {
            return segment.clone();
        }
        let segment = Self::look_up(
            graph.as_mut(),
            &packages.imports,
            (&self.shared, &self.runner_starts),
            &self.installed,
        );
        if lasting {
            self.known.insert(packages.imports.clone(), segment.clone());
        }
        segment
    }

    /// Whether `file`, by its real path without the leading slash, is in a
    /// package that is a link out of the worktree, and an edit there changes the
    /// key. Ask after [`Self::of`] for the same packages, which gave `segment`:
    /// then no lookup is new, and later segments stay as they were.
    pub fn follows(
        &mut self,
        packages: Option<&RunnerPackages>,
        segment: &str,
        file: &str,
    ) -> bool {
        if !self.places.values().any(|place| place.holds(file)) {
            return false;
        }
        let whole = segment.is_empty() || segment.starts_with("whole:");
        let (Some(graph), Some(packages), false) = (&mut self.graph, packages, whole) else {
            return true; // the key has the whole install
        };
        graph.identities(&packages.imports).iter().any(|id| {
            let marked = id.as_str().and_then(|id| id.strip_prefix("workspace:"));
            let name = marked.and_then(|id| id.rsplit_once('#')).map(|id| id.0);
            // pnpm's own names begin so, npm's do not.
            name.is_some_and(|name| {
                let pnpm = format!("workspace:{name}");
                let place = self.places.get(name).or_else(|| self.places.get(&pnpm));
                place.is_some_and(|place| place.holds(file))
            })
        })
    }

    fn look_up(
        graph: &mut dyn Graph,
        imports: &[PackageImport],
        (shared, runner_starts): (&Ids, &Ids),
        installed: &str,
    ) -> String {
        // Exempt only imports starting at the runner itself. A direct import
        // of an opaque transitive dependency still needs the whole install.
        let own: Vec<_> = imports
            .iter()
            .filter(|entry| !runner_starts.contains(&graph.started(entry)))
            .cloned()
            .collect();
        if graph.identities(&own).iter().any(|id| graph.opaque(id)) {
            return format!("whole:{}", installed);
        }
        let all = graph.identities(imports);
        let extra: Vec<_> = all.difference(shared).collect();
        sha256_text(&to_string(&array!["squeal-packages/1", extra]))
    }
}

#[cfg(test)]
mod tests;
