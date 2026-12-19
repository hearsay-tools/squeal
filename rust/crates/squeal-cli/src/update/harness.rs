//! Only repoint existing installations. All changes, including configuration
//! files and current links, share the launcher's undo record.
use super::{
    Io, Paths, Result,
    bundle::Bundle,
    install::{
        Node::{File, Link},
        Plan, quote,
    },
    variable,
};
use squeal_json::{Value, object, parse, to_string, to_string_pretty};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn config(io: &Io<'_>, key: &str, home: &Path, default: &str) -> Result<PathBuf> {
    let path = variable(io, key).map_or_else(
        || home.join(default),
        |s| match s.strip_prefix("~/") {
            Some(tail) => home.join(tail),
            None => s.into(),
        },
    );
    if !path.is_absolute() {
        return Err(format!("expected absolute {key}").into());
    }
    Ok(path)
}

fn children(parent: &Path) -> Result<Vec<PathBuf>> {
    let mut dirs = vec![];
    if parent.try_exists()? {
        for child in fs::read_dir(parent)? {
            let child = child?;
            if child.file_type()?.is_dir() {
                dirs.push(child.path());
            }
        }
    }
    Ok(dirs)
}
impl Paths {
    pub fn harnesses(&self, io: &Io<'_>, bundle: &Bundle) -> Result<Plan> {
        let mut plan = Plan::new();
        for (harness, key, default) in [
            ("claude-code", "CLAUDE_CONFIG_DIR", ".claude"),
            ("codex", "CODEX_HOME", ".codex"),
        ] {
            let plugins = config(io, key, &self.home, default)?.join("plugins");
            let data = plugins.join("data/squeal-hearsay");
            let mut dirs = children(&plugins.join("cache/hearsay/squeal"))?;
            dirs.extend(children(&data.join("versions"))?);
            dirs.push(data);
            let registry = plugins.join("installed_plugins.json");
            if harness == "claude-code" && registry.try_exists()? {
                let installs = parse(&fs::read_to_string(registry)?)?;
                for entry in installs["plugins"]["squeal@hearsay"]
                    .as_array()
                    .into_iter()
                    .flatten()
                {
                    if let Some(path) = entry["installPath"].as_str().map(PathBuf::from) {
                        if !path.starts_with(&plugins) {
                            return Err(format!(
                                "unexpected Claude plugin path: {}",
                                path.display()
                            )
                            .into());
                        }
                        dirs.push(path);
                    }
                }
            }
            for dir in dirs {
                self.wrappers(&mut plan, &dir, harness)?;
            }
        }
        self.wrappers(
            &mut plan,
            &self.home.join(".gemini/config/plugins/squeal"),
            "antigravity",
        )?;
        for name in ["pi", "opencode"] {
            let base = self.data.join(name);
            if !base.is_dir() {
                continue;
            }
            let dir = base.join(&bundle.version);
            for (file, bytes) in bundle.shims()? {
                if file.starts_with("shims/client/") || file.starts_with(&format!("shims/{name}/"))
                {
                    plan.insert(dir.join(file), File(bytes.to_vec(), 0o644));
                }
            }
            let package = if name == "pi" {
                object! {"name"=>"squeal-pi","type"=>"module","version"=>&bundle.version,"pi"=>object!{"extensions"=>vec!["./shims/pi/index.mjs"]}}
            } else {
                object! {"name"=>"squeal-opencode","type"=>"module","version"=>&bundle.version,"exports"=>object!{"./server"=>"./shims/opencode/index.mjs"}}
            };
            plan.insert(
                dir.join("package.json"),
                File(to_string_pretty(&package).into_bytes(), 0o644),
            );
            plan.insert(dir.join("bin/squeal"), self.launcher_script());
            plan.insert(base.join("current"), Link(bundle.version.clone().into()));
            if name == "pi" {
                let agent = config(io, "PI_CODING_AGENT_DIR", &self.home, ".pi/agent")?;
                register(&mut plan, &agent.join("settings.json"), &base, true)?;
            } else {
                let xdg = config(io, "XDG_CONFIG_HOME", &self.home, ".config")?;
                register(&mut plan, &xdg.join("opencode/opencode.json"), &base, false)?;
            }
        }
        Ok(plan)
    }

