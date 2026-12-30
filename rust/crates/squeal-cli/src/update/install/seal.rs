//! 0.1.812 has no launch lock. Close its installed entry points before
//! stopping its writers. The journal undoes both changes in reverse. Even
//! before repair, a killed switch leaves each command on the side selected
//! by `current`. The deadline covers zombies and recycled PIDs (032-1161).
use super::{Change, Engine, File, Path, STANDARD, Value, quote, to_string};

pub(super) fn prepare(changes: &mut Vec<Change>, current: &Path) -> Vec<Change> {
    let mut seals = vec![];
    let mut finish = vec![];
    let until = crate::clock(&|_| None) as u64 / 1000 + 120;
    let pid = std::process::id();
    let bin = current.join("bin/squeal");
    for mut c in std::mem::take(changes) {
        let (File(old, mode), File(new, _)) = (&c.before, &c.after) else {
            changes.push(c);
            continue;
        };
        let mut bytes = if new.starts_with(b"#!/bin/sh") && old.starts_with(b"#!/bin/sh") {
            let wait = if c.path.ends_with("hooks/run") {
                "exit 0"
            } else {
                "echo 'Squeal is switching versions; try again shortly.' >&2; exit 3"
            };
            let exe = quote(&bin);
            let mut body = format!("#!/bin/sh\nif kill -0 {pid} 2>/dev/null && [ \"$(date +%s)\" -lt {until} ]; then {wait}; fi\nif [ -x {exe} ]; then\n").into_bytes();
            body.extend(new);
            body.extend(b"\nexit\nfi\n");
            body
        } else if c.path.extension().is_some_and(|s| s == "mjs")
            && new.windows(9).any(|s| s == b"spawnSync")
        {
            let exe = to_string(&Value::from(bin.to_string_lossy().as_ref()));
            let load = format!(
                "await import('data:text/javascript;base64,{}')",
                STANDARD.encode(new)
            );
            let call = if c.path.ends_with("dist/runtime.mjs") {
                format!("runRuntimeHook = ({load}).runRuntimeHook")
            } else {
                format!("{load}; globalThis.process.exit()")
            };
            format!("if (Date.now()<{until}000) try {{ globalThis.process.kill({pid},0); globalThis.process.exit(0); }} catch {{}}\nif (globalThis.process.getBuiltinModule('fs').existsSync({exe})) {{ {call} }}\n").into_bytes()
        } else {
            changes.push(c);
            continue;
        };
        bytes.extend(old);
        let seal = File(bytes, *mode);
        let before = std::mem::replace(&mut c.before, seal.clone());
        seals.push(Change {
            path: c.path.clone(),
            before,
            after: seal,
        });
        finish.push(c);
    }
    changes.extend(finish);
    seals
}
