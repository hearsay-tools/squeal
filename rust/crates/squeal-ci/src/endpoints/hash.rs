use crate::{
    git_names::{byte_names, decoded_name, git, git_bytes, ignored_tops, kept_tops, text_name},
    withheld::strings,
};
use squeal_json::{Value, number, object};
use squeal_keys::{
    files::{ABSENT_LISTING, GitEntry, ObjectFormat, blob_hash, git_entry_hash, names_hash},
    js::{sorted_unique, stat_ms},
};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, Metadata},
    io::Read,
    os::unix::fs::MetadataExt,
    path::{Component, Path},
};

pub fn committed_inputs(root: &Path, commit: &str) -> Result<HashMap<String, String>, String> {
    tree_inputs(root, commit, View::Lookup)
}

// A lookup must never certify a literal U+FFFD using an unrelated raw path.
// The part protocol, on the other hand, reports the decoded paths Node probes
// (including a stable null for a raw name absent under its decoded spelling).
#[derive(Clone, Copy)]
enum View {
    Lookup,
    Recording,
}
impl View {
    fn path(self, bytes: &[u8]) -> Option<String> {
        match self {
            Self::Lookup => text_name(bytes).map(str::to_owned),
            Self::Recording => Some(decoded_name(bytes)),
        }
    }
}

fn tree_inputs(root: &Path, commit: &str, view: View) -> Result<HashMap<String, String>, String> {
    let out = git_bytes(root, &["ls-tree", "-r", "-z", "--full-tree", commit])?;
    decode(&out, view)
}
/// The same lookup from a daemon's cancellable `git ls-tree -r -z --full-tree`.
pub fn blobs_of(out: &[u8]) -> Result<HashMap<String, String>, String> {
    decode(out, View::Lookup)
}
fn decode(out: &[u8], view: View) -> Result<HashMap<String, String>, String> {
    let mut blobs = HashMap::new();
    let mut names = HashMap::<String, HashSet<&[u8]>>::new();
    for entry in byte_names(out) {
        let tab = entry
            .iter()
            .position(|&b| b == b'\t')
            .ok_or("invalid git tree entry")?;
        let meta = text_name(&entry[..tab]).ok_or("invalid git tree metadata")?;
        let path = &entry[tab + 1..];
        let mut fields = meta.split(' ').skip(1);
        if fields.next() == Some("blob")
            && let Some(key) = view.path(path)
        {
            blobs.insert(key, fields.next().ok_or("missing git blob")?.to_owned());
        }
        // Even a non-UTF-8 leaf contributes to its parent listing. Only decode
        // the immediate child name for the JS names hash, not the lookup key.
        let mut child = path;
        loop {
            let (dir, name) = child
                .iter()
                .rposition(|&b| b == b'/')
                .map_or((b"".as_slice(), child), |i| (&child[..i], &child[i + 1..]));
            if let Some(key) = view.path(dir)
                && !names.entry(key).or_default().insert(name)
            {
                break;
            }
            if dir.is_empty() {
                break;
            }
            child = dir;
        }
    }
    for (dir, set) in names {
        let mut children = set.into_iter().map(decoded_name).collect::<Vec<_>>();
        // Node constructs its endpoint listing from a Set of decoded names.
        // For byte-exact lookups retain both entries, as readdir does.
        if matches!(view, View::Recording) && children.iter().any(|s| s.contains('\u{fffd}')) {
            children.sort_unstable();
            children.dedup();
        }
        blobs.insert(
            if dir.is_empty() {
                "./".into()
            } else {
                format!("{dir}/")
            },
            names_hash(&children),
        );
    }
    Ok(blobs)
}
fn signature(m: &Metadata) -> String {
    format!(
        "{}:{}:{}:{}:{}",
        number(m.dev() as f64),
        number(m.ino() as f64),
        m.size(),
        number(stat_ms(m.mtime(), m.mtime_nsec())),
        number(stat_ms(m.ctime(), m.ctime_nsec()))
    )
}
fn read_file(
    path: &Path,
    format: ObjectFormat,
) -> std::io::Result<(Option<String>, Option<String>)> {
    let m = fs::symlink_metadata(path)?;
    if m.is_symlink() {
        return Ok((
            Some(blob_hash(
                fs::read_link(path)?.as_os_str().as_encoded_bytes(),
                format,
            )),
            None,
        ));
    }
    if !m.is_file() {
        return Ok((None, None));
    }
    let mut file = fs::File::open(path)?;
    let before = signature(&file.metadata()?);
    let mut data = vec![];
    file.read_to_end(&mut data)?;
    let same = signature(&file.metadata()?) == before;
    Ok((Some(blob_hash(&data, format)), same.then_some(before)))
}
pub fn here(
    root: &Path,
    p: &str,
    format: ObjectFormat,
) -> Result<(Option<String>, Option<String>), String> {
    if Path::new(p).components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err(format!("not a worktree path: {p}"));
    }
    let path = root.join(p);
    if p.ends_with('/') {
        // 032-910: in the checkout itself as the commit has them.
        let top = p == "./";
        let name = |e: fs::DirEntry| {
            let folder = top && e.file_type()?.is_dir();
            let name = e.file_name().to_string_lossy().into_owned();
            Ok(if folder { name + "/" } else { name })
        };
        let names = fs::read_dir(path).and_then(|d| {
            d.map(|e| name(e?))
                .collect::<Result<Vec<_>, std::io::Error>>()
        });
        let names = match names {
            Ok(names) if top => {
                let ignored = ignored_tops(root, &names)?;
                Ok(kept_tops(names, &ignored))
            }
            names => names,
        };
        return Ok((
            Some(
                names
                    .map(|v| names_hash(&v))
                    .unwrap_or_else(|_| ABSENT_LISTING.into()),
            ),
            None,
        ));
    }
    if p == ".git" {
        return Ok((
            git_entry_hash(fs::metadata(path).ok().map(|m| {
                if m.is_dir() {
                    GitEntry::Directory
                } else {
                    GitEntry::File
                }
            })),
            None,
        ));
    }
    match read_file(&path, format) {
        Ok(v) => Ok(v),
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            Ok((None, None))
        }
        Err(e) => Err(format!("{p}: {e}")),
    }
}
pub fn object_format(root: &Path) -> Result<ObjectFormat, String> {
    Ok(
        if git(root, &["rev-parse", "--show-object-format"])? == "sha256" {
            ObjectFormat::Sha256
        } else {
            ObjectFormat::Sha1
        },
    )
}