    fn wrappers(&self, plan: &mut Plan, dir: &Path, harness: &str) -> Result<()> {
        for name in ["bin/squeal", "bin/squeal-launcher"] {
            let file = dir.join(name);
            if file.try_exists()? {
                plan.insert(file, self.launcher_script());
            }
        }
        let binary = self.native.join("current/bin/squeal");
        let run = dir.join("hooks/run");
        if harness != "codex" && run.try_exists()? {
            // Preserve the installed --if-squeal shell guard, not the Node
            // setup or exec. A host that drops args must never read stdin.
            let original = fs::read_to_string(&run)?;
            let guard = original
                .split_once("# Spec 025 D7:")
                .or_else(|| original.split_once("# Native hook\n"))
                .map_or("#!/bin/sh\n", |(prefix, _)| prefix);
            let script = format!(
                r#"{guard}# Native hook
[ "$#" -gt 0 ] || exit 0
for arg do :; done
case "$arg" in
  *.mjs) event=${{arg##*/}}; exec {} hook {harness} "${{event%.mjs}}" ;;
  *) exit 0 ;;
esac
"#,
                quote(&binary)
            );
            plan.insert(run, File(script.into_bytes(), 0o755));
        }
        if harness == "codex" {
            // Codex trusts the literal Node commands in hooks.json. Keep
            // them unchanged and replace just their adapter entrypoints.
            let exe = to_string(&Value::from(binary.to_str().ok_or("invalid binary path")?));
            for event in [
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
            ] {
                let file = dir.join(format!("dist/{event}.mjs"));
                if file.try_exists()? {
                    let code = format!(
                        "import {{ spawnSync }} from 'node:child_process';\nprocess.exitCode = spawnSync({exe}, ['hook','codex','{event}'], {{stdio:'inherit'}}).status ?? 1;\n"
                    );
                    plan.insert(file, File(code.into_bytes(), 0o644));
                }
            }
        }
        Ok(())
    }
}

// Pi records paths relative to its agent dir (including {source, ...});
// OpenCode uses file: specs, optionally in [spec, options] tuples.
fn register(plan: &mut Plan, path: &Path, base: &Path, pi: bool) -> Result<()> {
    let field = if pi { "packages" } else { "plugin" };
    if pi && !path.try_exists()? {
        return Ok(());
    }
    let config = if path.try_exists()? {
        parse(&fs::read_to_string(path)?)?
    } else {
        object! {}
    };
    let mut obj = config.as_object().ok_or("expected config object")?.clone();
    let items = match obj.get(field) {
        None => vec![],
        Some(v) => v.as_array().ok_or("expected plugin array")?.to_vec(),
    };
    let target = format!(
        "{}{}/current",
        if pi { "" } else { "file:" },
        base.display()
    );
    let mut next = vec![];
    let mut found = false;
    for mut item in items.clone() {
        let source = item.as_str().or_else(|| {
            if pi {
                item["source"].as_str()
            } else {
                item[0].as_str()
            }
        });
        let installed = source.is_some_and(|s| {
            if pi {
                let dir = path.parent().unwrap().join(s);
                dir.parent().and_then(|d| d.canonicalize().ok()).as_deref() == Some(base)
            } else {
                s.strip_prefix("file:").and_then(|p| Path::new(p).parent()) == Some(base)
            }
        });
        if installed {
            if found {
                continue;
            }
            found = true;
            match &mut item {
                Value::Object(o) => o.insert("source", target.clone()),
                Value::Array(a) => a[0] = target.clone().into(),
                _ => item = target.clone().into(),
            }
        }
        next.push(item);
    }
    if !found && !pi {
        next.push(target.into());
    }
    if items != next {
        obj.insert(field, next);
        plan.insert(
            path.to_owned(),
            File(
                format!("{}\n", to_string_pretty(&Value::Object(obj))).into_bytes(),
                0o600,
            ),
        );
    }
    Ok(())
}
