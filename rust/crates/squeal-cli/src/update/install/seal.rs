//! 0.1.812 has no launch lock. Close its installed entry points before
//! stopping its writers, not after. Both transitions are ordinary journal
//! entries, so either installer can undo them in reverse (032-1161).
use super::{Change, File, Path, quote};

pub(super) fn prepare(changes: &mut Vec<Change>, current: &Path) -> Vec<Change> {
    let mut seals = vec![];
    let mut finish = vec![];
    let until = crate::clock(&|_| None) as u64 / 1000 + 120;
    let pid = std::process::id();
    let exe = quote(&current.join("bin/squeal"));
    changes.retain_mut(|c| {
        let (File(old, mode), File(new, _)) = (&c.before, &c.after) else {
            return true;
        };
        let hook = c.path.ends_with("hooks/run");
        let mut bytes = if new.starts_with(b"#!/bin/sh") && old.starts_with(b"#!/bin/sh") {
            // A kill leaves the previous command usable until current moves,
            // and the new one afterwards, even before journal repair.
            let wait = if hook {
                "exit 0"
            } else {
                "echo 'Squeal is switching versions; try again shortly.' >&2; exit 3"
            };
            let mut body = format!("#!/bin/sh\nif kill -0 {pid} 2>/dev/null && [ \"$(date +%s)\" -lt {until} ]; then {wait}; fi\nif [ -x {exe} ]; then\n").into_bytes();
            body.extend(new);
            body.extend(b"\nexit\nfi\n");
            body
        } else if new.windows(9).any(|s| s == b"spawnSync") && c.path.extension().is_some_and(|s| s == "mjs") {
            format!("if (Date.now()<{until}000) try {{ globalThis.process.kill({pid},0); globalThis.process.exit(0); }} catch {{}}\n").into_bytes()
        } else {
            return true;
        };
        bytes.extend(old);
        let seal = File(bytes, *mode);
        let before = std::mem::replace(&mut c.before, seal.clone());
        seals.push(Change { path: c.path.clone(), before, after: seal });
        if c.path.extension().is_some_and(|s| s == "mjs") {
            return true;
        }
        finish.push(Change {path: c.path.clone(), before: c.before.clone(), after: c.after.clone()});
        false
    });
    changes.extend(finish);
    seals
}
