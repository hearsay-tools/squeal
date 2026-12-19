//! Slow group evidence. Limit any proposed exclusion to files that actually name an
//! output; a nested source test or a test owned by a check still bounds a directory glob.
use super::{plan::Facts, *};
use squeal_json::object;
use std::collections::{BTreeMap, BTreeSet};

fn owned(f: &Facts<'_>, runner: &str, project: Option<&str>, path: &str) -> bool {
    list(&f.policy["checks"]).iter().any(|g| {
        g["runner"] == runner
            && (g.get("project").is_none() || g["project"].as_str() == project)
            && (g.get("tests").is_none()
                || InputMatcher::new(list(&g["tests"]).iter().filter_map(Value::as_js_str))
                    .is_ok_and(|m| m.matches(path)))
    })
}
fn script(f: &Facts<'_>, pkg: &str, name: &str, depth: usize) -> Option<Vec<String>> {
    if depth > 4 {
        return None;
    }
    let text = f.manifests.get(pkg)?["scripts"][name].as_str()?;
    if let Ok((_, globs)) = crate::init::seed::script(text) {
        return Some(globs.iter().map(|g| join(pkg, g)).collect());
    }
    if let Some(c) = re!(r"^npm run (\S+)(?: (?:-w|--workspace)(?: |=)(\S+))?\s*$").captures(text) {
        let target = match c.get(2) {
            None => pkg,
            Some(m) => f
                .manifests
                .iter()
                .find(|(_, p)| p["name"] == m.as_str())
                .map_or_else(
                    || m.as_str().trim_start_matches("./").trim_end_matches('/'),
                    |(dir, _)| dir.as_str(),
                ),
        };
        return script(f, target, &c[1], depth + 1);
    }
    let c = re!(r"^vitest run((?: [^-\s]\S*)+)\s*$").captures(text)?;
    Some(
        c[1].split_whitespace()
            .flat_map(|p| {
                let path = join(pkg, p);
                [path.clone(), format!("{}/**", path.trim_end_matches('/'))]
            })
            .collect(),
    )
}
fn inputs(policy: &Value, files: &[&str]) -> Vec<String> {
    let inputs = &policy["inputs"];
    let mut result = strings(inputs).into_iter().map(str::to_owned).collect();
    for (glob, values) in fields(inputs) {
        if files.iter().any(|p| matches(glob, p)) {
            for v in strings(values) {
                unique(&mut result, v.to_owned());
            }
        }
    }
    result
}
pub(super) fn targets(
    r: &Value,
    glob: &str,
    files: &[&str],
    vitest: impl Fn(&str) -> bool,
) -> Vec<Value> {
    let mut out = vec![];
    if yes(&r["vitest"]) && files.iter().any(|p| vitest(p)) {
        out.push(object! {"runner"=>"vitest","glob"=>glob});
    }
    for p in list(&r["nodeTest"]) {
        let cwd = s(&p["cwd"]);
        let relative = if cwd.is_empty() {
            Some(glob)
        } else {
            glob.strip_prefix(&format!("{cwd}/"))
        };
        if let Some(relative) = relative
            && strings(&p["include"])
                .iter()
                .any(|g| files.iter().any(|f| matches(&join(cwd, g), f)))
        {
            out.push(object! {"runner"=>"nodeTest","project"=>s(&p["name"]),"glob"=>relative});
        }
    }
    out
}
fn proposal(
    dir: &str,
    files: &[&str],
    all: &BTreeSet<&str>,
    evidence: &BTreeSet<&str>,
    r: &Value,
    vitest: &BTreeSet<&str>,
) -> Value {
    let (named, kept): (Vec<_>, Vec<_>) = files.iter().copied().partition(|p| evidence.contains(p));
    if named.is_empty() {
        return Value::Null;
    }
    let glob = format!("{dir}/**");
    let selected = all
        .iter()
        .copied()
        .filter(|p| matches(&glob, p))
        .collect::<Vec<_>>();
    let globs = if selected.iter().all(|p| evidence.contains(p)) {
        vec![glob.as_str()]
    } else {
        named
    };
    let into = globs
        .iter()
        .flat_map(|g| {
            targets(
                r,
                g,
                &selected
                    .iter()
                    .copied()
                    .filter(|p| matches(g, p))
                    .collect::<Vec<_>>(),
                |p| vitest.contains(p),
            )
        })
        .collect::<Vec<_>>();
    object! {"globs"=>globs,"into"=>into,"kept"=>kept}
}
pub(super) fn slow(f: &Facts<'_>, r: &Value) -> Value {
    let mut reasons = BTreeMap::<&str, Vec<String>>::new();
    let mut slow = BTreeSet::new();
    let mut vitest = BTreeSet::new();
    let mut universe = BTreeSet::new();
    let mut all = BTreeSet::new();
    let mut nodes = vec![];
    for p in list(&r["nodeTest"]) {
        let name = s(&p["name"]);
        let marked = list(&f.policy["nodeTest"])
            .iter()
            .any(|q| q["name"] == name && yes(&q["slow"]));
        for file in projects::files(&f.tracked, p, false) {
            nodes.push((name, file));
            all.insert(file);
            if !owned(f, "nodeTest", Some(name), file) {
                universe.insert(file);
            }
            if marked {
                slow.insert(file);
            }
        }
    }
    if matches!(f.listing.source, "vitest" | "store") {
        for (file, name) in &f.listing.entries {
            let runner = if f.listing.source == "store" {
                ["nodeTest", "pytest", "jest"]
                    .into_iter()
                    .find(|&k| list(&r[k]).iter().any(|p| p["name"] == name.as_str()))
                    .unwrap_or("vitest")
            } else {
                "vitest"
            };
            all.insert(file);
            if runner == "vitest" {
                vitest.insert(file.as_str());
            }
            if !owned(f, runner, Some(name), file) {
                universe.insert(file);
            }
        }
    } else {
        for file in &f.listing.paths {
            if all.insert(file) {
                vitest.insert(file.as_str());
                if !owned(f, "vitest", None, file) {
                    universe.insert(file);
                }
            }
        }
    }
    for &file in &universe {
        if dir(file).split('/').any(|p| p == "e2e") {
            reasons
                .entry(file)
                .or_default()
                .push("under a directory named e2e".into());
        }
        if file.rsplit('/').next().unwrap().contains(".e2e.") {
            reasons
                .entry(file)
                .or_default()
                .push("named *.e2e.*".into());
        }
    }
    let mut unresolved = vec![];
    for (pkg, manifest) in &f.manifests {
        if pkg
            .split('/')
            .any(|d| matches!(d, "fixture" | "fixtures" | "__fixtures__" | "docs"))
        {
            continue;
        }
        for (name, t) in fields(&manifest["scripts"]) {
            if t.as_str().is_none()
                || !matches!(
                    name,
                    "test:e2e" | "e2e" | "test:integration" | "test:package"
                )
            {
                continue;
            }
            let key = format!("{}:{name}", if pkg.is_empty() { "." } else { pkg });
            let Some(globs) = script(f, pkg, name, 0) else {
                unresolved.push(format!("{key} = {}", s(t)));
                continue;
            };
            for &file in &universe {
                if globs.iter().any(|g| matches(g, file)) {
                    reasons
                        .entry(file)
                        .or_default()
                        .push(format!("run by npm script {key}"));
                }
            }
        }
    }
    for (name, file) in nodes {
        if universe.contains(file) {
            reasons
                .entry(file)
                .or_default()
                .push(format!("node:test project {name}"));
        }
    }
    let mut by_dir: Vec<(&str, Vec<&str>)> = vec![];
    for &file in &universe {
        if strings(&f.policy["slow"]["include"])
            .iter()
            .any(|g| matches(g, file))
        {
            slow.insert(file);
        }
        if slow.contains(file) {
            reasons
                .entry(file)
                .or_default()
                .push("declared slow".into());
        }
        if !reasons.contains_key(file) {
            continue;
        }
        let key = if dir(file).is_empty() { "." } else { dir(file) };
        if let Some((_, files)) = by_dir.iter_mut().find(|(d, _)| *d == key) {
            files.push(file);
        } else {
            by_dir.push((key, vec![file]));
        }
    }
    let outputs = by_dir
        .iter()
        .map(|(dir, files)| outputs::read(f, dir, files))
        .collect::<Vec<_>>();
    let evidence = outputs
        .iter()
        .flatten()
        .flat_map(|o| strings(&o["namedBy"]))
        .collect::<BTreeSet<_>>();
    let mut groups = vec![];
    for ((dir, files), artifacts) in by_dir.into_iter().zip(&outputs) {
        let mut why = vec![];
        for file in &files {
            for reason in &reasons[file] {
                unique(&mut why, reason);
            }
        }
        let exclude = proposal(dir, &files, &all, &evidence, r, &vitest);
        groups.push(object!{"dir"=>dir,"files"=>&files,"reasons"=>&why,"defaultSlow"=>why.iter().any(|r|!r.starts_with("node:test project")),"declaredSlow"=>files.iter().any(|p|slow.contains(p)),"declaredInputs"=>inputs(&f.policy,&files),"buildOutputs"=>artifacts.clone(),"exclude"=>exclude});
    }
    object! {"groups"=>groups,"unresolvedScripts"=>unresolved}
}
