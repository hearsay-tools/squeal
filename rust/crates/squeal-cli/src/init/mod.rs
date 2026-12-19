//! Project-only setup. Harness installations are owned by the harnesses.
pub(crate) mod codex;
pub(crate) mod seed;
use crate::{
    Io,
    setup::{
        self,
        args::{INIT_USAGE, choices},
        harnesses, read_json,
    },
};
use squeal_json::{Object, Value, object, to_string_pretty};
use squeal_policy::POLICY_FILE;
use std::{fs, path::Path};

pub fn run(args: &[String], io: &mut Io<'_>) -> u8 {
    let mut c = match choices(args, false) {
        Ok(c) => c,
        Err(e) => {
            let _ = write!(
                io.stderr,
                "squeal init: takes no arguments but those below; {e}\n\n{INIT_USAGE}"
            );
            return 2;
        }
    };
    if c.launcher {
        if c.any() {
            let _ = write!(
                io.stderr,
                "squeal init: the setup choices and --print-launcher-config are separate commands\n\n{INIT_USAGE}"
            );
            return 2;
        }
        return codex::launcher(io);
    }
    let Some(root) = setup::root(io, "init") else {
        return 1;
    };
    if c.any() {
        return setup::apply(&root, &mut c, io, false);
    }
    harness(&root, &c.harnesses[0], c.trust, c.yes, io)
}

pub(crate) fn harness(root: &Path, h: &str, trust: bool, yes: bool, io: &mut Io<'_>) -> u8 {
    match initialize(root, h, io) {
        Ok(lines) => {
            for line in lines {
                let _ = writeln!(io.stdout, "{line}");
            }
        }
        Err(e) => {
            let _ = writeln!(io.stderr, "squeal init: {e}; nothing changed");
            return 1;
        }
    }
    if h == "codex" && trust {
        codex::trust(root, yes, io)
    } else {
        0
    }
}

fn initialize(root: &Path, h: &str, io: &Io<'_>) -> Result<Vec<String>, String> {
    let claude = h == "claude-code";
    let path = root.join(POLICY_FILE);
    let create = !path.exists();
    let suggest = claude
        && !create
        && read_json(&path)
            .as_object()
            .is_some_and(|o| o.get("nodeTest").is_none());
    let mut lines = vec![format!(
        "squeal init: {} {POLICY_FILE}",
        if create { "wrote" } else { "kept" }
    )];
    let seed = if create || suggest {
        match seed::read(root) {
            Ok(seed) => seed,
            Err(e) if suggest => {
                lines.push(format!(
                    "squeal init: could not read package.json scripts to suggest nodeTest: {e}"
                ));
                seed::Seed::default()
            }
            Err(e) => return Err(format!("could not read package.json scripts: {e}")),
        }
    } else {
        seed::Seed::default()
    };
    for note in seed.notes {
        if !suggest || !note.starts_with("seeded nodeTest project") {
            lines.push(if claude {
                format!("squeal init: {note}")
            } else {
                note
            });
        }
    }
    let config = if seed.projects.is_empty() {
        object! {}
    } else {
        object! {"nodeTest"=>&seed.projects}
    };
    let mut migrated = false;
    let settings = root.join(".claude/settings.json");
    let mut restore = None;
    if claude {
        let before = if settings.exists() {
            Some(
                fs::read_to_string(&settings)
                    .map_err(|e| format!("could not read {}: {e}", settings.display()))?,
            )
        } else {
            None
        };
        let mut next = match before.as_deref() {
            None => Object::new(),
            Some(text) => squeal_json::parse(text)
                .ok()
                .and_then(|v| v.as_object().cloned())
                .ok_or_else(|| format!("{} is not a JSON object", settings.display()))?,
        };
        migrated = edit_settings(&mut next, &settings, &mut lines)?;
        let text = formatted(&next.into(), before.as_deref().unwrap_or_default());
        if before.as_deref() != Some(&text) {
            let dir = root.join(".claude");
            if dir.is_symlink() || settings.is_symlink() {
                return Err(format!("refusing symlink at {}", settings.display()));
            }
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            setup::write_file(&settings, &text)?;
            restore = Some(before);
        }
    }
    if create {
        use std::io::Write;
        let result = fs::File::create_new(&path).and_then(|mut file| {
            writeln!(file, "{}", to_string_pretty(&config)).inspect_err(|_| {
                let _ = fs::remove_file(&path);
            })
        });
        if let Err(e) = result {
            if let Some(old) = restore {
                match old {
                    Some(t) => setup::write_file(&settings, &t)?,
                    None => fs::remove_file(settings).map_err(|e| e.to_string())?,
                }
            }
            return Err(format!("could not write {}: {e}", path.display()));
        }
    }
    if suggest && !seed.projects.is_empty() {
        lines.push(
            "squeal.config.json has no nodeTest; to validate these node:test suites, add:".into(),
        );
        lines.push(to_string_pretty(&config));
    }
    if !seed.templates.is_empty() {
        lines.push("nodeTest entries to complete by hand:".into());
        lines.push(to_string_pretty(&seed.templates.into()));
    }
    match h {
        "claude-code" => {
            lines.push("Each collaborator installs the plugin once: claude plugin install squeal@hearsay --scope project".into());
            if migrated {
                lines.push("Each collaborator who installed squeal@squeal removes it: claude plugin uninstall squeal@squeal --scope project, then claude plugin marketplace remove squeal".into());
            }
        }
        "codex" => {
            if harnesses::codex(io).is_null() {
                lines.push(
                    "Each user installs the Codex plugin once; Codex writes its own config:".into(),
                );
                lines.extend(harnesses::CODEX.map(|s| format!("  {s}")));
            }
            lines.push("Then trust its hooks once: open the Codex TUI, run /hooks and trust the hooks of squeal@hearsay. Codex skips untrusted hooks silently.".into());
        }
        _ => {
            let plugin = harnesses::antigravity(io);
            if plugin.is_null() {
                lines.push(format!("Each user installs the Antigravity plugin once; Antigravity writes its own config:\n  {}",harnesses::AGY));
            } else if plugin["disabled"].as_bool() == Some(true) {
                lines.push(format!(
                    "Antigravity has the plugin {}, but {}.",
                    setup::s(&plugin["version"]),
                    harnesses::DISABLED
                ));
            }
        }
    }
    Ok(lines)
}

