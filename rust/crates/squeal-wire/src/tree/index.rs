//! Clean SHA-1 shortcut from runner-host/remote/tree.ts. Git status alone
//! does not prove that the bytes on disk match an index blob.

use super::{Tree, entries::stat_file, inside_root};
use std::collections::{HashMap, HashSet};
use std::fs::Metadata;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::time::{Duration, SystemTime};

const RACY_WINDOW: Duration = Duration::from_secs(2);
const ATTRS: [&str; 6] = [
    "eol",
    "text",
    "crlf",
    "filter",
    "ident",
    "working-tree-encoding",
];

pub(super) struct Candidate {
    pub oid: String,
    before: Metadata,
}

impl Candidate {
    pub fn matches(&self, after: &Metadata) -> bool {
        let before = &self.before;
        before.dev() == after.dev()
            && before.ino() == after.ino()
            && before.size() == after.size()
            && before.mode() == after.mode()
            && before.mtime() == after.mtime()
            && before.mtime_nsec() == after.mtime_nsec()
            && before.ctime() == after.ctime()
            && before.ctime_nsec() == after.ctime_nsec()
    }
}

impl Tree<'_> {
    pub(super) fn clean_index(&self, paths: &[String]) -> io::Result<HashMap<String, Candidate>> {
        let mut clean = HashMap::new();
        // An unknown format only costs the shortcut. Hash disk bytes instead.
        if paths.is_empty()
            || self
                .run(&["rev-parse", "--show-object-format"], &[])
                .as_deref()
                .ok()
                != Some(b"sha1\n")
        {
            return Ok(clean);
        }
        let crlf = self.run(&["config", "--get", "core.autocrlf"], &[])?;
        if matches!(
            String::from_utf8_lossy(&crlf)
                .trim()
                .to_ascii_lowercase()
                .as_str(),
            "true" | "input" | "yes" | "on" | "1"
        ) {
            return Ok(clean);
        }
        let start = SystemTime::now();
        let mut before: HashMap<_, _> = paths
            .iter()
            .filter_map(|path| {
                let stat = stat_file(&self.root.join(path))?;
                let age = start.duration_since(stat.modified().ok()?).ok()?;
                (age >= RACY_WINDOW).then_some((path.as_str(), stat))
            })
            .collect();
        if before.is_empty() {
            return Ok(clean);
        }
        let staged = self.run(&["ls-files", "--stage", "-v", "-z"], &[])?;
        let status = self.run(
            &[
                "status",
                "--porcelain=v1",
                "-z",
                "--untracked-files=no",
                "--ignore-submodules=all",
                "--no-renames",
            ],
            &[],
        )?;
        let dirty: HashSet<_> = status
            .split(|&b| b == 0)
            .filter_map(|line| line.get(3..))
            .collect();
        for raw in staged.split(|&b| b == 0) {
            let Some((path, oid, link)) = staged_entry(raw) else {
                continue;
            };
            if dirty.contains(path.as_bytes()) {
                continue;
            }
            if let Some(stat) = before.remove(path)
                && stat.is_symlink() == link
            {
                clean.insert(
                    path.to_owned(),
                    Candidate {
                        oid: oid.to_owned(),
                        before: stat,
                    },
                );
            }
        }
        if !clean.is_empty() {
            self.exclude_converted(&mut clean)?;
        }
        Ok(clean)
    }

    fn exclude_converted(&self, clean: &mut HashMap<String, Candidate>) -> io::Result<()> {
        let mut args = vec!["check-attr", "-z", "--stdin"];
        args.extend(ATTRS);
        let mut input = String::new();
        for name in clean.keys() {
            input.push_str(name);
            input.push('\0');
        }
        let output = self.run(&args, input.as_bytes())?;
        // Every input produces all six triples in order. Never shift a
        // subsequent name into an empty value, or trust a partial answer.
        let mut fields = output.split(|&b| b == 0);
        for name in input.split_terminator('\0') {
            for attr in ATTRS {
                if fields.next() != Some(name.as_bytes()) || fields.next() != Some(attr.as_bytes())
                {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "invalid git check-attr response",
                    ));
                }
                if fields.next() != Some(b"unspecified") {
                    clean.remove(name);
                }
            }
        }
        Ok(())
    }
}

/// The `H` tag excludes assume-unchanged and skip-worktree. Stage 0 only,
/// never conflict stages or gitlinks. A filename can contain its own tabs.
fn staged_entry(raw: &[u8]) -> Option<(&str, &str, bool)> {
    let (meta, path) = str::from_utf8(raw).ok()?.split_once('\t')?;
    let mut fields = meta.strip_prefix("H ")?.split(' ');
    let link = match fields.next()? {
        "120000" => true,
        "100644" | "100755" => false,
        _ => return None,
    };
    let oid = fields.next()?;
    (fields.next()? == "0"
        && oid.len() == 40
        && oid.bytes().all(|b| b.is_ascii_hexdigit())
        && inside_root(path))
    .then_some((path, oid, link))
}
