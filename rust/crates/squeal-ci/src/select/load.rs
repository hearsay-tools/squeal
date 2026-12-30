//! Explicit files are caller-supplied evidence. Results refs must additionally
//! prove their name, base ancestry and provenance (018 D14).
use super::{
    add_unique,
    compare::{Comparison, Tree},
    git::{bytes, commit, config_at, git},
    items, say, text,
    transport::{NAME, carry, sha},
};
use crate::{codec::read_bundle, versions};
use squeal_json::{Object, Value, quote};
use squeal_store::layout::normalize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

pub(super) struct Export {
    pub summary: Object,
    pub bundle: Option<Value>,
    pub comparison: Option<Comparison>,
}
fn summary(source: &str, b: &Value, distance: Option<usize>) -> Object {
    let h = &b["header"];
    let mut out = Object::new();
    out.insert("commit", h["commit"].clone());
    out.insert("source", source);
    out.insert("squealVersion", h["squealVersion"].clone());
    out.insert("keyFormat", h["keyFormat"].clone());
    out.insert("distance", distance.map(|n| n as i64));
    out
}
fn ignored(source: &str, why: &str, b: &Value) -> Export {
    let mut summary = summary(source, b, None);
    summary.insert("ignored", why);
    Export {
        summary,
        bundle: None,
        comparison: None,
    }
}

