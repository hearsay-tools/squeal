//! D40. `ci export` shares selection's proof, even when the previous push's
//! commit is gone. Export itself owns environment and job/manifest filtering.
use super::{
    compare::{Tree, trigger},
    git, items,
    keep::{Prover, reads, runner_files},
    load::Context,
    strings, text,
};
use squeal_json::{Object, Value, object, to_string};
use squeal_keys::{environment::KEY_FORMAT_VERSION, js::sorted_unique};
use std::{collections::HashSet, path::Path};

/// One snapshot for every --carry comparison and the resulting carryState.
pub(crate) struct CarryTree(Tree);
type Candidates = (Value, HashSet<(String, String)>);
impl CarryTree {
    pub(crate) fn head(root: &Path, expected: Option<&str>) -> Result<Self, String> {
        let id = git::commit(root, "HEAD").ok_or("HEAD names no commit")?;
        if expected != Some(&id) {
            return Err("HEAD moved during the export".into());
        }
        let mut tree = git::tree(root, id)?;
        if tree.trees.get("./").is_none_or(String::is_empty) {
            return Err(format!("cannot read the tree of {}", tree.commit));
        }
        tree.config.prefix = "refs/squeal".to_owned();
        Ok(Self(tree))
    }

    pub(crate) fn candidates(
        &self,
        root: &Path,
        cwd: &Path,
        spec: &str,
    ) -> Result<Candidates, String> {
        let tree = &self.0;
        tree.config.inputs.as_ref().map_err(Clone::clone)?;
        let rules = tree.config.rules.as_deref().ok_or("invalid inputs")?;
        let mut warnings = String::new();
        let mut ctx = Context {
            root,
            tree,
            base: None,
            line: &[],
            err: &mut warnings,
            fallback: &mut vec![],
        };
        let export = ctx.given(cwd, spec);
        let (Some(b), Some(c)) = (export.bundle, export.comparison) else {
            return Err(export
                .summary
                .get("ignored")
                .and_then(Value::as_str)
                .unwrap_or(&warnings)
                .into());
        };
        let key = &b["header"]["keyFormat"];
        if *key != KEY_FORMAT_VERSION {
            return Err(format!(
                "key format {}; this Squeal keys with {KEY_FORMAT_VERSION}",
                to_string(key)
            ));
        }
        if let Some(why) = c.blocked {
            return Err(why);
        }
        let prover = Prover::new(&b, &c, rules);
        let mut kept = HashSet::new();
        for file in items(&b["testFiles"]) {
            let (p, path) = (text(&file["project"]), text(&file["path"]));
            if prover.not_kept(p, path).is_none() {
                kept.insert((p.to_owned(), path.to_owned()));
            }
        }
        Ok((b, kept))
    }

    pub(crate) fn state(self, bundle: &Value) -> Result<Value, String> {
        let tree = self.0;
        let inputs = tree.config.inputs?;
        let referenced = items(&bundle["testFiles"])
            .iter()
            .flat_map(|f| std::iter::once(text(&f["path"])).chain(reads(f)))
            .chain(items(&bundle["environments"]).iter().flat_map(runner_files))
            .chain(
                items(&bundle["observedStartup"])
                    .iter()
                    .flat_map(|s| strings(&s["paths"])),
            );
        let mut paths = tree.paths;
        let mut listings = vec!["./"];
        for path in referenced {
            if !path.ends_with('/') {
                if !tree.files.contains_key(path) {
                    paths.push(path.to_owned());
                }
            } else if tree.trees.contains_key(path) {
                listings.push(path);
            }
        }
        let mut blobs = Object::new();
        let mut triggers = Object::new();
        for path in sorted_unique(paths) {
            let oid = tree.files.get(&path);
            if trigger(&path)
                && let Some(id) = oid
            {
                triggers.insert(&path, id);
            }
            blobs.insert(path, oid);
        }
        let mut trees = Object::new();
        for path in sorted_unique(listings) {
            trees.insert(&path, tree.trees.get(&path));
        }
        Ok(
            object! {"blobs"=>blobs,"trees"=>trees,"triggers"=>triggers,"configHash"=>tree.config.hash,"policyInputs"=>inputs},
        )
    }
}
