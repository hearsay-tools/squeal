//! A name alone is not evidence of an artifact. Require both a literal in the test and
//! evidence of a build script or an ignored output, as in setup/build-outputs.ts.
use super::{plan::Facts, *};
use squeal_json::object;
use std::collections::{BTreeMap, BTreeSet};
type Evidence = BTreeMap<String, Vec<Value>>;
fn add(found: &mut Evidence, path: String, rule: &str, detail: String) {
    if path.starts_with("../") || path == "." || path.is_empty() || path.contains('\0') {
        return;
    }
    unique(
        found.entry(path).or_default(),
        object! {"rule"=>rule,"detail"=>detail,"weak"=>rule=="files"},
    );
}
fn literals<'a>(v: &'a Value, strings: &mut Vec<&'a str>) {
    if let Some(t) = v.as_str() {
        strings.push(t);
    }
    for child in list(v).iter().chain(fields(v).map(|(_, v)| v)) {
        literals(child, strings);
    }
}
fn out_dir(root: &Path, path: &str, depth: usize) -> Option<String> {
    if depth > 4 || path.starts_with("../") {
        return None;
    }
    let path = if path.ends_with(".json") {
        path.into()
    } else {
        join(path, "tsconfig.json")
    };
    let text = fs::read_to_string(root.join(&path)).ok()?;
    if let Some(c) = re!(r#""outDir"\s*:\s*"([^"]+)""#).captures(&text) {
        return Some(join(dir(&path), &c[1]));
    }
    let parent = re!(r#""extends"\s*:\s*"(\.[^"]+)""#).captures(&text)?;
    out_dir(root, &join(dir(&path), &parent[1]), depth + 1)
}
fn manifest(root: &Path, pkg: &str, m: &Value) -> Evidence {
    let mut found = Evidence::new();
    let loc = if pkg.is_empty() { "." } else { pkg };
    for rule in ["bin", "main", "module", "exports", "files"] {
        let mut values = vec![];
        literals(&m[rule], &mut values);
        for v in values {
            let clean = v.trim_start_matches("./").trim_end_matches('/');
            let folder = if rule == "files" {
                if re!(r"\.\w+$|[*?{\[]").is_match(clean) {
                    continue;
                }
                clean
            } else if let Some((dir, _)) = clean.split_once('/') {
                dir
            } else {
                continue;
            };
            if !matches!(folder, "" | "..") {
                add(
                    &mut found,
                    join(pkg, folder),
                    rule,
                    format!("{loc}/package.json {rule} \"{v}\""),
                );
            }
        }
    }
    for (name, t) in fields(&m["scripts"]) {
        if !re!(r"^(pre|post)?build(:|$)").is_match(name) {
            continue;
        }
        for part in re!(r"&&|;|\|\|").split(s(t)).map(str::trim) {
            let words = part.split_whitespace().collect::<Vec<_>>();
            let arg = |flags: &[&str]| {
                words
                    .windows(2)
                    .find(|p| flags.contains(&p[0]))
                    .map(|p| p[1])
            };
            let path = if let Some(d) = arg(&["--outDir", "--outdir", "-o"]) {
                join(pkg, d)
            } else if matches!(words.first(), Some(&"tsc" | &"tsrs")) {
                let Some(d) = out_dir(
                    root,
                    &join(pkg, arg(&["-p", "--project"]).unwrap_or("tsconfig.json")),
                    0,
                ) else {
                    continue;
                };
                d
            } else {
                continue;
            };
            let path = path.trim_end_matches('/');
            add(
                &mut found,
                path.into(),
                "build-script",
                format!("build script {loc}:{name} ({part}) writes {path}"),
            );
        }
    }
    found
}
fn strings_in(text: &str) -> Vec<String> {
    re!(r#"(?s)/\*.*?(?:\*/|$)|//[^\n]*|'([^'"`\n]*)'|"([^'"`\n]*)"|`([^'"`\n]*)`"#)
        .captures_iter(text)
        .filter_map(|c| {
            let literal = c
                .iter()
                .skip(1)
                .flatten()
                .next()?
                .as_str()
                .split_whitespace()
                .next()?;
            (!literal.starts_with('/') && !literal.contains("${")).then(|| literal.to_owned())
        })
        .collect()
}
fn names(f: &Facts<'_>, from: &str, pkg: &str, v: &str, path: &str) -> bool {
    let prefix = format!("{path}/");
    let under = |dir| join(dir, v).starts_with(&prefix);
    if (v.starts_with("./") || v.starts_with("../")) && under(from) {
        return true;
    }
    if ![from, pkg, ""].into_iter().any(under) {
        return false;
    }
    let tail = re!(r"^(\.\.?/)+").replace(v, "");
    let suffix = format!("/{tail}");
    !f.tracked.iter().any(|file| {
        !file.starts_with(&prefix) && (file == tail.as_ref() || file.ends_with(&suffix))
    })
}
pub(super) fn read(f: &Facts<'_>, folder: &str, files: &[&str]) -> Vec<Value> {
    let (pkg, m) = Path::new(folder)
        .ancestors()
        .find_map(|p| {
            f.manifests
                .get_key_value(p.to_str()?)
                .map(|(dir, v)| (dir.as_str(), v))
        })
        .unwrap_or(("", &Value::Null));
    let mut found = manifest(f.root, pkg, m);
    let tests = files
        .iter()
        .map(|&file| {
            (
                file,
                strings_in(&fs::read_to_string(f.root.join(file)).unwrap_or_default()),
            )
        })
        .collect::<Vec<_>>();
    let mut possible = found.keys().cloned().collect::<BTreeSet<_>>();
    for (file, values) in &tests {
        for v in values.iter().filter(|v| v.contains('/')) {
            for base in [dir(file), pkg, ""] {
                if base != dir(file) && re!(r"^\.\.?/").is_match(v) {
                    continue;
                }
                let rel = join(base, v);
                if rel.starts_with("../") {
                    continue;
                }
                for d in Path::new(&rel).ancestors().skip(1) {
                    if !d.as_os_str().is_empty()
                        && d.starts_with(pkg)
                        && !re!(r"(^|/)(node_modules|\.git)(/|$)").is_match(&d.to_string_lossy())
                        && f.root.join(d).exists()
                    {
                        possible.insert(d.display().to_string());
                    }
                }
            }
        }
    }
    let mut ignored = BTreeSet::new();
    for d in possible {
        if !found.contains_key(&d)
            && Path::new(&d)
                .ancestors()
                .skip(1)
                .any(|p| ignored.contains(p.to_str().unwrap_or_default()))
        {
            continue;
        }
        if git(
            f.root,
            &["check-ignore", "--no-index", "--", &format!("{d}/")],
        )
        .is_ok_and(|t| !t.is_empty())
        {
            ignored.insert(d.clone());
            found.entry(d).or_default();
        }
    }
    let mut out = vec![];
    for (path, mut evidence) in found {
        let ignored = ignored.contains(&path);
        let conventional = matches!(
            path.rsplit('/').next(),
            Some("build" | "dist" | "out" | ".next" | ".nuxt" | ".output" | "lib")
        );
        if !evidence.iter().any(|e| e["rule"] == "build-script")
            && !(ignored && (conventional || !evidence.is_empty()))
        {
            continue;
        }
        let hits = tests
            .iter()
            .filter_map(|(file, values)| {
                Some((
                    *file,
                    values.iter().find(|v| names(f, dir(file), pkg, v, &path))?,
                ))
            })
            .collect::<Vec<_>>();
        if hits.is_empty() {
            continue;
        }
        let detail = format!(
            "{}named by {} of {} test files, such as \"{}\"",
            if ignored { "gitignored, " } else { "" },
            hits.len(),
            files.len(),
            hits[0].1
        );
        evidence.push(object! {"rule"=>"named","detail"=>detail,"weak"=>false});
        out.push(object!{"path"=>&path,"exists"=>f.root.join(&path).exists(),"ignored"=>ignored,"evidence"=>evidence,"namedBy"=>hits.iter().map(|(file,_)|*file).collect::<Vec<_>>()});
    }
    out
}
