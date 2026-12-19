//! Normalize globs against the plan before any project settings change. Add rather than
//! replace user choices, including user keys unknown to the policy loader.
use super::{args::Choices, plan::Plan, *};
use squeal_json::object;
use squeal_policy::POLICY_FILE;
fn directory(glob: &str, holds: impl FnOnce(&str) -> bool) -> String {
    let dir = glob.trim_end_matches('/');
    if !dir.is_empty() && !dir.contains(['*', '?', '[', '{']) && holds(dir) {
        format!("{dir}/**")
    } else {
        glob.into()
    }
}
pub(super) fn test_glob(glob: &str, tests: &[String]) -> String {
    directory(glob, |d| {
        tests.iter().any(|f| f.starts_with(&format!("{d}/")))
    })
}
fn normalize_test(
    glob: &mut String,
    tests: &[String],
    lines: &mut Vec<String>,
    flag: &str,
) -> Result<(), String> {
    let taken = test_glob(glob, tests);
    let m = matcher(&taken)?;
    if !tests.iter().any(|p| m.matches(p)) {
        return Err(format!("{flag} {glob} selects no test file"));
    }
    if *glob != taken {
        unique(lines, format!("took {glob} as {taken}"));
        *glob = taken;
    }
    Ok(())
}
pub(super) fn normalize(
    root: &Path,
    c: &mut Choices,
    tests: &[String],
) -> Result<Vec<String>, String> {
    let mut lines = vec![];
    for glob in &mut c.slow {
        normalize_test(glob, tests, &mut lines, "--slow")?;
    }
    for (test, input) in &mut c.inputs {
        let prefix = format!("--input {test}={input}:");
        normalize_test(test, tests, &mut lines, &prefix)?;
        matcher(input)?;
        if input == "none" {
            unique(&mut lines, format!("no input for {test}"));
            continue;
        }
        let taken = directory(input, |d| root.join(d).is_dir());
        if *input != taken {
            unique(&mut lines, format!("took {input} as {taken}"));
            *input = taken;
        }
    }
    c.inputs.retain(|(_, i)| i != "none");
    for glob in &mut c.exclude {
        normalize_test(glob, tests, &mut lines, "--exclude")?;
    }
    Ok(lines)
}
fn raw(root: &Path) -> Result<(String, Object), String> {
    let path = root.join(POLICY_FILE);
    if path.is_symlink() {
        return Err(format!("refusing symlink at {}", path.display()));
    }
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    if text.is_empty() {
        return Ok((text, Object::new()));
    }
    let Ok(Value::Object(obj)) = parse(&text) else {
        return Err(format!("{POLICY_FILE} is not a JSON object; fix it first"));
    };
    Ok((text, obj))
}
pub(super) fn check(root: &Path, c: &Choices) -> Result<(), String> {
    if c.groups() {
        let (_, obj) = raw(root)?;
        if !c.inputs.is_empty() && obj.get("inputs").is_some_and(|v| !list(v).is_empty()) {
            return Err(format!(
                "inputs in {POLICY_FILE} is a list applied to every test file; add these by hand"
            ));
        }
    }
    Ok(())
}
fn append(map: &mut Object, key: &str, v: &str, label: &str, lines: &mut Vec<String>) {
    let mut values = map.get(key).map(list).unwrap_or_default().to_owned();
    if !values.iter().any(|x| x == &v) {
        values.push(v.into());
        map.insert(key, values);
        lines.push(format!("added {v} to {label} in {POLICY_FILE}"));
    }
}
fn sub(obj: &Object, key: &str) -> Object {
    obj.get(key)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}
