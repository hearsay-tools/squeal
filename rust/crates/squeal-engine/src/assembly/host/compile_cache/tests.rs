use super::*;
use std::{
    os::unix::fs::{PermissionsExt, symlink},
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
    let dir = &*t.0.join(".cache/squeal/host-cache");
    for runner in [HostRunner::Vitest, HostRunner::NodeTest] {
        let given = give(home.clone(), runner, Path::new(ROOT));
        assert_eq!(cache(&given), Some(&*dir));
        assert_eq!(given.len(), 3);
    }
    assert_eq!(fs::metadata(&dir).unwrap().mode() & 0o777, 0o700);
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
    let base = &*t.0.join(".cache");
    fs::write(&base, "a file").unwrap();
    assert_eq!(given(Path::new(ROOT)), home);
    fs::remove_file(&base).unwrap();
    symlink("/nowhere/at/all", &base).unwrap();
    assert_eq!(given(Path::new(ROOT)), home);
    fs::remove_file(&base).unwrap();
    // A home that is the project: the watcher would see each start.
    assert_eq!(given(&*t.0), home);
    assert!(!base.exists());
    let dir = base.join("squeal/host-cache");
    fs::create_dir_all(&dir).unwrap();
    for (mode, usable) in [
        (0o500, false),
        (0o770, false),
        (0o707, false),
        (0o755, true),
        (0o700, true),
    ] {
        fs::set_permissions(&dir, fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(cache(&given(Path::new(ROOT))).is_some(), usable, "{mode:o}");
    }
}

#[test]
fn the_oldest_files_go_until_half_is_left() {
    let t = Dir::new();
    let dir = &*t.0;
    trim(&dir.join("none"), 1, || false).unwrap();
    let now = SystemTime::now();
    for n in 0..8_u64 {
        let version = dir.join(if n % 2 == 0 { "v22-x" } else { "v26-x" });
        fs::create_dir_all(&version).unwrap();
        let path = version.join(n.to_string());
        fs::write(&path, vec![1; 8192]).unwrap();
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(now - Duration::from_secs(100 - n))
            .unwrap();
        file.sync_all().unwrap();
    }
    fs::write(dir.join("not-of-node"), "").unwrap();
    let size = fs::metadata(dir.join("v22-x/0")).unwrap().blocks() * 512;
    let left = || {
        let versions = ["v22-x", "v26-x"].map(|v| fs::read_dir(dir.join(v)).unwrap());
        let names = (versions.into_iter().flatten()).map(|f| f.unwrap().file_name());
        let mut names: Vec<_> = names.map(|n| n.into_string().unwrap()).collect();
        names.sort();
        names.join("")
    };
    trim(dir, 8 * size, || false).unwrap();
    assert_eq!(left(), "01234567");
    trim(dir, 7 * size, || true).unwrap();
    assert_eq!(left(), "01234567");
    trim(dir, 6 * size, || false).unwrap();
    assert_eq!(left(), "567");
    assert!(dir.join("not-of-node").exists());
}
