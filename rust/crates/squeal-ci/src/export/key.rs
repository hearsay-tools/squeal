use super::observed::{declared, glob_listings, grow};
use super::*;
use crate::{endpoints::here, transfer};
use squeal_keys::{
    check_key::{TestFile, check_key},
    files::{ABSENT_LISTING, IN_GIT},
    js::sorted_unique,
};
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
        let mut paths = c.own_paths();
        glob_listings(self.root, &c, &mut paths)?;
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
        let format = self.format;
        let mut hashes = HashMap::new();
        let mut bad = vec![];
        let mut ends = false;
        for p in &paths {
            // What stood in the repository of this machine is a fact of no clone. So
            // the key is one that none can have (032-1270).
            if IN_GIT.contains(&p.as_str()) {
                hashes.insert(p.as_str(), Some("of this recording".into()));
                continue;
            }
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
        let mut file = object! {"project"=>project,"path"=>path,"key"=>&key,"closure"=>object!{"paths"=>paths,"complete"=>false,"method"=>"static imports plus declared inputs"},"keyParts"=>object!{"dependencies"=>deps,"runtime"=>""},"observed"=>observed};
        if f["observed"]["gitKind"].as_bool() == Some(true) {
            transfer::say_git_kind(&mut file);
        }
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
        object! {"project"=>project,"testPath"=>path,"kind"=>kind,"fullName"=>c["fullName"].clone(),"location"=>loc,"key"=>key,"outcome"=>if kind=="test" && c["outcome"]=="skip"{"skip"}else{"pass"},"durationMs"=>number(&c["durationMs"]).unwrap_or_default()}
    };
    let mut checks = items(&f["checks"]).iter().collect::<Vec<_>>();
    checks.sort_by_key(|check| check["fullName"].as_js_str());
    std::iter::once(make("file", f))
        .chain(checks.into_iter().map(|c| make("test", c)))
        .collect()
}
