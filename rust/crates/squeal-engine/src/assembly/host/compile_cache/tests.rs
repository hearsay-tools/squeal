use super::*;
use std::{
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    time::{Duration, SystemTime},
};

struct Dir(PathBuf);
impl Dir {
    fn new() -> Self {
        let test = std::thread::current().name().unwrap().replace(':', "-");
        let name = format!("{}-{test}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        fs::create_dir(&dir).unwrap();
        Self(dir.canonicalize().unwrap())
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn vars(of: &[(&str, &Path)]) -> Vars {
    let of = of.iter().map(|(name, v)| (name.into(), v.into()));
    of.collect()
}

fn cache(vars: &Vars) -> Option<&Path> {
    let (dir, own) = (vars.get(OsStr::new(CACHE)), vars.get(OsStr::new(OWN)));
    assert_eq!(dir.is_some(), own.is_some());
    dir.map(Path::new)
}

const ROOT: &str = "/a/project";

#[test]
fn only_a_host_that_hides_it_from_its_tests_gets_it() {
    let t = Dir::new();
    let home = vars(&[("HOME", &t.0)]);
    let dir = &t.0.join(".cache/squeal/host-cache");
    for runner in [HostRunner::Vitest, HostRunner::NodeTest] {
        let given = give(home.clone(), runner, Path::new(ROOT));
        assert_eq!(cache(&given), Some(dir.as_path()));
        assert_eq!(given.len(), 3);
    }
    assert_eq!(fs::metadata(dir).unwrap().mode() & 0o777, 0o700);
    let jest = give(home.clone(), HostRunner::Jest, Path::new(ROOT));
    assert_eq!(jest, home);
    // The user's stays, also the empty one, which means none.
    for own in ["/mine", ""] {
        let mut user = home.clone();
        user.insert(CACHE.into(), own.into());
        assert_eq!(
            give(user.clone(), HostRunner::Vitest, Path::new(ROOT)),
            user
        );
    }
}

#[test]
fn code_of_the_user_before_squeals_own_costs_the_cache() {
    let t = Dir::new();
    let with = |options: &str| {
        let vars = vars(&[("HOME", &t.0), ("NODE_OPTIONS", Path::new(options))]);
        cache(&give(vars, HostRunner::Vitest, Path::new(ROOT))).is_some()
    };
    for options in [
        "-r ./p.js",
        "--require ./p.js",
        "--require=./p.js",
        "--import=data:text/javascript,1",
        "--loader ./p.mjs",
        "--experimental-loader=./p.mjs",
        // Node takes all of these.
        "--experimental_loader ./p.mjs",
        r#""--require=./a b.js""#,
        r#""--re\quire" ./p.js"#,
        "--max-old-space-size=4096\t--import ./p.mjs",
    ] {
        assert!(!with(options), "{options}");
    }
    for options in [
        "",
        "--max-old-space-size=4096",
        "--experimental-require-module --no-warnings",
        "--experimental-import-meta-resolve",
        "--conditions=require",
    ] {
        assert!(with(options), "{options}");
    }
}

#[test]
fn it_is_below_an_absolute_cache_folder() {
    let of = |pairs: &[(&str, &str)]| {
        let pairs: Vec<_> = pairs.iter().map(|(n, v)| (*n, Path::new(v))).collect();
        folder(&vars(&pairs)).map(|p| p.to_str().unwrap().to_owned())
    };
    let home = ("HOME", "/h");
    let below = |base: &str| Some(format!("{base}/squeal/host-cache"));
    assert_eq!(of(&[home]), below("/h/.cache"));
    assert_eq!(of(&[home, ("XDG_CACHE_HOME", "/x")]), below("/x"));
    assert_eq!(of(&[home, ("XDG_CACHE_HOME", "")]), below("/h/.cache"));
    assert_eq!(of(&[home, ("XDG_CACHE_HOME", "x")]), None);
    assert_eq!(of(&[("HOME", "")]), None);
    assert_eq!(of(&[]), None);
}

#[test]
fn a_folder_that_is_no_use_or_no_ones_own_is_left_out() {
    let t = Dir::new();
    let home = vars(&[("HOME", &t.0)]);
    let given = |root: &Path| give(home.clone(), HostRunner::Vitest, root);
    let base = &t.0.join(".cache");
    fs::write(base, "a file").unwrap();
    assert_eq!(given(Path::new(ROOT)), home);
    fs::remove_file(base).unwrap();
    symlink("/nowhere/at/all", base).unwrap();
    assert_eq!(given(Path::new(ROOT)), home);
    fs::remove_file(base).unwrap();
    // A home that is the project: the watcher would see each start.
    assert_eq!(given(&t.0), home);
    assert!(!base.exists());
    let dir = base.join("squeal/host-cache");
    fs::create_dir_all(&dir).unwrap();
    for (mode, usable) in [
        (0o500, false),
        (0o770, false),
        (0o707, false),
        (0o755, false),
        (0o700, true),
    ] {
        fs::set_permissions(&dir, fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(cache(&given(Path::new(ROOT))).is_some(), usable, "{mode:o}");
    }
    // Itself a link: that folder is the user's. One further up is fine.
    let other = t.0.join("other");
    fs::rename(&dir, &other).unwrap();
    symlink(&other, &dir).unwrap();
    assert_eq!(given(Path::new(ROOT)), home);
    fs::remove_file(&dir).unwrap();
    fs::rename(base, t.0.join("disk")).unwrap();
    symlink(t.0.join("disk"), base).unwrap();
    let real = t.0.join("disk/squeal/host-cache");
    assert_eq!(cache(&given(Path::new(ROOT))), Some(real.as_path()));
    assert_eq!(given(&t.0.join("disk")), home, "its real place counts");
}

fn version(of: &str) -> String {
    format!("{of}-x64-310b2ce3-{}", geteuid().as_raw())
}

/// Written `age` seconds ago, 8 kB.
fn put(path: PathBuf, age: u64) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, vec![1; 8192]).unwrap();
    let file = fs::File::options().write(true).open(&path).unwrap();
    let at = SystemTime::now() - Duration::from_secs(age);
    file.set_modified(at).unwrap();
    file.sync_all().unwrap();
    path
}

/// A cache folder as `give` makes it.
fn host_cache(t: &Dir) -> PathBuf {
    ready(&t.0.join("squeal/host-cache")).unwrap()
}

#[test]
fn the_oldest_files_go_until_half_is_left() {
    let t = Dir::new();
    let dir = &host_cache(&t);
    trim(&dir.join("none"), 1, || false).unwrap();
    let path = |n: u64| {
        let of = version(["v22.19.0", "v26.13.0-nightly20261201ab"][n as usize % 2]);
        dir.join(of).join(format!("0000000{n}"))
    };
    for n in 0..8 {
        put(path(n), 100 - n);
    }
    let size = fs::metadata(path(0)).unwrap().blocks() * 512;
    let left = || (0..8).filter(|n| path(*n).exists()).collect::<Vec<_>>();
    trim(dir, 8 * size, || false).unwrap();
    assert_eq!(left().len(), 8);
    trim(dir, 7 * size, || true).unwrap();
    assert_eq!(left().len(), 8);
    trim(dir, 6 * size, || false).unwrap();
    assert_eq!(left(), [5, 6, 7]);
}

#[test]
fn only_what_node_writes_there_counts_or_goes() {
    let t = Dir::new();
    let dir = host_cache(&t);
    let (v, uid) = (version("v26.13.0"), geteuid().as_raw());
    let nodes = [
        put(dir.join(&v).join("0123abcd"), 1),
        put(dir.join(&v).join("0123abcd.a1B2c3"), 1),
    ];
    let others = [
        "0123abcd".into(),
        "photos/0123abcd".into(),
        format!("v26.13.0-x64-310b2ce3-{}/0123abcd", uid + 1),
        format!("v26.13.0-x64-310b2ce-{uid}/0123abcd"),
        format!("x26.13.0-x64-310b2ce3-{uid}/0123abcd"),
        format!("{v}/notes.txt"),
        format!("{v}/0123ABCD"),
        format!("{v}/0123abcde"),
        format!("{v}/0123abcd.a1B2c"),
        format!("{v}/deadbeef/0123abcd"),
    ];
    let others = others.map(|name| put(dir.join(name), 1000));
    let mine = put(t.0.join("mine"), 1000);
    symlink(&mine, dir.join(&v).join("ffffffff")).unwrap();
    symlink(dir.join(&v), dir.join(version("v22.19.0"))).unwrap();
    // The others are older and larger, and still the two are within the limit.
    let size = fs::metadata(&nodes[0]).unwrap().blocks() * 512;
    trim(&dir, 2 * size, || false).unwrap();
    assert!(nodes.iter().all(|path| path.exists()));
    trim(&dir, 1, || false).unwrap();
    assert!(!nodes.iter().any(|path| path.exists()));
    for path in others.iter().chain([&mine]) {
        assert!(path.exists(), "{path:?}");
    }
    assert!(dir.join(&v).join("ffffffff").is_symlink());
}

/// The user's folder looks like a cache of Node's here, so that only the way to
/// it can save it.
#[test]
fn nothing_behind_a_link_goes() {
    let t = Dir::new();
    let dir = host_cache(&t);
    let v = version("v26.13.0");
    put(dir.join(&v).join("0123abcd"), 1);
    let user = t.0.join("user");
    let mine = put(user.join(&v).join("0123abcd"), 1000);
    fs::set_permissions(&user, fs::Permissions::from_mode(0o700)).unwrap();

    // One of its folders becomes a link after it was listed.
    let moved = t.0.join("moved");
    let swap = || {
        if !moved.exists() {
            fs::rename(dir.join(&v), &moved).unwrap();
            symlink(user.join(&v), dir.join(&v)).unwrap();
        }
        false
    };
    trim(&dir, 1, swap).unwrap();
    assert!(mine.exists());
    assert!(!moved.join("0123abcd").exists());
    // And when it already was one.
    trim(&dir, 1, || false).unwrap();
    assert!(mine.exists());

    // The folder itself.
    fs::rename(&dir, t.0.join("old")).unwrap();
    symlink(&user, &dir).unwrap();
    assert!(trim(&dir, 1, || false).is_err());
    assert!(mine.exists());
}
