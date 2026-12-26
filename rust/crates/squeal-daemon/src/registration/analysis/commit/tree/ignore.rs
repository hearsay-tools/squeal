//! Only a positive check-ignore answer can remove a difference. A Git
//! listing omits everything under a directory link, even project sources.
//! A file of a nested repository is no part of any commit here, as an ignored
//! one. Git refuses a whole batch that names a file of a submodule (032-767).
use super::*;
use crate::registration::Temp;
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

pub(super) fn paths<'a>(
    scratch: &Scratch,
    env: &WorktreeEnv,
    absent: Vec<&'a str>,
    end: Instant,
) -> HashSet<&'a str> {
    let mut links = HashSet::new();
    let mut asked = HashSet::new();
    let mut classified = vec![];
    let mut nested = HashSet::new();
    let mut parents = HashMap::new();
    'paths: for path in absent {
        if Instant::now() >= end {
            break;
        }
        let mut name = path;
        for (i, _) in path.match_indices('/') {
            let parent = &path[..i];
            let (link, repository) = *parents.entry(parent).or_insert_with(|| {
                let dir = env.root().join(parent);
                let link = dir.is_symlink();
                (link, !link && dir.join(".git").symlink_metadata().is_ok())
            });
            if link {
                name = parent;
                links.insert(parent);
                break;
            }
            if repository {
                nested.insert(path);
                continue 'paths;
            }
        }
        asked.insert(name);
        classified.push((path, name));
    }
    let ignored = check(scratch, env, end, &[], asked.into_iter(), false);
    let mut dirs = HashSet::new();
    links.retain(|p| !ignored.contains(*p));
    if !links.is_empty()
        && Instant::now() < end
        && let Ok(temp) = Temp::create(env.temp())
    {
        if let Ok(args) = directories(env.root(), &temp.path, &links, end) {
            dirs = check(scratch, env, end, &args, links.into_iter(), true);
        }
        if let Err(e) = temp.cleanup() {
            eprintln!("commit ignore scratch cleanup: {e}");
        }
    }
    classified
        .into_iter()
        .filter_map(|(path, name)| {
            (ignored.contains(name) || (path != name && dirs.contains(name))).then_some(path)
        })
        .chain(nested)
        .collect()
}

// bounded_git has no stdin. Prefix literal names with ./ and accept only
// exact, unquoted echoes. Quoted names, failed batches and timeouts remain
// different. Never interpret another path's bytes as an ignore answer.
fn check<'a>(
    scratch: &Scratch,
    env: &WorktreeEnv,
    end: Instant,
    prefix: &[String],
    names: impl Iterator<Item = &'a str>,
    directory: bool,
) -> HashSet<String> {
    let mut args: Vec<_> = prefix.iter().map(String::as_str).collect();
    args.extend(["-c", "core.quotePath=false", "check-ignore"]);
    if directory {
        args.push("--no-index");
    }
    args.push("--");
    let suffix = if directory { "/" } else { "" };
    let mut ignored = HashSet::new();
    let mut names = names.filter(|p| p.len() <= 16384).peekable();
    while names.peek().is_some() && Instant::now() < end {
        let mut bytes = 0;
        let mut batch = vec![];
        while batch.len() < 256
            && let Some(path) = names.next_if(|p| {
                bytes += p.len() + 4;
                bytes <= 32768
            })
        {
            batch.push(format!("./{path}{suffix}"));
        }
        let mut argv = args.clone();
        argv.extend(batch.iter().map(String::as_str));
        if let Some((0, output)) = bounded_git(scratch, env, end, &argv, 128 << 10)
            && let Ok(text) = str::from_utf8(&output)
        {
            let echoed: HashSet<_> = text.lines().collect();
            for path in batch {
                if echoed.contains(path.as_str()) {
                    ignored.insert(path[2..path.len() - suffix.len()].to_owned());
                }
            }
        }
    }
    ignored
}

