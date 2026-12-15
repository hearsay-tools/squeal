//! One part per `node --test` process, identified by its reporter pid.
use super::*;
use squeal_keys::environment::config_field_hash;

const NO_REPORTER: &str = r#"this node:test command names no Squeal reporter; add `--test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr`"#;
struct Recording<'a> {
    root: &'a Path,
    graph: &'a Path,
    names: Vec<String>,
    infos: Vec<(i64, Value)>,
}
fn header_of(raw: &str) -> Option<Value> {
    let parsed = parse(raw.split_once('\n')?.0).ok()?;
    let h = &parsed["header"];
    h["pid"].as_i64()?;
    h["execArgv"].as_array()?;
    h["cwd"].as_str()?;
    h["version"].as_str()?;
    Some(h.clone())
}
fn relative_cwd(root: &Path, cwd: &Path) -> String {
    let shared = root
        .components()
        .zip(cwd.components())
        .take_while(|(a, b)| a == b)
        .count();
    let mut pieces = vec![".."; root.components().count() - shared];
    pieces.extend(
        cwd.components()
            .skip(shared)
            .filter_map(|p| p.as_os_str().to_str()),
    );
    pieces.join("/")
}
pub(super) fn runs(root: &Path, dir: &Path, notes: &mut Vec<String>) -> Result<Vec<Value>, String> {
    let graph = dir.join("graph");
    let events = dir.join("events");
    let files = names(&graph)?;
    let mut infos = vec![];
    let mut failed = HashMap::new();
    for name in &files {
        let Some((pid, suffix)) = name.split_once('.') else {
            continue;
        };
        let Ok(pid) = pid.parse::<i64>() else {
            continue;
        };
        let file = graph.join(name);
        if suffix == "reporter-failed" {
            let raw = read(&file).unwrap_or_default();
            let why = raw.lines().next().unwrap_or_default();
            failed.insert(pid,format!("node --test process {pid}: Squeal's reporter could not record it ({why}); no test file recorded"));
        } else if suffix == "json"
            && let Some(info) = read(&file).ok().and_then(|s| parse(&s).ok())
            && info["file"].as_str().is_some()
            && info["ppid"].as_i64().is_some()
        {
            infos.push((pid, info));
        }
    }
    let recording = Recording {
        root,
        graph: &graph,
        names: files,
        infos,
    };
    let mut reported = HashSet::new();
    let mut runs = vec![];
    for name in names(&events)? {
        let raw = read(&events.join(&name))?;
        if let Some(header) = header_of(&raw) {
            let pid = header["pid"].as_i64().unwrap_or_default();
            reported.insert(pid);
            runs.push(recording.process(&header, &raw, failed.get(&pid).cloned(), notes)?);
        } else if !name
            .split('.')
            .next()
            .and_then(|s| s.parse::<i64>().ok())
            .is_some_and(|pid| failed.contains_key(&pid))
        {
            notes.push(format!(
                "node --test process {name}: its reporter wrote no header; no part"
            ));
        }
    }
    let mut silent = HashMap::new();
    let mut order = vec![];
    for (_, info) in &recording.infos {
        let pid = info["ppid"].as_i64().unwrap_or_default();
        if !reported.contains(&pid) && silent.insert(pid, info).is_none() {
            order.push(pid);
        }
    }
    if order.iter().any(|pid| !failed.contains_key(pid)) {
        notes.push(NO_REPORTER.into());
    }
    for pid in order {
        let mut header = silent[&pid].clone();
        set(&mut header, "execArgv", array![]);
        set(&mut header, "env", object! {});
        let why = failed
            .get(&pid)
            .cloned()
            .unwrap_or_else(|| NO_REPORTER.into());
        runs.push(recording.process(&header, "", Some(why), notes)?);
    }
    Ok(runs)
}
impl Recording<'_> {
    fn process(
        &self,
        h: &Value,
        raw: &str,
        why: Option<String>,
        notes: &mut Vec<String>,
    ) -> Result<Value, String> {
        let options = flags::options(h);
        let argv = strings(&h["execArgv"]).collect::<Vec<_>>();
        let tokens = options
            .iter()
            .flat_map(strings)
            .chain(argv.iter().copied())
            .collect::<Vec<_>>();
        let env = h["env"]
            .as_object()
            .into_iter()
            .flat_map(Object::iter)
            .map(|(k, v)| (k, (!v.is_null()).then(|| config_field_hash(v))))
            .collect::<Object>();
        let cwd = Path::new(text(&h["cwd"]));
        let mut node = object! {"execArgv"=>h["execArgv"].clone(),"cwd"=>relative_cwd(self.root,cwd),"version"=>h["version"].clone(),"nodeBuild"=>config_field_hash(&sorted(&h["build"],None)),"env"=>env};
        if let Some(v @ Value::Array(_)) = &options {
            set(&mut node, "nodeOptions", v.clone())
        }
        let mut files = vec![];
        let mut end = "completed";
        if why.as_deref().is_some_and(|s| s != NO_REPORTER) {
            end = "crashed";
        }
        if let Some(s) = why.or_else(|| flags::refusal(options.as_ref(), &argv)) {
            if s != NO_REPORTER {
                notes.push(s.clone());
            }
            set(&mut node, "noFiles", s);
        } else {
            let mut by_file = std::collections::BTreeMap::new();
            let mut summary = false;
            for event in raw.lines().filter_map(|s| parse(s).ok()) {
                let Some(kind) = event["type"].as_str() else {
                    continue;
                };
                let d = &event["data"];
                if kind == "test:summary" && d.get("file").is_some_and(Value::is_null) {
                    summary = true;
                }
                if let Some(path) = d["file"].as_str().filter(|p| !p.is_empty()) {
                    by_file
                        .entry(normalize(&cwd.join(path)))
                        .or_insert_with(Vec::new)
                        .push(event);
                }
            }
            if summary {
                let preload = flags::preloads(&tokens);
                let mut first = vec![];
                for (absolute, events) in by_file {
                    let Some(path) = relative(self.root, &absolute.to_string_lossy()) else {
                        continue;
                    };
                    let Some(mut f) = report::file(cwd, &absolute, &path, &events) else {
                        continue;
                    };
                    let graphs = self.graphs(&absolute, &h["pid"])?;
                    let Some((observed, preloads)) =
                        graph::closure(self.root, &absolute, &graphs, &preload)
                    else {
                        notes.push(format!(
                            "{path}: the module recorder saw it load nothing; left out"
                        ));
                        continue;
                    };
                    first.extend(preloads);
                    set(&mut f, "observed", observed);
                    files.push(f);
                }
                nonempty(&mut node, "preloads", sorted_unique(first));
                files.sort_by(by_ref);
            } else {
                end = "crashed";
            }
        }
        let header = object! {"runner"=>"node-test","runnerVersion"=>h["version"].clone(),"shard"=>flags::shard(&tokens),"end"=>end,"observing"=>true,"nodeTest"=>node};
        Ok(object! {"header"=>header,"projects"=>array![],"testFiles"=>files})
    }
    fn graphs(&self, absolute: &Path, pid: &Value) -> Result<Vec<String>, String> {
        let mut graphs = vec![];
        for (child, info) in &self.infos {
            if &info["ppid"] != pid || normalize(Path::new(text(&info["file"]))) != absolute {
                continue;
            }
            let prefix = format!("{child}-");
            for name in &self.names {
                if name.starts_with(&prefix) && name.ends_with(".ndjson") {
                    graphs.push(read(&self.graph.join(name))?);
                }
            }
        }
        Ok(graphs)
    }
}
