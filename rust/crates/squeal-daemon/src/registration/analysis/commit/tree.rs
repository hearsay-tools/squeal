use super::*;
use crate::stop_facts::tree::bounded_git;
use squeal_engine::revision::{Disk, Source};

pub(super) struct Side {
    pub committed: HashMap<String, String>,
    pub changed: HashSet<String>,
    pub different: HashSet<String>,
    pub unanswered: HashSet<String>,
    pub environment: Vec<String>,
    pub every: bool,
}

fn git(scratch: &Scratch, input: &Input, argv: &[&str], end: Instant) -> io::Result<Vec<u8>> {
    match bounded_git(scratch, &input.env, end, argv, 16 << 20) {
        Some((0, bytes)) => Ok(bytes),
        Some((code, _)) => Err(io::Error::other(format!(
            "git {} exited with {code}",
            argv[0]
        ))),
        None => Err(io::Error::other(format!(
            "git {} timed out or exceeded the output limit",
            argv[0]
        ))),
    }
}
fn names(raw: &[u8]) -> impl Iterator<Item = &str> {
    raw.split(|b| *b == 0)
        .filter(|r| !r.is_empty())
        .filter_map(|s| str::from_utf8(s).ok())
}
impl Side {
    pub(super) fn read(
        scratch: &Scratch,
        input: &Input,
        head: &str,
        before: Option<&str>,
    ) -> io::Result<Self> {
        let end = Instant::now() + Duration::from_secs(30);
        let tree = git(
            scratch,
            input,
            &["ls-tree", "-r", "-z", "--full-tree", head],
            end,
        )?;
        let mut committed = HashMap::new();
        let mut different = HashSet::new();
        for row in names(&tree) {
            let (meta, path) = row.split_once('\t').ok_or(io::ErrorKind::InvalidData)?;
            let Some((_, blob)) = meta.split_once(" blob ") else {
                continue;
            };
            committed.insert(path.to_owned(), blob.to_owned());
        }
        let changed: HashSet<String> = if let Some(from) = before {
            if !crate::primitives::git_oid(from.as_bytes()) {
                return Err(io::Error::other("invalid old HEAD"));
            }
            names(&git(
                scratch,
                input,
                &[
                    "diff",
                    "--name-only",
                    "--no-renames",
                    "-z",
                    from,
                    head,
                    "--",
                ],
                end,
            )?)
            .map(str::to_owned)
            .collect()
        } else {
            committed.keys().cloned().collect()
        };
        let mut both = vec![];
        let mut absent = false;
        for (path, file) in input.files.iter() {
            match committed.get(path) {
                Some(blob) if blob == &file.blob => continue,
                Some(_) => both.push(path.as_str()),
                None => absent = true,
            }
            different.insert(path.clone());
        }
        if absent {
            let listing = git(
                scratch,
                input,
                &[
                    "ls-files",
                    "--cached",
                    "--others",
                    "--exclude-standard",
                    "-z",
                ],
                end,
            )?;
            let visible: HashSet<_> = names(&listing).collect();
            different.retain(|p| committed.contains_key(p) || visible.contains(p.as_str()));
        }
        let unanswered = converted(scratch, input, both, &committed, &mut different)?;
        Ok(Self {
            committed,
            changed,
            different,
            unanswered,
            environment: vec![],
            every: false,
        })
    }
    pub(super) fn finish(&mut self, e: &WorktreeEngine) {
        let ledger = e.ledger();
        for path in self.committed.keys() {
            if ledger
                .paths()
                .lookup(path.as_bytes())
                .is_some_and(|id| ledger.hash(id) == Content::Absent)
            {
                self.different.insert(path.clone());
            }
        }
        let environment = |paths: &HashSet<String>| {
            // A name in the symmetric difference belonged to at least one
            // side, even when it disappeared from the new tree.
            let env = e.environment_paths(|p| self.committed.contains_key(p) || paths.contains(p)
                // An ignored install can still own a tracked patch tree.
                || ledger.paths().lookup(p.as_bytes()).is_some_and(|id| matches!(ledger.hash(id), Content::Present(_))));
            move |p: &str| {
                env.contains(p) || p.match_indices('/').any(|(i, _)| env.contains(&p[..=i]))
            }
        };
        let differs = environment(&self.different);
        self.environment = self
            .different
            .iter()
            .filter(|path| differs(path))
            .cloned()
            .collect();
        self.environment
            .sort_by(|a, b| squeal_keys::js::compare_utf16(a, b));
        let changed = environment(&self.changed);
        self.every = self.changed.iter().any(|path| changed(path));
    }
}

// Only ask Git about the actual bytes that made the key. Disk reopens each
// parent and never follows a leaf link. Bound both argv and the entire batch.
fn converted(
    scratch: &Scratch,
    input: &Input,
    paths: Vec<&str>,
    committed: &HashMap<String, String>,
    different: &mut HashSet<String>,
) -> io::Result<HashSet<String>> {
    if paths.is_empty() {
        return Ok(HashSet::new());
    }
    let root = input.env.root();
    let mut disk = Disk::new(root, input.format, || 0)?;
    let mut files = vec![];
    let now = epoch()?;
    for p in paths {
        if p.contains('\n')
            || p.starts_with('"')
            || !root.join(p).symlink_metadata().is_ok_and(|s| s.is_file())
        {
            continue;
        }
        let Some(stat) = disk.stat(p.as_bytes()).ok().flatten() else {
            continue;
        };
        if now as f64 - stat.mtime_ms < 2000.
            || disk.hash(p.as_bytes()).ok().flatten().as_ref() != Some(&input.files[p].blob)
        {
            continue;
        }
        files.push((p, stat));
    }
    let mut unanswered = HashSet::new();
    let end = Instant::now() + Duration::from_secs(2);
    let mut rest = files.as_slice();
    while !rest.is_empty() {
        let mut bytes = 0;
        let n = rest
            .iter()
            .take(512)
            .take_while(|(path, _)| {
                bytes += path.len() + 1;
                bytes <= 32768
            })
            .count();
        if n == 0 {
            rest = &rest[1..];
            continue;
        }
        let batch = &rest[..n];
        rest = &rest[n..];
        let mut args = vec!["hash-object", "--"];
        args.extend(batch.iter().map(|(p, _)| *p));
        let output = git(scratch, input, &args, end)
            .ok()
            .and_then(|v| String::from_utf8(v).ok());
        if let Some(text) = output.filter(|t| t.lines().count() == n) {
            for ((p, stat), blob) in batch.iter().zip(text.lines()) {
                if committed[*p] == blob && disk.stat(p.as_bytes()).ok().flatten() == Some(*stat) {
                    different.remove(*p);
                }
            }
        } else {
            unanswered.extend(batch.iter().map(|(p, _)| p.to_string()));
        }
    }
    Ok(unanswered)
}
