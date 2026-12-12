//! `readPolicy(root)` as one status read uses it: each worktree root's policy loaded once, with
//! its facts (`PolicyFacts`, row 032-15), and the plain policy inputs the section crates take.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use squeal_json::{JsString, Value};
use squeal_policy::{ConfigFile, LoadedPolicy, load_policy, read_config};
use squeal_sections::inputs::{CodePolicy, RuntimeFileRule, RuntimePolicy};
use squeal_states::{PolicyFacts, PolicyView};

/// One root's policy: the settled file and its facts, or the facts' error (a slow glob that does
/// not compile, where TypeScript throws).
pub struct RootPolicy {
    pub loaded: LoadedPolicy,
    facts: OnceCell<Result<Rc<PolicyFacts>, JsString>>,
}

/// One read owns the policies of all roots it visits. A section can keep a handle to the
/// current root while a live slow-slot holder adds another root to the map.
#[derive(Default)]
pub struct Policies {
    roots: RefCell<HashMap<PathBuf, Rc<RootPolicy>>>,
    /// The first facts error a section met: TypeScript threw there, so the read gives no snapshot.
    failed: OnceCell<JsString>,
}

impl Policies {
    /// The policy at `root`, read now if this read has not read it yet.
    pub fn of(&self, root: impl AsRef<Path>) -> Rc<RootPolicy> {
        let root = root.as_ref();
        if let Some(policy) = self.roots.borrow().get(root) {
            return Rc::clone(policy);
        }
        let policy = Rc::new(RootPolicy {
            loaded: load_policy(root),
            facts: OnceCell::new(),
        });
        self.roots
            .borrow_mut()
            .insert(root.to_owned(), Rc::clone(&policy));
        policy
    }

    /// The facts at `root`, as `Inputs::policy` asks for them; a facts error is recorded and the
    /// root reads as none (the read is then refused, [`Policies::failed`]).
    pub fn view(&self, root: &str) -> Option<Rc<dyn PolicyView>> {
        let policy = self.of(root);
        // An unavailable status needs only the settled policy, not Vitest detection.
        match policy
            .facts
            .get_or_init(|| PolicyFacts::of(Path::new(root), &policy.loaded).map(Rc::new))
        {
            Ok(facts) => Some(facts.clone()),
            Err(error) => {
                self.failed.get_or_init(|| error.clone());
                None
            }
        }
    }

    /// The facts error a section met, if any.
    pub fn failed(&self) -> Option<JsString> {
        self.failed.get().cloned()
    }
}

impl RootPolicy {
    /// The settled policy's value at `path`, `Null` when absent.
    pub fn at(&self, path: &[&str]) -> &Value {
        let mut value = self.loaded.policy.get(path[0]).unwrap_or(&Value::Null);
        for key in &path[1..] {
            value = value.get(key).unwrap_or(&Value::Null);
        }
        value
    }

    fn flag(&self, path: &[&str]) -> bool {
        self.at(path).as_bool() == Some(true)
    }

    fn strings(&self, path: &[&str]) -> Vec<JsString> {
        let items = self.at(path).as_array().map(Vec::as_slice).unwrap_or(&[]);
        items.iter().filter_map(Value::as_js_str).cloned().collect()
    }

    /// `policy.lint.enabled`.
    pub fn lint_enabled(&self) -> bool {
        self.flag(&["lint", "enabled"])
    }

    /// `policy.baseline.onStart === "lookup-only"`.
    pub fn lookup_only(&self) -> bool {
        self.at(&["baseline", "onStart"]).as_str() == Some("lookup-only")
    }

    /// `policy.shared.ref`: `None` for `null`.
    pub fn shared_ref(&self) -> Option<&Value> {
        Some(self.at(&["shared", "ref"])).filter(|v| !v.is_null())
    }

    /// The keys `runtimeFilesStatus` reads.
    pub fn runtime(&self) -> RuntimePolicy {
        let rules = self.at(&["runtimeFiles"]).as_array().map(Vec::as_slice);
        let text = |v: Option<&Value>| v.and_then(Value::as_js_str).cloned().unwrap_or_default();
        let list = |v: Option<&Value>| -> Vec<JsString> {
            let items = v
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            items.iter().filter_map(Value::as_js_str).cloned().collect()
        };
        let rules = rules
            .unwrap_or(&[])
            .iter()
            .map(|rule| RuntimeFileRule {
                project: text(rule.get("project")),
                tests: list(rule.get("tests")),
                paths: list(rule.get("paths")),
                created_by_run: rule.get("createdByRun").and_then(Value::as_bool) == Some(true),
            })
            .collect();
        RuntimePolicy {
            rules,
            inputs: self.at(&["inputs"]).clone(),
        }
    }

    /// The keys the `code` block reads, and what `<root>/squeal.config.json` itself sets
    /// (`setWithoutCoverage` parses the file, not the policy).
    pub fn code(&self, root: &Path) -> CodePolicy {
        let mut not_read = self.strings(&["vitest", "exclude"]);
        not_read.extend(self.strings(&["vitest", "excludeProjects"]));
        let file = match read_config(root) {
            ConfigFile::Object(object) => Value::Object(object),
            _ => Value::Null,
        };
        let file_sets = |section: &str, key: &str| {
            file.get(section)
                .and_then(|s| s.get(key))
                .and_then(Value::as_bool)
                == Some(true)
        };
        CodePolicy {
            complexity_enabled: self.flag(&["complexity", "enabled"]),
            threshold: self.at(&["complexity", "threshold"]).clone(),
            coverage_enabled: self.flag(&["coverage", "enabled"]),
            crap_enabled: self.flag(&["crap", "enabled"]),
            coverage_untested: self.flag(&["coverage", "untested"]),
            crap_threshold: self.at(&["crap", "threshold"]).clone(),
            not_read,
            file_sets_crap: file_sets("crap", "enabled"),
            file_sets_untested: file_sets("coverage", "untested"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_and_peer_policies_die_with_the_read() {
        let (roots, views) = {
            let policies = Policies::default();
            // slowSlotOf holds the current view across a live peer lookup.
            let current = policies.view("current").unwrap();
            let peer = policies.view("peer").unwrap();
            assert!(!Rc::ptr_eq(&current, &peer));
            let roots = [("current", &current), ("peer", &peer)].map(|(root, view)| {
                let entry = policies.of(root);
                assert!(Rc::ptr_eq(&entry, &policies.of(root)));
                assert!(Rc::ptr_eq(view, &policies.view(root).unwrap()));
                Rc::downgrade(&entry)
            });
            assert!(policies.failed().is_none());
            (roots, [Rc::downgrade(&current), Rc::downgrade(&peer)])
        };
        assert!(roots.iter().all(|root| root.upgrade().is_none()));
        assert!(views.iter().all(|view| view.upgrade().is_none()));
    }

    #[test]
    fn first_requested_facts_error_wins_and_both_roots_drop() {
        let roots = {
            let policies = Policies::default();
            let roots = ["current", "peer"].map(|root| {
                let entry = policies.of(root);
                // The loader normally filters out every glob that would fail to compile.
                entry.facts.set(Err(root.into())).unwrap();
                Rc::downgrade(&entry)
            });
            assert!(policies.failed().is_none());
            assert!(policies.view("peer").is_none());
            assert!(policies.view("current").is_none());
            assert_eq!(policies.failed().unwrap(), "peer");
            roots
        };
        assert!(roots.iter().all(|root| root.upgrade().is_none()));
    }
}
