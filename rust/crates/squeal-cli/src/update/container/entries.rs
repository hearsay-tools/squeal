use super::{File, Seen, hidden, ours, stat, unescape};
use crate::{
    Io,
    update::{Paths, Result},
};
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};

/// 032-949: a bind mount can give the same entry a completely different
/// name. Only an installed file's identity proves the connection. Keep its
/// host name for the check of entries already switched to native code.
#[derive(Default)]
pub(in crate::update) struct Entries(BTreeMap<File, PathBuf>);

impl Entries {
    pub fn installed(paths: &Paths, io: &Io<'_>) -> Result<Self> {
        let mut files = Self::default();
        if cfg!(target_os = "linux") {
            files.add(paths.launcher.clone())?;
            files.add(paths.native.join("current/bin/squeal"))?;
            // A malformed registry is diagnosed by the forward switch, not by --check or rollback.
            for (tree, _) in paths.plugin_dirs(io).unwrap_or_default() {
                for name in ["bin/squeal", "bin/squeal-launcher", "hooks/run"] {
                    files.add(tree.join(name))?;
                }
                for dir in [tree.join("dist"), tree.join("dist/cli")] {
                    if dir.is_dir() {
                        for entry in fs::read_dir(dir)? {
                            let path = entry?.path();
                            if matches!(
                                path.extension().and_then(OsStr::to_str),
                                Some("mjs" | "js" | "cjs")
                            ) {
                                files.add(path)?;
                            }
                        }
                    }
                }
            }
        }
        Ok(files)
    }

    fn add(&mut self, path: PathBuf) -> io::Result<()> {
        if let Some(file) = ours(&path)? {
            self.0.insert(file, path);
        }
        Ok(())
    }

    pub fn mounted(&self, pid: i64, program: &Path) -> Option<&PathBuf> {
        let proc = PathBuf::from(format!("/proc/{pid}"));
        let path = if program.is_absolute() {
            Seen(proc.join("root")).at(program)
        } else {
            proc.join("cwd").join(program)
        };
        let file = match stat(&path) {
            Err(e) if hidden(&e) && program.is_absolute() => {
                let info = fs::read_to_string(proc.join("mountinfo")).ok()?;
                let (device, source) = mount(&info, program)?;
                let ours = fs::read_to_string("/proc/self/mountinfo").ok()?;
                return self.0.values().find(|entry| {
                    mount(&ours, entry).is_some_and(|(dev, path)| dev == device && path == source)
                });
            }
            known => known.ok()??,
        };
        self.0.get(&file)
    }
}

// Another group hides /proc/PID/root. Match the file by its device and
// path on that device, under the innermost mount on each side.
fn mount<'a>(info: &'a str, path: &Path) -> Option<(&'a str, PathBuf)> {
    let mounts = info.lines().filter_map(|line| {
        let mut fields = line.split(' ');
        let device = fields.nth(2)?;
        let root = fields.next()?;
        let at = unescape(fields.next()?);
        let rest = path.strip_prefix(&at).ok()?;
        Some((at.as_os_str().len(), device, root, rest))
    });
    let (_, device, root, rest) = mounts.max_by_key(|m| m.0)?;
    Some((device, unescape(root).join(rest)))
}
