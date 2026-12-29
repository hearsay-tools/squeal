//! Native pytest has no JS adapter to write its summary. Keep its actual
//! batch exits and the same small report fields as `run-summary.ts`.
use super::*;
use squeal_hosts::pytest::run::RunReport;
use std::{
    fs::DirBuilder,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
};

pub(in crate::assembly::host) fn directory(job: &worker::Job, project: &str) -> Option<PathBuf> {
    match create(&job.logs, project) {
        Ok(dir) => Some(dir),
        Err(e) => {
            eprintln!("squeal: staging pytest output for {}: {e}", job.run_id);
            None
        }
    }
}

fn create(logs: &Path, project: &str) -> io::Result<PathBuf> {
    let mut name = String::new();
    for b in project.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            name.push(b as char)
        } else {
            name.push_str(&format!("%{b:02X}"))
        }
    }
    if matches!(name.as_str(), "" | "." | "..") {
        return Err(io::Error::other("not a pytest log component"));
    }
    // A split route supplies an extra component. Never recreate the
    // dispatch's own directory (it may already be retired).
    if matches!(
        logs.file_name().and_then(|n| n.to_str()),
        Some("here" | "repository" | "ignored")
    ) && !logs.try_exists()?
    {
        DirBuilder::new().mode(0o700).create(logs)?;
    }
    let root = logs.join("pytest");
    let dir = root.join(name);
    for p in [&root, &dir] {
        DirBuilder::new().mode(0o700).create(p)?;
    }
    Ok(dir)
}

pub(in crate::assembly::host) fn finish(dir: Option<&Path>, run: RunReport) -> Value {
    let Some(dir) = dir else {
        return report::Report::pytest(run).finish();
    };
    let batches = run
        .batches
        .iter()
        .map(|b| {
            let exit = object! {
                "code" => b.exit.code.map(i64::from), "signal" => b.exit.signal.map(i64::from),
                "error" => b.exit.error.as_ref()
            };
            object! {
                "files" => &b.files, "exit" => exit,
                "signalled" => b.signalled, "session" => b.session_finished
            }
        })
        .collect::<Vec<_>>();
    let notes = run.notes.clone();
    let value = report::Report::pytest(run).finish();
    let mut summary = squeal_json::Object::new();
    for key in [
        "end",
        "failure",
        "durationMs",
        "fileDurations",
        "completedFiles",
        "fileErrors",
        "startedProjects",
    ] {
        if !value[key].is_null() {
            summary.insert(key, value[key].clone());
        }
    }
    let log = object! {"batches"=>batches,"notes"=>notes,"report"=>summary};
    let path = dir.join("run.json");
    let wrote = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .and_then(|mut file| writeln!(file, "{}", squeal_json::to_string(&log)));
    if let Err(e) = wrote {
        eprintln!("squeal: saving {}: {e}", path.display());
    }
    value
}