fn edit_settings(next: &mut Object, path: &Path, lines: &mut Vec<String>) -> Result<bool, String> {
    let mut migrated = false;
    for (key, old, label) in [
        (
            "extraKnownMarketplaces",
            "squeal",
            "the previous squeal marketplace",
        ),
        (
            "enabledPlugins",
            "squeal@squeal",
            "the previous squeal@squeal",
        ),
    ] {
        let Some(v) = next.get(key).filter(|v| !v.is_null()) else {
            continue;
        };
        let map = v
            .as_object()
            .ok_or_else(|| format!("{key} in {} is not an object", path.display()))?;
        if map.get(old).is_some() {
            migrated = true;
            let kept = map
                .iter()
                .filter(|(k, _)| *k != old)
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect::<Object>();
            next.insert(key, kept);
            lines.push(format!(
                "squeal init: removed {label} from .claude/settings.json"
            ));
        }
    }
    let mut markets = next
        .get("extraKnownMarketplaces")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut plugins = next
        .get("enabledPlugins")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if markets.get("hearsay").is_none() {
        markets.insert(
            "hearsay",
            object! {"source"=>object!{"source"=>"github","repo"=>"hearsay-tools/marketplace"}},
        );
        next.insert("extraKnownMarketplaces", markets);
        lines.push("squeal init: added the hearsay marketplace to .claude/settings.json".into());
    } else {
        lines.push(
            "squeal init: kept the hearsay marketplace entry in .claude/settings.json".into(),
        );
    }
    if plugins.get("squeal@hearsay").and_then(Value::as_bool) != Some(true) {
        plugins.insert("squeal@hearsay", true);
        next.insert("enabledPlugins", plugins);
        lines.push("squeal init: enabled squeal@hearsay in .claude/settings.json".into());
    } else {
        lines.push("squeal init: .claude/settings.json already enables squeal@hearsay".into());
    }
    Ok(migrated)
}

pub(crate) fn formatted(v: &Value, before: &str) -> String {
    let indent = before
        .lines()
        .find_map(|l| {
            let i = l.find('"')?;
            (i > 0 && l[..i].trim_matches([' ', '\t']).is_empty()).then(|| &l[..i.min(10)])
        })
        .unwrap_or("  ");
    let mut out = String::new();
    for line in to_string_pretty(v).lines() {
        let trimmed = line.trim_start();
        out.push_str(&indent.repeat((line.len() - trimmed.len()) / 2));
        out.push_str(trimmed);
        out.push('\n');
    }
    out
}
