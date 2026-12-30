//! One child's exit, report and observed JS reads. Timeouts of `inputs` retry here;
//! timeouts of `lint` stay marked for the pass's same-key retry.
use super::*;
use output::first_line;
use spawn::Process;
use std::collections::{BTreeSet, HashSet};

pub(super) struct Run {
    pub process: Process,
    pub report: Option<Value>,
    pub held: BTreeMap<String, LintHeld>,
    /// JS Map iteration order, used by persisted config reads and the first unknown.
    pub held_order: Vec<String>,
    pub unknown: Option<String>,
    /// What its JS side looked up without a read.
    pub asked: HashSet<String>,
}
impl Run {
    pub fn results(&self, files: &[LintFile]) -> BTreeMap<String, LintFileResult> {
        if self.unknown.is_none()
            && let Some(ds) = self
                .report
                .as_ref()
                .and_then(|v| v["diagnostics"].as_array())
        {
            return output::file_results(ds, files);
        }
        let reason = self.unknown.clone().unwrap_or_else(|| {
            let text = [&self.process.stdout, &self.process.stderr]
                .into_iter()
                .map(|s| first_line(s))
                .find(|s| !s.is_empty())
                .unwrap_or("oxlint printed no report");
            format!("the oxlint config does not load: {text}")
        });
        unknowns(files, &reason, self.process.timed_out)
    }
}
pub(super) fn unknowns(
    files: &[LintFile],
    reason: &str,
    timed_out: bool,
) -> BTreeMap<String, LintFileResult> {
    files
        .iter()
        .map(|f| {
            (
                f.path.clone(),
                LintFileResult::Unknown {
                    unknown: reason.into(),
                    timed_out,
                },
            )
        })
        .collect()
}
fn relative(root: &Path, path: &Path) -> String {
    for (n, dir) in root.ancestors().enumerate() {
        if let Ok(rel) = path.strip_prefix(dir) {
            return format!("{}{}", "../".repeat(n), rel.display());
        }
    }
    path.display().to_string()
}
fn named(roots: [&Path; 2], package: &Path, path: &str) -> Option<String> {
    let p = Path::new(path);
    if p.starts_with(package) {
        return None;
    }
    roots
        .into_iter()
        .map(|r| relative(r, p))
        .min_by_key(|s| (s.starts_with(".."), s.encode_utf16().count()))
        .filter(|s| !s.is_empty() && !s.split('/').any(|part| part == "node_modules"))
}
fn held_of(
    root: &Path,
    package: &Path,
    observed: &Value,
) -> (BTreeMap<String, LintHeld>, Vec<String>) {
    let real = root.canonicalize().unwrap_or_else(|_| root.into());
    let rel = |path: &str| named([root, &real], package, path);
    let mut held = BTreeMap::new();
    let mut order = Vec::new();
    for row in observed["reads"].as_array().into_iter().flatten() {
        if let Some(path) = row[0].as_str().and_then(rel) {
            let others = squeal_keys::js::sorted_unique(strings(&row[1]));
            if !held.contains_key(&path) {
                order.push(path.clone());
            }
            held.insert(
                path,
                LintHeld {
                    others,
                    ..Default::default()
                },
            );
        }
    }
    for path in strings(&observed["unobserved"]).filter_map(rel) {
        if !held.contains_key(&path) {
            order.push(path.clone());
        }
        held.entry(path).or_default().unobserved = true;
    }
    (held, order)
}
fn failure(p: &Process, observe: bool, report: Option<&Value>) -> Option<String> {
    if let Some(text) = &p.failure {
        return Some(text.clone());
    }
    let code = p.code?;
    if let Some(e) = p.observed.as_ref().and_then(|v| v["uncaught"].as_str()) {
        return Some(format!("oxlint's JavaScript side threw: {e}"));
    }
    if observe && p.observed.is_none() {
        return Some(format!(
            "oxlint exited with code {code} and no report from Squeal's preload"
        ));
    }
    let errors = report.is_none_or(|r| {
        r["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["severity"] == "error")
    });
    (code != 0 && !(code == 1 && errors)).then(|| format!("oxlint exited with code {code}"))
}
impl OxlintProvider {
    pub(super) fn run(
        &mut self,
        install: &OxlintInstall,
        configs: &ConfigSet,
        observe: bool,
        flags: &[&str],
        paths: &[String],
    ) -> Result<Run, LintOff> {
        // Recheck each chunk, including retries. A stale file is not a
        // provider failure and must not contribute to the strike counter.
        if let Some(path) = paths
            .iter()
            .find(|p| source::regular(&self.options.root, p).is_err())
        {
            let reason = format!("{path}: {}", source::UNAVAILABLE);
            return Ok(Run {
                process: Process {
                    failure: Some(reason.clone()),
                    ..Default::default()
                },
                report: None,
                held: BTreeMap::new(),
                held_order: vec![],
                unknown: Some(reason),
                asked: HashSet::new(),
            });
        }
        let mut args = vec![install.bin.clone().into_os_string()];
        args.extend(flags.iter().map(OsString::from));
        args.extend(paths.iter().map(OsString::from));
        let observing = observe.then_some((install.package_dir.as_path(), self.format_name()));
        let names: Vec<_> = paths.iter().map(String::as_str).collect();
        let stamps = configs.stamps(&self.options.root);
        configs.verify(&self.options.root, self.format, &names)?;
        let mut process = self
            .options
            .spawn(&self.options.node, args, observing)
            .unwrap_or_else(|e| Process {
                failure: Some(format!("oxlint did not start: {e}")),
                ..Default::default()
            });
        let report = output::parse_run(&process.stdout).ok();
        let (held, held_order) = process
            .observed
            .as_ref()
            .map(|o| held_of(&self.options.root, &install.package_dir, o))
            .unwrap_or_default();
        let root = &self.options.root;
        let real = root.canonicalize().unwrap_or_else(|_| root.clone());
        let mut asked = HashSet::new();
        for path in process.asked.iter().flat_map(strings) {
            // An edit is told of the file itself, not of a link to it.
            let target = Path::new(path).canonicalize().ok();
            let target = target.as_ref().and_then(|p| p.to_str());
            let both = std::iter::once(path).chain(target);
            let names = both.filter_map(|p| named([root, &real], &install.package_dir, p));
            asked.extend(names);
        }
        configs.verify(&self.options.root, self.format, &names)?;
        let after = configs.stamps(&self.options.root);
        if let Some(n) = after.iter().zip(&stamps).position(|(a, b)| a != b) {
            return Err(source::unavailable(configs.hashes.keys().nth(n).unwrap()));
        }
        for (path, read) in &held {
            let hash = disk(&self.options.root, path, self.format)?;
            if read.unobserved || read.others.iter().any(|h| h != &hash) {
                return Err(source::unavailable(path));
            }
        }
        process.failure = failure(&process, observe, report.as_ref());
        if let Some(reason) = &process.failure
            && !process.timed_out
        {
            self.strike(reason, Instant::now())?;
        }
        let unknown = process.failure.clone().or_else(|| {
            let o = process.observed.as_ref()?;
            if let Some(started) = o["started"].as_str() {
                return Some(format!("oxlint's JavaScript side started {started}"));
            }
            held_order.iter().find(|p| held[*p].unobserved).map(|p| {
                format!("oxlint's JavaScript side read {p} in a way Squeal does not observe")
            })
        });
        Ok(Run {
            process,
            report,
            held,
            held_order,
            unknown,
            asked,
        })
    }
    pub(super) fn debug_files(
        &mut self,
        ready: &Ready,
        paths: &[String],
    ) -> Result<Result<BTreeSet<String>, (String, bool)>, LintOff> {
        let mut linted = BTreeSet::new();
        let mut loaded = true;
        let mut rest = paths;
        while !rest.is_empty() {
            let mut size = 0;
            let n = rest
                .iter()
                .take_while(|p| {
                    size += p.len() + 1;
                    size <= 128 * 1024
                })
                .count()
                .max(1);
            let (chunk, tail) = rest.split_at(n);
            rest = tail;
            let run = self.run(
                &ready.install,
                &ready.configs,
                ready.configs.javascript,
                &["--debug", "files", "--threads", "1", "--"],
                chunk,
            )?;
            let p = run.process;
            if let Some(e) = p.failure {
                return Ok(Err((e, p.timed_out)));
            }
            if p.code == Some(0) {
                linted.extend(
                    p.stdout
                        .lines()
                        .map(squeal_keys::js::js_trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned),
                );
            } else {
                loaded = false;
                linted.extend(chunk.iter().cloned());
            }
        }
        if loaded {
            self.cache.remember(paths, |p| linted.contains(p));
        }
        Ok(Ok(linted))
    }
}