fn targets(plan: &Plan, glob: &str) -> Vec<Value> {
    let r = &plan.json["runners"];
    for g in list(&plan.json["slow"]["groups"]) {
        let e = &g["exclude"];
        if strings(&e["globs"]).contains(&glob) {
            return list(&e["into"])
                .iter()
                .filter(|t| {
                    let cwd = list(&r["nodeTest"])
                        .iter()
                        .find(|p| p["name"] == t["project"])
                        .map_or("", |p| s(&p["cwd"]));
                    join(cwd, s(&t["glob"])) == glob
                })
                .cloned()
                .collect();
        }
    }
    let files = plan
        .tests
        .iter()
        .filter(|f| matches(glob, f))
        .map(String::as_str)
        .collect::<Vec<_>>();
    candidates::targets(r, glob, &files, |_| true)
}
fn exclude(map: &mut Object, plan: &Plan, globs: &[String], lines: &mut Vec<String>) {
    for t in globs.iter().flat_map(|glob| targets(plan, glob)) {
        let g = s(&t["glob"]);
        if t["runner"] == "vitest" {
            let mut obj = sub(map, "vitest");
            append(&mut obj, "exclude", g, "vitest.exclude", lines);
            map.insert("vitest", obj);
            continue;
        }
        let name = s(&t["project"]);
        let mut projects = map.get("nodeTest").map(list).unwrap_or_default().to_owned();
        if let Some(Value::Object(p)) = projects.iter_mut().find(|p| p["name"] == name) {
            append(
                p,
                "exclude",
                g,
                &format!("nodeTest \"{name}\" exclude"),
                lines,
            );
            map.insert("nodeTest", projects);
        } else {
            lines.push(format!("nodeTest project \"{name}\" is not in {POLICY_FILE}; give it exclude [\"{g}\"] when you add it"));
        }
    }
    if let Some(Value::Object(old)) = map.get("inputs") {
        let mut next = Object::new();
        for (key, v) in old.iter() {
            let selected = plan
                .tests
                .iter()
                .filter(|p| matches(&key.to_string(), p))
                .collect::<Vec<_>>();
            if !selected.is_empty() && selected.iter().all(|p| globs.iter().any(|g| matches(g, p)))
            {
                lines.push(format!(
                    "removed inputs[\"{key}\"] from {POLICY_FILE}: its test files are excluded"
                ));
            } else {
                next.insert(key.clone(), v.clone());
            }
        }
        map.insert("inputs", next);
    }
}
fn seed(map: &mut Object, r: &Value, kind: &str, lines: &mut Vec<String>) {
    if map.get(kind).is_some_and(|v| v.as_array().is_some()) {
        return;
    }
    let mut entries = vec![];
    let mut notes = vec![];
    for p in list(&r[kind]).iter().filter(|p| p["source"] == "seed") {
        let name = s(&p["name"]);
        let cwd = s(&p["cwd"]);
        let mut v = object! {"name"=>name};
        for k in ["config", "project"] {
            if let Some(value) = p.get(k) {
                insert(&mut v, k, value.clone());
            }
        }
        if cwd != dir(s(&p["config"])) {
            insert(&mut v, "cwd", cwd);
        }
        for k in ["include", "exclude"] {
            if let Some(value) = p.get(k) {
                insert(&mut v, k, value.clone());
            }
        }
        entries.push(v);
        lines.push(format!("seeded {kind} project \"{name}\" in {POLICY_FILE}"));
        notes.extend(strings(&p["notes"]).into_iter().map(str::to_owned));
    }
    if !entries.is_empty() {
        map.insert(kind, entries);
        lines.extend(notes);
    }
}
pub(super) fn edit(root: &Path, c: &Choices, plan: &Plan) -> Result<Vec<String>, String> {
    let mut lines = vec![];
    let (text, mut map) = match raw(root) {
        Ok(v) => v,
        Err(_) if !c.groups() => return Ok(lines),
        Err(e) => return Err(e),
    };
    if !c.slow.is_empty() {
        let mut slow = sub(&map, "slow");
        for g in &c.slow {
            append(&mut slow, "include", g, "slow.include", &mut lines);
        }
        map.insert("slow", slow);
    }
    if !c.inputs.is_empty() {
        let mut inputs = sub(&map, "inputs");
        for (test, input) in &c.inputs {
            append(
                &mut inputs,
                test,
                input,
                &format!("inputs[\"{test}\"]"),
                &mut lines,
            );
        }
        map.insert("inputs", inputs);
    }
    if !c.exclude.is_empty() {
        exclude(&mut map, plan, &c.exclude, &mut lines);
    }
    for kind in ["pytest", "jest"] {
        seed(&mut map, &plan.json["runners"], kind, &mut lines);
    }
    if !lines.is_empty() {
        write_file(
            &root.join(POLICY_FILE),
            &crate::init::formatted(&map.into(), &text),
        )?;
    }
    Ok(lines)
}
