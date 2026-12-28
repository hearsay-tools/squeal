//! Repository exports and imports (spec 018 D2, D3 and D11).
mod daemon;
mod kept;
mod text;

use crate::Io;
use sha2::{Digest, Sha256};
use squeal_ci::{
    codec::{gzip, read_bundle},
    endpoints::committed_inputs,
    transfer::{self, ImportOptions, Rekeying},
};
use squeal_json::{Value, to_string};
use squeal_store::layout::{
    StorePaths, find_worktree_root, normalize, resolve_common_dir, worktree_id_for,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

const EXPORT: &str = "usage: squeal export [--out <file>]";
const IMPORT: &str = "usage: squeal import <file> [--dry-run]";

enum Command<'a> {
    Export(Option<&'a str>),
    Import(&'a str, bool),
}

fn parse<'a>(name: &str, args: &'a [String]) -> Result<Command<'a>, String> {
    if name == "export" {
        let mut out = None;
        let mut it = args.iter().map(String::as_str);
        while let Some(arg) = it.next() {
            out = Some(if arg == "--out" {
                it.next()
                    .filter(|v| !v.is_empty())
                    .ok_or("--out names no file")?
            } else if let Some(value) = arg.strip_prefix("--out=") {
                value
            } else {
                return Err(format!("unknown argument \"{arg}\""));
            });
        }
        return Ok(Command::Export(out));
    }
    let mut files = vec![];
    let mut dry = false;
    for arg in args {
        if arg == "--dry-run" {
            dry = true;
        } else if arg.starts_with("--") {
            return Err(format!("unknown option \"{arg}\""));
        } else {
            files.push(arg);
        }
    }
    match files.as_slice() {
        [] => Err("names no file".into()),
        [file] => Ok(Command::Import(file, dry)),
        _ => Err("takes one file".into()),
    }
}

pub(super) fn run(name: &str, args: &[String], io: &mut Io<'_>) -> u8 {
    let command = match parse(name, args) {
        Ok(cmd) => cmd,
        Err(why) => {
            let usage = if name == "export" { EXPORT } else { IMPORT };
            let _ = writeln!(io.stderr, "squeal {name}: {why}\n{usage}");
            return 2;
        }
    };
    let result = match command {
        Command::Export(out) => export(io, out),
        Command::Import(file, dry) => import(io, &normalize(&io.cwd.join(file)), dry),
    };
    match result {
        Ok(()) => 0,
        Err(why) => {
            let _ = writeln!(io.stderr, "{why}");
            1
        }
    }
}

struct Repo {
    root: PathBuf,
    id: String,
    path: PathBuf,
}
impl Repo {
    fn of(cwd: &Path, name: &str) -> Result<Self, String> {
        let root = find_worktree_root(cwd)
            .ok_or_else(|| format!("squeal: {} is not inside a git worktree", cwd.display()))?;
        let common = resolve_common_dir(&root)
            .ok()
            .flatten()
            .ok_or_else(|| format!("squeal {name}: no git directory for {}", root.display()))?;
        let path = StorePaths::of(&common).store;
        let id = worktree_id_for(&root)
            .map_err(|why| format!("squeal {name}: {}: {why}", root.display()))?;
        Ok(Self { root, id, path })
    }
}

fn export(io: &mut Io<'_>, out: Option<&str>) -> Result<(), String> {
    let repo = Repo::of(&io.cwd, "export")?;
    let missing = || {
        format!(
            "squeal export: no Squeal store for {}; start a daemon with squeal start",
            repo.root.display()
        )
    };
    if !repo.path.is_file() {
        return Err(missing());
    }
    if crate::status_wait::look::upgrading(&repo.root) {
        return Err("squeal export: results await an upgrade; run squeal start first".into());
    }
    let header = transfer::export_header(&repo.root, io.now as i64)
        .map_err(|why| format!("squeal export: {why}"))?;
    let result = transfer::export_at(&repo.path, &repo.id, &header).map_err(|why| {
        let why = why.to_string();
        if why.starts_with("squeal export:") {
            format!("{why}; wrote nothing")
        } else if why.starts_with("cannot read store.sqlite:") || why == "newer-schema" {
            missing()
        } else {
            format!("squeal export: {why}; wrote nothing")
        }
    })?;
    for warning in text::absolute_lines(&result.absolute) {
        let _ = writeln!(io.stderr, "squeal export: {warning}");
    }
    let short = header["commit"]
        .as_str()
        .and_then(|v| v.get(..8))
        .unwrap_or("unborn");
    let default = format!("squeal-results-{short}.json.gz");
    let file = normalize(&io.cwd.join(out.unwrap_or(&default)));
    let summary = text::exported(&result.counts, &file)?;
    fs::write(&file, gzip(to_string(&result.bundle).as_bytes())).map_err(|e| {
        format!(
            "squeal export: cannot write {}: {}",
            file.display(),
            squeal_policy::node_error(&e, "open", &file)
        )
    })?;
    let _ = writeln!(io.stdout, "{summary}");
    Ok(())
}

fn import(io: &mut Io<'_>, file: &Path, dry_run: bool) -> Result<(), String> {
    let bytes = fs::read(file).map_err(|e| {
        let call = if e.kind() == std::io::ErrorKind::IsADirectory {
            "read"
        } else {
            "open"
        };
        format!(
            "squeal import: cannot read {}: {}",
            file.display(),
            squeal_policy::node_error(&e, call, file)
        )
    })?;
    let refusal = |why: String| format!("squeal import: refuses {}: {why}", file.display());
    let bundle = read_bundle(&bytes).map_err(&refusal)?;
    transfer::validate_import(&bundle).map_err(|e| refusal(e.to_string()))?;
    let repo = Repo::of(&io.cwd, "import")?;
    let hash: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let options = ImportOptions {
        import_id: &hash[..16],
        file_hash: &hash,
        now: io.now as i64,
        dry_run,
    };
    let environment = || {
        transfer::environments_at(&repo.path, &repo.id)
            .map_err(|why| format!("squeal import: cannot open the Squeal store: {why}"))
    };
    // Refuse an unreadable or incompatible store before keeping any files or asking a daemon.
    let before = environment()?;
    if !dry_run {
        // Retention is best effort. A later re-key can fetch the export again.
        let _ = kept::keep(&repo.path, &hash, &bytes);
    }
    let (counts, here) = match daemon::request(&repo, file, options)? {
        Some(done) => done,
        None => local(&repo, &bundle, options)?,
    };
    let local = if dry_run { before } else { environment()? };
    let _ = writeln!(
        io.stdout,
        "{}",
        text::imported(&bundle, &counts, here, dry_run, &local)
    );
    if !dry_run {
        daemon::notify(&repo);
    }
    Ok(())
}

fn local(
    repo: &Repo,
    bundle: &Value,
    options: ImportOptions<'_>,
) -> Result<(transfer::ImportCounts, bool), String> {
    let blobs = bundle["header"]["commit"]
        .as_str()
        .filter(|c| !c.starts_with('-') && !c.contains('\0'))
        .and_then(|c| committed_inputs(&repo.root, c).ok());
    let mut here = Rekeying::new(&repo.id, &repo.root, blobs.as_ref());
    let policy = squeal_policy::load_policy(&repo.root);
    here.inputs = policy.policy.get("inputs");
    let counts = transfer::import_at(&repo.path, bundle, options, &here)
        .map_err(|why| format!("squeal import: {why}"))?;
    Ok((counts, blobs.is_some()))
}