pub(super) struct Context<'a> {
    pub root: &'a Path,
    pub tree: &'a Tree,
    pub base: Option<&'a str>,
    pub line: &'a [String],
    pub err: &'a mut String,
    pub fallback: &'a mut Vec<String>,
}
impl Context<'_> {
    fn remote(&self) -> Option<String> {
        let remotes = git(self.root, &["remote"]).ok()?;
        let mut names = remotes.lines().filter(|s| !s.is_empty());
        if names.clone().any(|s| s == "origin") {
            Some("origin".into())
        } else {
            names.next().map(String::from)
        }
    }
    pub fn discover(&mut self) -> Option<Export> {
        let prefix = format!("{}/", self.tree.config.prefix);
        let listed = git(
            self.root,
            &["for-each-ref", "--format=%(refname)", "--", &prefix],
        )
        .unwrap_or_default();
        let local: HashSet<_> = listed
            .lines()
            .filter_map(|s| s.strip_prefix(&prefix))
            .collect();
        let remote = self.remote();
        let mut refs = HashMap::new();
        if let Some(name) = &remote {
            match bytes(
                self.root,
                &["ls-remote", "--", name, &format!("{prefix}*")],
                30,
                true,
            ) {
                Ok(out) => {
                    for line in String::from_utf8_lossy(&out).lines() {
                        if let Some((oid, r)) = line.split_once('\t')
                            && let Some(id) = r.strip_prefix(&prefix)
                            && sha(id)
                            && sha(oid)
                        {
                            refs.insert(id.to_owned(), oid.to_owned());
                        }
                    }
                }
                Err(why) => say(
                    self.err,
                    &format!("cannot list {prefix}* on {name} ({why})"),
                ),
            }
        }
        let found = self
            .line
            .iter()
            .find(|c| local.contains(c.as_str()) || refs.contains_key(*c))?;
        self.load_ref(
            &format!("{prefix}{found}"),
            remote.as_deref(),
            refs.remove(found),
        )
        .into()
    }
    pub fn given(&mut self, cwd: &Path, spec: &str) -> Export {
        let file = normalize(&cwd.join(spec));
        if file.is_file() {
            let bundle = fs::read(&file)
                .map_err(|e| {
                    format!(
                        "cannot read it ({})",
                        squeal_policy::node_error(&e, "open", &file)
                    )
                })
                .and_then(|b| read_bundle(&b));
            return match bundle {
                Ok(b) => self.compared(spec, b),
                Err(e) => ignored(spec, &e, &Value::Null),
            };
        }
        if spec.starts_with('-') {
            return ignored(spec, "neither a file nor a ref", &Value::Null);
        }
        let name = if sha(spec) {
            format!("{}/{spec}", self.tree.config.prefix)
        } else {
            spec.into()
        };
        self.load_ref(&name, self.remote().as_deref(), None)
    }
    fn load_ref(&mut self, name: &str, remote: Option<&str>, listed: Option<String>) -> Export {
        let data = bytes(
            self.root,
            &["cat-file", "blob", &format!("{name}:{NAME}")],
            60,
            false,
        )
        .ok();
        let data = match (data, remote) {
            (None, Some(r)) => match self.fetch(r, name, listed) {
                Ok(b) => b,
                Err(e) => return ignored(name, &format!("fetch failed ({e})"), &Value::Null),
            },
            (data, _) => data,
        };
        let Some(data) = data else {
            return ignored(
                name,
                &format!("no {NAME} under {name} here or on the remote"),
                &Value::Null,
            );
        };
        let bundle = match read_bundle(&data) {
            Ok(b) => b,
            Err(e) => return ignored(name, &e, &Value::Null),
        };
        let named = name.rsplit('/').next().unwrap_or_default();
        let id = bundle["header"]["commit"].as_str().unwrap_or("null");
        if !sha(named) || named != id {
            let short = id.chars().take(8).collect::<String>();
            return ignored(
                name,
                &format!("its export is of {short}, not of the commit the ref names"),
                &bundle,
            );
        }
        if carry(&bundle) {
            return ignored(name, "a carry export under a results ref", &bundle);
        }
        let Some(base) = self.base else {
            return ignored(
                name,
                "no base to check its first-parent line against",
                &bundle,
            );
        };
        let line = git(
            self.root,
            &[
                "rev-list",
                "--first-parent",
                base,
                "--not",
                &format!("{id}^@"),
            ],
        );
        if line.as_deref().ok().and_then(|s| s.lines().last()) != Some(id) {
            return ignored(
                name,
                "its commit is not on the base's first-parent line",
                &bundle,
            );
        }
        self.compared(name, bundle)
    }
    fn fetch(
        &self,
        remote: &str,
        name: &str,
        listed: Option<String>,
    ) -> Result<Option<Vec<u8>>, String> {
        // Never allow a destination refspec. Fetch objects only, then read the
        // *listed* oid so a ref race cannot silently switch the proof.
        if name.contains([':', '*']) || name.starts_with(['-', '+', '^']) {
            return Ok(None);
        }
        let oid = listed.or_else(|| {
            let out = bytes(self.root, &["ls-remote", "--", remote, name], 30, true).ok()?;
            Some(String::from_utf8_lossy(&out).split_once('\t')?.0.to_owned())
        });
        let Some(oid) = oid.filter(|s| sha(s)) else {
            return Ok(None);
        };
        bytes(
            self.root,
            &[
                "fetch",
                "--quiet",
                "--no-write-fetch-head",
                "--no-auto-maintenance",
                "--no-tags",
                "--no-recurse-submodules",
                "--no-prune",
                "--refmap=",
                "--",
                remote,
                name,
            ],
            30,
            true,
        )?;
        bytes(
            self.root,
            &["cat-file", "blob", &format!("{oid}:{NAME}")],
            30,
            false,
        )
        .map(Some)
        .map_err(|_| format!("{name} holds no {NAME} at {}", &oid[..8]))
    }
    fn compared(&mut self, source: &str, bundle: Value) -> Export {
        let id = bundle["header"]["commit"].as_str();
        let distance = self.line.iter().position(|c| Some(c.as_str()) == id);
        let mut summary = summary(source, &bundle, distance);
        for env in items(&bundle["environments"]) {
            let d = &env["descriptor"];
            if versions::missing_listings(&bundle, d) {
                say(
                    self.err,
                    &format!(
                        "{source}: Squeal {} did not record which folders import.meta.glob reads; this export cannot skip tests in Vitest project {}",
                        text(&bundle["header"]["squealVersion"]),
                        quote(text(&env["project"])),
                    ),
                );
            } else if !versions::current(d) {
                say(
                    self.err,
                    &format!(
                        "{source}: project {} was saved under {} adapter version {}, which this Squeal does not use; its results prove nothing",
                        quote(text(&env["project"])),
                        d["runnerName"].as_str().unwrap_or("unknown"),
                        d["adapterVersion"].as_str().unwrap_or("unknown"),
                    ),
                );
            }
        }
        let is_carry = carry(&bundle);
        if is_carry {
            summary.insert("carry", true);
        }
        let mut comparison = None;
        if let Some(id) = id
            && commit(self.root, id).as_deref() == Some(id)
        {
            match git(
                self.root,
                &[
                    "diff-tree",
                    "-r",
                    "--no-renames",
                    "--name-status",
                    "-z",
                    id,
                    &self.tree.commit,
                ],
            ) {
                Ok(diff) => {
                    comparison = Some(Comparison::commit(
                        &diff,
                        config_at(self.root, id),
                        self.tree,
                    ))
                }
                Err(why) => say(self.err, &format!("cannot diff {} ({why})", &id[..8])),
            }
        }
        if comparison.is_none() {
            comparison = Comparison::carry(&bundle["carryState"], self.tree);
            if comparison.is_some() {
                summary.insert("viaCarryState", true);
            } else if is_carry {
                summary.insert("ignored", "export-commit-unavailable");
            } else {
                add_unique(self.fallback, "shallow-history");
                summary.insert("ignored", "shallow-history");
            }
        }
        Export {
            summary,
            bundle: Some(bundle),
            comparison,
        }
    }
}
