//! Only repoint existing installations. All changes, including configuration
//! files and current links, share the launcher's undo record.
use super::{
    Io, Paths, Result,
    bundle::Bundle,
    codex,
    install::{
        Node::{File, Link},
        Plan,
        Target::{CodexLauncher, Launcher, Write},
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

pub(super) fn children(parent: &Path) -> Result<Vec<PathBuf>> {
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
    /// Every plugin directory whose hooks and launchers the switch replaces,
    /// with its harness. The loaded-writer scan (032-446) reads the same list.
    pub(super) fn plugin_dirs(&self, io: &Io<'_>) -> Result<Vec<(PathBuf, &'static str)>> {
        self.plugin_paths(io, &mut vec![])
    }

    // Only the plugins root may be a shared link. Operate on real directories
    // once, but check running commands under every spelling (032-446).
    pub(super) fn plugin_paths(
        &self,
        io: &Io<'_>,
        aliases: &mut Vec<PathBuf>,
    ) -> Result<Vec<(PathBuf, &'static str)>> {
        let mut all = vec![];
        for (harness, key, default) in [
            ("claude-code", "CLAUDE_CONFIG_DIR", ".claude"),
            ("codex", "CODEX_HOME", ".codex"),
        ] {
            let named = config(io, key, &self.home, default)?.join("plugins");
            let plugins = if harness == "claude-code" && named.try_exists()? {
                named.canonicalize()?
            } else {
                named.clone()
            };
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
                    if let Some(path) = entry["installPath"].as_str().map(PathBuf::from)
                        && path.is_absolute()
                        && path.try_exists()?
                    {
                        let real = path.canonicalize()?;
                        if real != plugins && real.starts_with(&plugins) {
                            aliases.push(path);
                            dirs.push(real);
                        }
                    }
                }
            }
            dirs.sort();
            dirs.dedup();
            if named != plugins {
                aliases.extend(dirs.iter().filter_map(|dir| {
                    dir.strip_prefix(&plugins).ok().map(|tail| named.join(tail))
                }));
            }
            all.extend(dirs.into_iter().map(|dir| (dir, harness)));
        }
        let agy_data = self.home.join(".gemini/antigravity-cli/plugin_data/squeal");
        let mut dirs = children(&agy_data.join("versions"))?;
        dirs.push(agy_data);
        dirs.push(self.home.join(".gemini/config/plugins/squeal"));
        all.extend(dirs.into_iter().map(|dir| (dir, "antigravity")));
        Ok(all)
    }

    pub fn harnesses(&self, io: &Io<'_>, bundle: &Bundle) -> Result<Plan> {
        let mut plan = Plan::new();
        for (dir, harness) in self.plugin_dirs(io)? {
            if harness == "codex" {
                codex::seed(&dir)?;
            }
        }
        for (dir, harness) in self.plugin_dirs(io)? {
            self.wrappers(&mut plan, &dir, harness)?;
        }
        for name in ["pi", "opencode"] {
            let base = self.data.join(name);
            if !base.is_dir() {
                continue;
            }
            let dir = base.join(&bundle.version);
            for (file, bytes) in bundle.shims()? {
                if file.starts_with("shims/client/") || file.starts_with(&format!("shims/{name}/"))
                {
                    plan.insert(dir.join(file), Write(File(bytes.to_vec(), 0o644)));
                }
            }
            let entry = entry(name, &self.native.join("current/bin/squeal"), &dir)?;
            plan.insert(
                dir.join("entry.mjs"),
                Write(File(entry.into_bytes(), 0o644)),
            );
            let package = if name == "pi" {
                object! {"name"=>"squeal-pi","type"=>"module","version"=>&bundle.version,"main"=>"./entry.mjs","pi"=>object!{"extensions"=>vec!["./entry.mjs"]}}
            } else {
                object! {"name"=>"squeal-opencode","type"=>"module","version"=>&bundle.version,"main"=>"./entry.mjs","exports"=>object!{"./server"=>"./entry.mjs"}}
            };
            plan.insert(
                dir.join("package.json"),
                Write(File(to_string_pretty(&package).into_bytes(), 0o644)),
            );
            plan.insert(dir.join("bin/squeal"), Launcher);
            plan.insert(
                base.join("current"),
                Write(Link(bundle.version.clone().into())),
            );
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

    pub(super) fn wrappers(&self, plan: &mut Plan, dir: &Path, harness: &str) -> Result<()> {
        let binary = self.native.join("current/bin/squeal");
        if harness == "codex" && codex::plan(plan, dir, &binary)? {
            return Ok(());
        }
        for name in ["bin/squeal", "bin/squeal-launcher"] {
            let file = dir.join(name);
            if file.try_exists()? {
                let target = if harness == "codex" {
                    CodexLauncher
                } else {
                    Launcher
                };
                plan.insert(file, target);
            }
        }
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
  *.mjs) event=${{arg##*/}}; set -- hook {harness} "${{event%.mjs}}" ;;
  *) exit 0 ;;
esac
{}"#,
                self.native_exec()
            );
            plan.insert(run, Write(File(script.into_bytes(), 0o755)));
        }
        if harness == "codex" {
            // Codex trusts the literal Node commands in hooks.json. Keep
            // them unchanged and replace just their adapter entrypoints. It
            // hashes these files too: a change here makes every user approve
            // the hooks again (test/fixtures/codex-trusted/README.md).
            let exe = to_string(&Value::from(binary.to_str().ok_or("invalid binary path")?));
            for event in codex::EVENTS {
                let file = dir.join(format!("dist/{event}.mjs"));
                if file.try_exists()? {
                    let code = format!(
                        "import {{ spawnSync }} from 'node:child_process';\nprocess.exitCode = spawnSync({exe}, ['hook','codex','{event}'], {{stdio:'inherit'}}).status ?? 1;\n"
                    );
                    plan.insert(file, Write(File(code.into_bytes(), 0o644)));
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
            Write(File(
                format!("{}\n", to_string_pretty(&Value::Object(obj))).into_bytes(),
                0o600,
            )),
        );
    }
    Ok(())
}

// Keep the verified bundle's factories untouched. Only the installed package
// knows the trusted executable and the bin directory exposed to the host.
// Phased bind (032-384/385): exit 0 `null` is a confirmed opt-out, a
// nonzero exit is unavailable for now. Phase `end` never starts validation.
fn entry(name: &str, bin: &Path, dir: &Path) -> Result<String> {
    let quote = |p: &Path| -> Result<_> {
        Ok(to_string(&Value::from(
            p.to_str().ok_or("invalid shim path")?,
        )))
    };
    let mut code = format!(
        r#"import {{ execFile }} from "node:child_process";
import {{ promisify }} from "node:util";
const run = promisify(execFile);
const bin = {};
"#,
        quote(bin)?
    );
    if name == "pi" {
        code.push_str(
            r#"import { squealExtension } from "./shims/pi/index.mjs";
export default squealExtension(async ({ cwd, phase, by, signal }) => {
  const timeout = Math.max(100, Math.min(2000, by - Date.now()));
  try {
    const { stdout } = await run(bin, ["hook", "bind", "pi", "--phase", phase, cwd], {
      timeout, signal, encoding: "utf8",
    });
    const facts = JSON.parse(stdout);
    return facts ? { ...facts, process: [process.pid] } : null;
  } catch {
    return null;
  }
});
"#,
        );
    } else {
        code.push_str(&format!("const binDir = {};\n", quote(&dir.join("bin"))?));
        code.push_str(
            r#"import { squealPlugin } from "./shims/opencode/index.mjs";
async function bind(target, phase, timeout, signal) {
  const { stdout } = await run(bin, ["hook", "bind", "opencode", "--phase", phase, target], {
    timeout, signal, encoding: "utf8",
  });
  const binding = JSON.parse(stdout);
  return binding ? { ...binding, process: [process.pid] } : null;
}
export default {
  id: "squeal",
  async server(input) {
    const target = input?.directory || input?.worktree;
    if (!target) return {};
    let binding;
    try {
      binding = await bind(target, "prepare", 2000);
      if (binding === null) return {};
    } catch {
      binding = undefined; // Unavailable now: the next safe boundary resolves.
    }
    const resolve = async ({ phase, by, signal }) => {
      try {
        return await bind(target, phase, Math.max(100, Math.min(2000, by - Date.now())), signal);
      } catch {
        return null;
      }
    };
    try {
      return await squealPlugin({
        directory: input.directory, worktree: input.worktree, bin: binDir,
        binding, resolve, path: process.env.PATH ?? "",
      })(input);
    } catch {
      return {};
    }
  },
};
"#,
        );
    }
    Ok(code)
}