// Git refuses link/ in the real tree. Ask as a directory in a private
// tree holding just its ancestors' ignore files, retaining info/exclude
// and repository config. Any incomplete copy invalidates this probe.
fn directories(
    root: &Path,
    tree: &Path,
    links: &HashSet<&str>,
    end: Instant,
) -> io::Result<Vec<String>> {
    use rustix::fs::{Mode, OFlags, openat};
    let git = squeal_store::layout::git_dir_of(root)?.ok_or(io::ErrorKind::NotFound)?;
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let mut copied = HashSet::new();
    let mut left = 16 << 20;
    for name in links {
        let mut dir = rustix::fs::open(root, flags | OFlags::DIRECTORY, Mode::empty())?;
        let mut dest = tree.to_owned();
        let mut components = name.split('/');
        components.next_back(); // the link itself stays absent
        for component in std::iter::once("").chain(components) {
            if Instant::now() >= end || copied.len() >= 4096 {
                return Err(io::ErrorKind::TimedOut.into());
            }
            if !component.is_empty() {
                dir = openat(&dir, component, flags | OFlags::DIRECTORY, Mode::empty())?;
                dest.push(component);
            }
            if !copied.insert(dest.clone()) {
                continue;
            }
            if dest != tree {
                fs::create_dir(&dest)?;
            }
            let file = match openat(&dir, ".gitignore", flags, Mode::empty()) {
                Ok(fd) => fs::File::from(fd),
                Err(rustix::io::Errno::NOENT) => continue,
                Err(e) => return Err(e.into()),
            };
            if !file.metadata()?.is_file() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut data = vec![];
            file.take(left + 1).read_to_end(&mut data)?;
            left = left
                .checked_sub(data.len() as u64)
                .ok_or(io::ErrorKind::FileTooLarge)?;
            fs::File::create_new(dest.join(".gitignore"))?.write_all(&data)?;
        }
    }
    let tree = tree.to_str().ok_or(io::ErrorKind::InvalidData)?;
    let git = git.to_str().ok_or(io::ErrorKind::InvalidData)?;
    Ok(vec![
        "-C".into(),
        tree.into(),
        format!("--git-dir={git}"),
        format!("--work-tree={tree}"),
    ])
}

#[test]
fn commit_ignore_checks_outermost_link_as_file_and_directory() {
    use crate::registration::faults::fixture::Repo;
    use std::{fs, os::unix::fs::symlink};
    let repo = Repo::new();
    let reg = repo.registration(&repo.root, "ignore");
    let root = &repo.root;
    fs::create_dir(root.join("src")).unwrap();
    fs::create_dir(root.join("dest")).unwrap();
    fs::write(root.join("dest/mod.js"), "1").unwrap();
    for link in ["src/pkg", "src/off", "src/vendor"] {
        symlink("../dest", root.join(link)).unwrap();
    }
    fs::write(root.join("src/.gitignore"), "off\nvendor/\nlocal.js\n").unwrap();
    fs::write(root.join("src/local.js"), "1").unwrap();
    // As a submodule: git answers no batch with a name from there.
    let mut git = std::process::Command::new("/usr/bin/git");
    let lib = "160000,0123456789012345678901234567890123456789,lib";
    git.args(["update-index", "--add", "--cacheinfo", lib]);
    assert!(git.current_dir(root).status().unwrap().success());
    fs::create_dir_all(root.join("lib/.git")).unwrap();
    fs::write(root.join("lib/x.js"), "1").unwrap();
    let absent = vec![
        "src/vendor",
        "src/pkg/mod.js",
        "src/vendor/mod.js",
        "src/off/mod.js",
        "src/local.js",
        "dest/mod.js",
        "lib/x.js",
    ];
    let end = Instant::now() + Duration::from_secs(3);
    let ignored = paths(&repo.scratch, &reg.env, absent.clone(), end);
    assert_eq!(
        ignored,
        HashSet::from([
            "src/vendor/mod.js",
            "src/off/mod.js",
            "src/local.js",
            "lib/x.js"
        ])
    );
    assert!(paths(&repo.scratch, &reg.env, absent, Instant::now()).is_empty());
}