pub(super) fn hash_end(
    root: &Path,
    work: &Value,
    send: impl Fn(Value) -> Result<(), String>,
) -> Result<Value, String> {
    let format = object_format(root)?;
    let mut commit = String::new();
    let mut paths = strings(&work["paths"]);
    let mut committed = None;
    if let Some(expected) = work.get("commit") {
        let head = git(root, &["rev-parse", "--verify", "HEAD"]).ok();
        if expected.is_null() {
            commit =
                head.ok_or("the checkout has no commit, so no input is certified by its hashes")?;
            let tree = tree_inputs(root, &commit, View::Recording)?;
            paths = sorted_unique(tree.keys());
            committed = Some(paths.iter().map(|p| tree[p].clone()).collect::<Vec<_>>());
        } else {
            commit = expected.as_str().ok_or("invalid commit")?.into();
            if head.as_ref() != Some(&commit) {
                return Err(format!(
                    "HEAD moved during the command ({commit} to {})",
                    head.as_deref().unwrap_or("none")
                ));
            }
        }
    }
    paths.extend(strings(&work["reads"]));
    send(object! {"begin"=>paths.len() as i64})?;
    let mut hashes = vec![];
    let mut signatures = vec![];
    for chunk in paths.chunks(64) {
        for p in chunk {
            let (hash, sig) = here(root, p, format)?;
            hashes.push(hash);
            signatures.push(sig);
        }
        send(object! {"hashed"=>chunk.len() as i64})?;
    }
    Ok(
        object! {"commit"=>commit,"paths"=>paths,"committed"=>committed,"hashes"=>hashes,"signatures"=>signatures},
    )
}
