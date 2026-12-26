//! Byte-exact git pathspec matching and stdin path delivery (`032-24`).
use squeal_exec::{Call, Node, Policy, collect};
use squeal_keys::js::sorted_unique;
use std::{collections::HashSet, ffi::OsStr, path::Path, time::Duration};

pub const PATHSPEC_LIMIT: (usize, usize) = (100, 16 * 1024);
pub fn fits_pathspecs<S: AsRef<str>>(paths: &[S]) -> bool {
    paths.len() <= PATHSPEC_LIMIT.0
        && paths.iter().map(|p| p.as_ref().len() + 1).sum::<usize>() <= PATHSPEC_LIMIT.1
}
pub fn byte_name(path: &str) -> &[u8] {
    path.as_bytes()
}
pub fn byte_names(bytes: &[u8]) -> Vec<&[u8]> {
    let mut names: Vec<_> = bytes.split(|&b| b == 0).collect();
    if names.last().is_some_and(|s| s.is_empty()) {
        names.pop();
    }
    names
}
pub fn text_name(bytes: &[u8]) -> Option<&str> {
    std::str::from_utf8(bytes).ok()
}
pub fn decoded_name(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}
pub fn names_below<'a>(names: &[&'a [u8]], dirs: &HashSet<&[u8]>) -> Vec<&'a [u8]> {
    names
        .iter()
        .copied()
        .filter(|name| {
            dirs.contains(b".".as_slice())
                || dirs.contains(name)
                || name
                    .iter()
                    .enumerate()
                    .any(|(i, &b)| b == b'/' && dirs.contains(&name[..i]))
        })
        .collect()
}
pub fn git_bytes(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let argv: Vec<_> = args.iter().map(OsStr::new).collect();
    let mut call = Call::new("git", &argv);
    call.cwd = Some(root);
    call.env = squeal_exec::Env::Inherit {
        set: &[("GIT_OPTIONAL_LOCKS", "0")],
        remove: crate::select::transport::REMOVE,
    };
    let result = collect(
        &call,
        &Policy {
            node: Node::ExecFileSync,
            timeout: Duration::from_secs(60),
            max_buffer: 256 << 20,
            read_stderr: true,
        },
    )
    .map_err(|e| e.to_string())?;
    if result.output(Node::ExecFileSync).is_none() {
        return Err(format!(
            "git {}: {}",
            args.first().unwrap_or(&""),
            decoded_name(&result.stderr).trim()
        ));
    }
    Ok(result.stdout)
}
pub fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    Ok(decoded_name(&git_bytes(root, args)?).trim().to_owned())
}
pub fn root(cwd: &Path) -> Result<std::path::PathBuf, String> {
    git(cwd, &["rev-parse", "--show-toplevel"]).map(Into::into)
}
/// 032-910. Of the names of entries in the checkout itself, those that git
/// ignores. A folder that holds a tracked file is not among them. A folder's
/// name ends in `/`, also in the answer: a rule can be for folders alone.
pub fn ignored_tops(root: &Path, names: &[String]) -> Result<HashSet<String>, String> {
    // Git looks at the disk: it takes a file for the folder that is there now,
    // and refuses a folder where a link is.
    let unlike = |name: &str| {
        let bare = name.trim_end_matches('/');
        let now = root.join(bare).symlink_metadata();
        now.is_ok_and(|m| {
            if name == bare {
                m.is_dir()
            } else {
                m.is_symlink()
            }
        })
    };
    let mut input = vec![];
    for name in names {
        if name.trim_end_matches('/') != ".git" && !unlike(name) {
            input.extend_from_slice(b"./");
            input.extend_from_slice(name.as_bytes());
            input.push(0);
        }
    }
    if input.is_empty() {
        return Ok(HashSet::new());
    }
    let args = ["check-ignore", "-z", "--stdin"];
    let answer = crate::select::transport::call(root, &args, 60, false, Some(&input), &[])?;
    if answer.error.as_deref() == Some("git exited 1") {
        return Ok(HashSet::new());
    }
    let answer = answer.success()?;
    let found = byte_names(&answer).into_iter().filter_map(text_name);
    Ok(found
        .filter_map(|s| s.strip_prefix("./").map(str::to_owned))
        .collect())
}
/// Those that git does not ignore, as a listing names them, and not `.git`,
/// which every checkout has.
pub fn kept_tops(names: Vec<String>, ignored: &HashSet<String>) -> Vec<String> {
    let kept = names.into_iter().filter(|n| !ignored.contains(n));
    let bare = kept.map(|n| n.trim_end_matches('/').to_owned());
    bare.filter(|n| n != ".git").collect()
}
fn ls(root: &Path, opts: &[&str], asked: &[String]) -> Result<Vec<u8>, String> {
    let mut args = vec!["--literal-pathspecs", "ls-files", "-z"];
    args.extend(opts);
    if fits_pathspecs(asked) {
        args.push("--");
        args.extend(asked.iter().map(String::as_str));
    }
    git_bytes(root, &args)
}
pub fn tracked_rewrites(root: &Path, observed: &[Vec<String>]) -> Result<Vec<Vec<String>>, String> {
    let asked = sorted_unique(observed.iter().flatten());
    if asked.is_empty() {
        return Ok(observed.to_vec());
    }
    let out = ls(root, &["--cached"], &asked)?;
    let tracked: HashSet<_> = byte_names(&out).into_iter().collect();
    Ok(observed
        .iter()
        .map(|paths| {
            paths
                .iter()
                .filter(|p| tracked.contains(byte_name(p)))
                .cloned()
                .collect()
        })
        .collect())
}
pub fn listings_below_here(
    root: &Path,
    directories: &[String],
) -> Result<impl Fn(&str) -> Vec<String> + use<>, String> {
    let asked = sorted_unique(
        directories
            .iter()
            .map(|d| if d.is_empty() { "." } else { d }),
    );
    let mut listings = HashSet::new();
    if !asked.is_empty() {
        let out = ls(
            root,
            &["--cached", "--others", "--exclude-standard"],
            &asked,
        )?;
        let deleted = ls(root, &["--deleted"], &asked)?;
        let gone: HashSet<_> = byte_names(&deleted).into_iter().collect();
        let dirs = asked
            .iter()
            .map(|s| byte_name(s.trim_end_matches('/')))
            .collect();
        for name in names_below(&byte_names(&out), &dirs) {
            if !gone.contains(name) {
                let file = decoded_name(name);
                for (i, _) in file.match_indices('/') {
                    listings.insert(file[..=i].to_owned());
                }
            }
        }
    }
    Ok(move |dir: &str| {
        let prefix = if dir.is_empty() {
            String::new()
        } else {
            format!("{dir}/")
        };
        let own = if prefix.is_empty() { "./" } else { &prefix };
        sorted_unique(
            std::iter::once(own).chain(
                listings
                    .iter()
                    .filter(|s| s.starts_with(&prefix))
                    .map(String::as_str),
            ),
        )
    })
}
