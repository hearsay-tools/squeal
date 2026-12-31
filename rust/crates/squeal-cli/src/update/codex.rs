//! Codex hashes its plugin folder and renews it at any marketplace commit
//! (032-987). Leave it as shipped where its adapter hands over by itself: it
//! loads `dist/runtime.mjs` of the selected runtime from Codex's data folder,
//! which Codex neither hashes nor renews. Mirrors install.sh, byte for byte.
use super::{
    Result,
    bundle::digest,
    harness::children,
    install::{
        Node::{self, File, Missing},
        Plan,
        Target::{CodexRuntime, Restore},
    },
};
use squeal_json::{Value, parse, to_string};
use std::{
    collections::BTreeSet,
    ffi::OsString,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

pub(super) const EVENTS: [&str; 10] = [
    "session-start",
    "session-end",
    "user-prompt-submit",
    "pre-tool-use",
    "post-tool-use",
    "stop",
    "stop-slow",
    "interrupt",
    "subagent-start",
    "subagent-stop",
];
const RUNTIME: &str = "dist/runtime.mjs";
pub(super) const APPROVE: &str = "Codex runs Squeal's hooks after you approve them once more: start codex and enter /hooks. Later updates keep them.";

/// The data folder of the plugin folder `dir`; none for any other folder.
fn data(dir: &Path) -> Option<PathBuf> {
    let cache = dir.parent()?;
    let plugins = cache.ancestors().nth(3)?;
    (cache == plugins.join("cache/hearsay/squeal")).then(|| plugins.join("data/squeal-hearsay"))
}

fn runtime(binary: &Path) -> Result<Node> {
    let exe = to_string(&Value::from(binary.to_str().ok_or("invalid binary path")?));
    let code = format!(
        r"// Written by Squeal's native installation, which puts the original back on rollback.
import {{ spawnSync }} from 'node:child_process';
export async function runRuntimeHook(name, stdin, env) {{
  process.exitCode = spawnSync({exe}, ['hook', 'codex', name], {{
    input: stdin,
    env: {{ ...env, PLUGIN_ROOT: env.SQUEAL_ADAPTER_ROOT }},
    stdio: ['pipe', 'inherit', 'inherit'],
  }}).status ?? 1;
}}
"
    );
    Ok(File(code.into_bytes(), 0o644))
}

fn json(path: &Path) -> Option<Value> {
    parse(&fs::read_to_string(path).ok()?).ok()
}

fn version(value: &Value) -> Option<(String, [u64; 3])> {
    let text = value["version"].as_str()?;
    let mut parts = text.split('.');
    let mut next = || {
        parts
            .next()
            .filter(|p| p.bytes().all(|b| b.is_ascii_digit()))?
            .parse()
            .ok()
    };
    let order = [next()?, next()?, next()?];
    parts.next().is_none().then(|| (text.into(), order))
}

/// The adapter's own choice for a new session: the selected runtime, unless
/// it is incomplete or older than the plugin's seed.
fn selected(dir: &Path, data: &Path) -> Option<PathBuf> {
    let (_, seed) = version(&json(&dir.join("seed/runtime.json"))?)?;
    let (name, current) = version(&json(&data.join("runtime/current.json"))?)?;
    let root = data.join("versions").join(&name);
    let manifest = json(&root.join("runtime.json"))?;
    let files = manifest["files"].as_object()?;
    let regular = |file: &str| {
        root.join(file)
            .symlink_metadata()
            .is_ok_and(|m| m.is_file())
    };
    (seed <= current
        && manifest["version"].as_str() == Some(name.as_str())
        && files.get(RUNTIME).is_some()
        && files
            .iter()
            .all(|(file, _)| file.as_str().is_some_and(regular)))
    .then_some(root)
}

/// A plugin whose hooks never ran has no runtime to put ours in. Publish its
/// seed, as its adapter does at the first hook (spec 002 D9). It stays after a
/// rollback: stable's first hook would have made the same.
pub(super) fn seed(dir: &Path) -> Result<()> {
    let from = dir.join("seed");
    let (Some(data), Some(manifest)) = (data(dir), json(&from.join("runtime.json"))) else {
        return Ok(());
    };
    let chosen = data.join("runtime/current.json");
    let (Some((name, _)), Some(listed)) = (version(&manifest), manifest["files"].as_object())
    else {
        return Ok(());
    };
    if Node::read(&chosen)? != Missing {
        return Ok(());
    }
    let mut files = vec![];
    for (file, entry) in listed.iter() {
        let (Some(file), Some(mode)) = (file.as_str(), entry["mode"].as_i64()) else {
            return Ok(());
        };
        match Node::read(&from.join(file))? {
            File(bytes, _) if entry["sha256"].as_str() == Some(&digest(&bytes)) => {
                files.push((file, File(bytes, mode as u32 & 0o777)));
            }
            _ => return Ok(()),
        }
    }
    files.push((
        "runtime.json",
        File(fs::read(from.join("runtime.json"))?, 0o644),
    ));
    let root = data.join("versions").join(&name);
    // Refuses a link on the way.
    Node::read(&root.join(RUNTIME))?;
    if !root.try_exists()? {
        let versions = data.join("versions");
        fs::create_dir_all(&versions)?;
        let stage = tempfile::Builder::new()
            .prefix(".squeal-")
            .tempdir_in(&versions)?;
        for (file, node) in files {
            node.replace(&stage.path().join(file))?;
        }
        fs::set_permissions(stage.path(), fs::Permissions::from_mode(0o755))?;
        fs::rename(stage.path(), &root)?;
    }
    let record = format!("{{\"schema\":1,\"version\":\"{name}\"}}\n");
    File(record.into_bytes(), 0o644).replace(&chosen)
}

/// Stable's own rule for what it must keep: the current runtime, and each that
/// a session holds. Any other goes on rollback, without a copy (032-1229).
fn used(data: &Path) -> Result<BTreeSet<OsString>> {
    let mut files = vec![data.join("runtime/current.json")];
    let held = data.join("runtime/sessions");
    if held.is_dir() {
        for pin in fs::read_dir(held)? {
            files.push(pin?.path());
        }
    }
    let name = |path: &PathBuf| Some(json(path)?["version"].as_str()?.into());
    Ok(files.iter().filter_map(name).collect())
}

/// Plans the plugin folder `dir`; false where its adapter does not hand over.
pub(super) fn plan(plan: &mut Plan, dir: &Path, binary: &Path) -> Result<bool> {
    let Some(data) = data(dir) else {
        return Ok(false);
    };
    let Some(selected) = selected(dir, &data) else {
        return Ok(false);
    };
    let native = runtime(binary)?;
    let used = used(&data)?;
    // A session keeps the runtime it started with: every tree gets ours.
    for root in children(&data.join("versions"))? {
        let path = root.join(RUNTIME);
        let shipped = json(&root.join("runtime.json"))
            .and_then(|m| Some(m["files"][RUNTIME]["sha256"].as_str()?.to_owned()));
        let known = match Node::read(&path)? {
            Missing => continue,
            node if node == native => true,
            File(bytes, _) => shipped == Some(digest(&bytes)),
            Node::Link(_) => false,
        };
        plan.insert(
            path,
            CodexRuntime {
                native: native.clone(),
                known,
                selected: root == selected,
                used: root.file_name().is_some_and(|v| used.contains(v)),
            },
        );
    }
    // The files that earlier betas wrote here go back to Codex's own.
    let files = EVENTS.iter().map(|event| format!("dist/{event}.mjs"));
    for file in files.chain(["bin/squeal".into(), "bin/squeal-launcher".into()]) {
        plan.insert(dir.join(file), Restore);
    }
    Ok(true)
}

/// Whether the adapter in `file`'s plugin folder runs only the native
/// program: every runtime a session can have started with is ours.
pub(super) fn settled(file: &Path, binary: &Path) -> Result<bool> {
    let Some(data) = file.ancestors().nth(2).and_then(data) else {
        return Ok(false);
    };
    let native = runtime(binary)?;
    for root in children(&data.join("versions"))? {
        let node = Node::read(&root.join(RUNTIME))?;
        if node != Missing && node != native {
            return Ok(false);
        }
    }
    Ok(true)
}
