use super::*;
use std::{cell::Cell, rc::Rc};

/// Every package is opaque once a closure visited it, as in a real install.
#[derive(Clone, Default)]
struct Fake {
    visited: Ids,
    closures: Rc<Cell<usize>>,
}
impl Graph for Fake {
    fn fresh(&self) -> Box<dyn Graph + '_> {
        Box::new(self.clone())
    }

    fn identities(&mut self, imports: &[PackageImport]) -> Ids {
        let mut found = Ids::new();
        for entry in imports {
            let id = JsString::from(format!("{}/{:?}", entry.from, entry.name));
            if !entry.manifest {
                self.closures.set(self.closures.get() + 1);
                self.visited.insert(id.clone());
            }
            found.insert(id);
        }
        found
    }
    fn opaque(&mut self, identity: &JsString) -> bool {
        let text = identity.as_str().unwrap();
        text.contains("odd") && self.visited.contains(identity)
    }
}
fn keys(closures: &Rc<Cell<usize>>) -> DependencyKeys<'static> {
    DependencyKeys {
        installed: "all".into(),
        environment: "env".into(),
        graph: Some(Box::new(Fake {
            closures: closures.clone(),
            ..Default::default()
        })),
        shared: Ids::new(),
        runner_starts: Ids::new(),
        known: HashMap::new(),
        places: BTreeMap::new(),
    }
}
fn loads(from: &str, names: &[&str], manifest: bool) -> RunnerPackages {
    let imports = names.iter().map(|&name| PackageImport {
        from: from.into(),
        name: name.into(),
        manifest,
    });
    RunnerPackages {
        imports: imports.collect(),
        ..Default::default()
    }
}

#[test]
fn files_with_the_same_packages_are_looked_up_once() {
    let closures = Rc::default();
    let mut keys = keys(&closures);
    let (one, two) = (loads("a", &["p", "q"], false), loads("b", &["p"], false));
    let (first, second) = (keys.of(Some(&one)), keys.of(Some(&two)));
    assert_ne!(first, second);
    let asked = closures.get();
    for _ in 0..2000 {
        assert_eq!(keys.of(Some(&one)), first);
        assert_eq!(keys.of(Some(&two)), second);
    }
    assert_eq!(closures.get(), asked);
}

/// Each answer is the one of a graph that was asked every question in order.
#[test]
fn a_kept_segment_is_the_one_that_a_look_up_would_give() {
    let odd = loads("a", &["odd"], false);
    let mut mixed = loads("a", &["p"], false);
    mixed.imports.extend(loads("a", &["odd"], true).imports);
    let mut unnamed = loads("a", &["p"], false);
    unnamed.builtins.push("module".into());
    let files = [
        Some(mixed),
        Some(loads("a", &["p"], false)),
        Some(loads("a", &["odd"], true)),
        Some(odd),
        Some(loads("a", &["odd"], true)),
        Some(unnamed),
        Some(loads("a", &["p", "odd"], false)),
        Some(loads("b", &["p"], false)),
        None,
    ];
    let closures = Rc::default();
    let (mut kept, mut plain) = (keys(&closures), keys(&closures));
    let mut answers = vec![];
    for turn in 0..3 {
        for file in &files {
            plain.known.clear();
            let expected = plain.of(file.as_ref());
            assert_eq!(kept.of(file.as_ref()), expected, "{turn} {file:?}");
            answers.push(expected);
        }
    }
    // The read of a manifest alone changed its answer in between.
    assert_ne!(answers[2], answers[4]);
}

#[test]
fn a_runtime_lookup_cannot_make_another_projects_manifest_opaque() {
    let deps = InstalledDependencies {
        fingerprint: "all".into(),
        patches: "none".into(),
        note: None,
        places: BTreeMap::new(),
        graph: Some(Box::<Fake>::default()),
    };
    let manifest = loads("a", &["odd"], true);
    let before = deps.project_keys(&manifest).environment;
    assert_ne!(before, "all");
    let runtime = loads("a", &["odd"], false);
    assert_eq!(deps.project_keys(&runtime).environment, "all");
    assert_eq!(deps.project_keys(&manifest).environment, before);
}
