use super::*;
use crate::{
    endpoints::{here, object_format},
    git_names::*,
};
use squeal_keys::{
    check_key::{TestFile, check_key},
    files::ABSENT_LISTING,
    js::{compare_utf16, sorted_unique},
};
use squeal_policy::InputMatcher;
use squeal_wire::runner::{Closure, Environment};

fn untouched(p: &Value, path: &str) -> bool {
    let dir = if path == "./" {
        ""
    } else {
        path.trim_end_matches('/')
    };
    p["format"] == PART_FORMAT
        && (p.get("stable").is_some() || p.get("unstable").is_some())
        && p["touched"].as_array().is_some_and(|t| {
            !t.iter().any(|s| {
                let v = text(s);
                v.is_empty()
                    || v == path
                    || v == dir
                    || dir.strip_prefix(v).is_some_and(|x| x.starts_with('/'))
            })
        })
        && !items(&p["unstable"]).iter().any(|s| *s == path)
}
/// A missing witness is not evidence that the file was missing. Only D33's
/// unchanged committed and untouched inputs can use endpoint hashes instead.
fn certify(
    p: &Value,
    path: &str,
    hash: Option<&str>,
    tree: &HashMap<String, String>,
) -> Option<bool> {
    if let Some(v) = p["evidence"].get(path) {
        return (v == &Value::from(hash)).then_some(false);
    }
    let committed = tree.get(path)?;
    if committed == ABSENT_LISTING || !untouched(p, path) {
        return None;
    }
    let expected = p["stable"]
        .get(path)
        .map_or(Some(committed.as_str()), Value::as_str)?;
    (expected != ABSENT_LISTING && hash == Some(expected)).then_some(true)
}
fn declared(root: &Path, inputs: &Value, path: &str) -> Result<Vec<String>, String> {
    let mut rules = vec![];
    if let Some(o) = inputs.as_object() {
        for (k, v) in o.iter() {
            if InputMatcher::new([k])
                .map_err(|e| e.to_string())?
                .matches(path)
            {
                rules.push(v);
            }
        }
    } else if !items(inputs).is_empty() {
        rules.push(inputs);
    }
    if rules.is_empty() {
        return Ok(vec![]);
    }
    let matchers = rules
        .iter()
        .map(|v| InputMatcher::new(items(v).iter().filter_map(Value::as_js_str)))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let raw = git_bytes(
        root,
        &[
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ],
    )?;
    Ok(byte_names(&raw)
        .into_iter()
        .filter_map(text_name)
        .filter(|p| matchers.iter().any(|m| m.matches(p)))
        .map(String::from)
        .collect())
}
fn grow(
    root: &Path,
    f: &Value,
    env: &Environment,
    paths: &mut Vec<String>,
) -> Result<Value, String> {
    let reads = &f["observed"];
    let mut add = strings(&reads["paths"]);
    add.extend(
        tracked_rewrites(root, &[strings(&reads["rewritten"])])?
            .into_iter()
            .flatten(),
    );
    for dir in strings(&reads["directories"]) {
        add.push(if dir.is_empty() {
            "./".into()
        } else {
            format!("{dir}/")
        });
    }
    let recursive = strings(&reads["recursive"]);
    let below = listings_below_here(root, &recursive)?;
    for d in recursive {
        add.extend(below(&d));
    }
    let loaded = strings(&f["loaded"])
        .into_iter()
        .filter(|s| !env.runner.files.contains(s))
        .collect::<Vec<_>>();
    add.extend(loaded.iter().cloned());
    let fresh = sorted_unique(
        add.into_iter()
            .filter(|s| !paths.contains(s) && !s.contains("node_modules/")),
    );
    paths.extend(fresh.iter().cloned());
    let mut observed = Object::new();
    if !fresh.is_empty() {
        observed.insert("observed", fresh);
    }
    for (field, name) in [("direct", "observedDirect"), ("modules", "observedModules")] {
        let mut list = strings(&reads[field]);
        if field == "modules" {
            list.extend(loaded.iter().cloned());
        }
        let held = sorted_unique(list.into_iter().filter(|s| paths.contains(s)));
        if !held.is_empty() {
            observed.insert(name, held);
        }
    }
    Ok(observed.into())
}
impl Job<'_> {
    pub(super) fn provider(&self, i: usize) -> bool {
        self.parts[i].part["header"]
            .get("coverage")
            .is_some_and(|c| c["off"] != "no-provider")
    }
    pub(super) fn left_out(&mut self, i: usize, f: &Value) -> bool {
        let inspector = self.parts[i].part["header"]["coverage"]
            .get("inspector")
            .filter(|_| self.provider(i));
        let seen = |field: &str| {
            inspector.is_some_and(|v| items(&v[field]).iter().any(|r| id(r) == id(f)))
        };
        let reason = if f["outcome"] == "fail"
            || items(&f["checks"]).iter().any(|c| c["outcome"] == "fail")
        {
            "failed"
        } else if !items(&f["sharedNames"]).is_empty()
            && items(&f["checks"]).iter().any(|c| c["location"].is_null())
        {
            "ambiguous"
        } else if f["noRecord"] == "inspector" || seen("loaded") {
            "inspector"
        } else if seen("unknown")
            || inspector.is_some_and(|v| {
                v["loaded"].as_array().is_none() || v["unknown"].as_array().is_none()
            })
        {
            "unwatched"
        } else {
            return false;
        };
        self.count(reason);
        true
    }
    pub(super) fn key(
        &mut self,
        i: usize,
        f: &Value,
        c: Closure,
        env: &Environment,
        hash: &str,
        deps: String,
    ) -> Result<(), String> {
        let (project, path) = id(f);
        let mut paths = c.paths;
        paths.push(path.into());
        paths.extend(declared(self.root, &self.policy["inputs"], path)?);
        paths.retain(|p| !p.starts_with("node_modules/") && !p.contains("/node_modules/"));
        let observed = grow(self.root, f, env, &mut paths)?;
        let paths = sorted_unique(paths);
        if let Some(p) = paths.iter().find(|p| bundle::absolute(p)) {
            self.count("absolute");
            self.out.absolute.push(format!(
                "left out {}: it holds the absolute path {p}, which an export does not write",
                name_of(f)
            ));
            return Ok(());
        }
        let part = &self.parts[i].part;
        let format = object_format(self.root)?;
        let mut hashes = HashMap::new();
        let mut bad = vec![];
        let mut ends = false;
        for p in &paths {
            let Ok((h, _)) = here(self.root, p, format) else {
                bad.push(p.as_str());
                continue;
            };
            match certify(part, p, h.as_deref(), &self.tree) {
                None => bad.push(p.as_str()),
                Some(on) => ends |= on,
            }
            hashes.insert(p.as_str(), h);
        }
        if !bad.is_empty() {
            if part["touched"] == "all" {
                self.count("withheld");
                self.out.withheld.push(f.clone());
            } else {
                self.count("uncertified");
                if self.out.uncertified.len() < 3 {
                    let more = if bad.len() > 3 {
                        format!(" and {} more", bad.len() - 3)
                    } else {
                        String::new()
                    };
                    self.out.uncertified.push(format!(
                        "left out {}: its shard recorded other content, or none, for {}{more}",
                        name_of(f),
                        bad[..bad.len().min(3)].join(", ")
                    ));
                }
            }
            return Ok(());
        }
        if ends {
            self.count("endpoints");
        }
        let key = check_key(
            hash,
            TestFile { project, path },
            &paths,
            |p| hashes[p].clone(),
            &deps,
        );
        let file = object! {"project"=>project,"path"=>path,"key"=>&key,"closure"=>object!{"paths"=>paths,"complete"=>false,"method"=>"static imports plus declared inputs"},"keyParts"=>object!{"dependencies"=>deps,"runtime"=>""},"observed"=>observed};
        self.out.rows.push((file, records(f, &key)));
        Ok(())
    }
}
fn records(f: &Value, key: &str) -> Vec<Value> {
    let (project, path) = id(f);
    let make = |kind: &str, c: &Value| {
        let l = &c["location"];
        let loc = if l.is_null() {
            Value::Null
        } else {
            object! {"path"=>path,"line"=>l["line"].clone(),"column"=>l["column"].clone()}
        };
        object! {"project"=>project,"testPath"=>path,"kind"=>kind,"fullName"=>c["fullName"].clone(),"location"=>loc,"key"=>key,"outcome"=>if c["outcome"]=="skip"{"skip"}else{"pass"},"durationMs"=>number(&c["durationMs"]).unwrap_or_default()}
    };
    let mut checks = items(&f["checks"]).iter().collect::<Vec<_>>();
    checks.sort_by(|a, b| compare_utf16(text(&a["fullName"]), text(&b["fullName"])));
    std::iter::once(make("file", f))
        .chain(checks.into_iter().map(|c| make("test", c)))
        .collect()
}
