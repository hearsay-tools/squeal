//! 032-1326. The watch answers for folders that nobody opened before.
#![cfg(target_os = "linux")]
use squeal_watch::{Watch, WatchSpec};
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::os::unix::fs::{MetadataExt, symlink};
use std::path::{Path, PathBuf};

struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % n as u64).unwrap()
    }
}

/// Each folder without the way through a link.
fn folders(root: &Path) -> Vec<PathBuf> {
    let (mut all, mut todo) = (vec![], vec![PathBuf::new()]);
    while let Some(dir) = todo.pop() {
        for entry in fs::read_dir(root.join(&dir)).unwrap().map(Result::unwrap) {
            if entry.file_type().unwrap().is_dir() && entry.file_name() != ".git" {
                todo.push(dir.join(entry.file_name()));
            }
        }
        all.push(dir);
    }
    all.sort();
    all
}

/// One change, and the folders in which a name came or went.
fn change(root: &Path, n: usize, pick: &mut Random) -> Vec<PathBuf> {
    let all = folders(root);
    let dir = all[pick.below(all.len())].clone();
    let at = root.join(&dir);
    let above = dir.parent().map(Path::to_owned);
    match (pick.below(8), above) {
        (0, _) => fs::write(at.join(format!("new{n}")), "").unwrap(),
        (1, _) => fs::create_dir_all(at.join(format!("dir{n}"))).unwrap(),
        (2, _) if !at.join(".git").exists() && !dir.as_os_str().is_empty() => {
            fs::write(at.join(".git"), "").unwrap();
        }
        (3, Some(above)) => {
            // Away and back: the same folder again.
            let away = root.join(&above).join(format!("away{n}"));
            fs::rename(&at, &away).unwrap();
            fs::rename(&away, &at).unwrap();
            return vec![above];
        }
        (4, Some(above)) => {
            let away = root.join(&above).join(format!("old{n}"));
            fs::rename(&at, &away).unwrap();
            if pick.below(2) == 0 {
                symlink(away.file_name().unwrap(), &at).unwrap();
            } else {
                fs::create_dir(&at).unwrap();
            }
            return vec![above];
        }
        (5, Some(above)) => {
            let all: Vec<_> = all.iter().filter(|to| !to.starts_with(&dir)).collect();
            let to = all[pick.below(all.len())].clone();
            fs::rename(&at, root.join(&to).join(format!("moved{n}"))).unwrap();
            return vec![above, to];
        }
        // What is in a file, or who may read it, is another question.
        _ => {
            let file = at.join("file");
            if file.exists() {
                fs::write(&file, n.to_string()).unwrap();
            }
            return vec![];
        }
    }
    vec![dir]
}

#[test]
fn random_changes_are_told_of_the_folders_that_they_are_in() {
    let (mut kept, mut moved, mut unknown) = (0, 0, 0);
    for seed in 1..=60 {
        let mut pick = Random(seed * 0x9E37_79B9);
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for dir in ["a/b/c", "a/d", "e/f", "out/kept", "out/other/deep"] {
            fs::create_dir_all(root.join(dir)).unwrap();
            fs::write(root.join(dir).join("file"), "").unwrap();
        }
        let mut spec = WatchSpec::default();
        spec.excluded.insert("out".into());
        spec.extra_files.insert("out/kept/file".into());
        let mut watch = Watch::start(root, spec, 0).unwrap();
        watch.drain(0).unwrap();
        for n in 0..25 {
            let Some(standing) = watch.standing() else {
                panic!("{seed} {n}");
            };
            let all = folders(root);
            assert!(!standing.has(Path::new("out/other")) && !standing.has(Path::new("none")));
            let mut asked = HashSet::new();
            for dir in &all {
                unknown += usize::from(!standing.has(dir));
                if standing.has(dir) && pick.below(3) == 0 {
                    let way = dir.ancestors().filter(|p| !p.as_os_str().is_empty());
                    asked.extend(way.map(Path::to_owned));
                }
            }
            let stats = || -> Vec<_> {
                let all = asked
                    .iter()
                    .map(|p| fs::symlink_metadata(root.join(p)).ok());
                all.map(|s| s.map(|s| (s.ino(), s.mtime(), s.mtime_nsec())))
                    .collect()
            };
            let before = stats();
            let mut names = BTreeSet::new();
            for k in 0..pick.below(3) {
                names.extend(change(root, 10 * n + k, &mut pick));
            }
            let same = before == stats();
            let theirs = |p: &PathBuf| p.as_os_str().is_empty() || asked.contains(p);
            let wanted = !names.iter().any(theirs);
            let stood = watch.stood(&asked);
            assert_eq!(stood, wanted, "{seed} {n}: {names:?} {asked:?}");
            assert!(same || !stood, "{seed} {n}: {names:?} {asked:?}");
            *(if stood { &mut kept } else { &mut moved }) += 1;
            watch.drain(1_000 * (n as u64 + 1));
        }
    }
    println!("{kept} stood, {moved} moved, {unknown} folders were not watched");
    assert!(kept > 300 && moved > 300 && unknown > 300);
}

#[test]
fn a_watch_that_lost_events_or_has_no_moment_says_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    fs::create_dir_all(root.join("src")).unwrap();
    let asked = HashSet::from([PathBuf::from("src")]);
    let mut watch = Watch::start(&root, WatchSpec::default(), 0).unwrap();
    watch.drain(0).unwrap();
    assert!(!watch.stood(&asked), "nobody asked");
    assert!(watch.standing().unwrap().has(Path::new("src")));
    assert!(watch.stood(&asked));
    assert!(!watch.stood(&asked), "that question had its answer");

    // More events than the kernel keeps, and none of them is a name.
    let files = ["one", "two"].map(|n| fs::File::create(root.join("src").join(n)).unwrap());
    watch.drain(1_000);
    let most = fs::read_to_string("/proc/sys/fs/inotify/max_queued_events").unwrap();
    let most: usize = most.trim().parse().unwrap();
    assert!(watch.standing().is_some());
    for n in 0..=most {
        files[n % 2]
            .set_modified(std::time::SystemTime::now())
            .unwrap();
    }
    assert!(!watch.stood(&asked));
    // Not before a new watch.
    assert!(watch.standing().is_none(), "the next batch tells the loss");
    let batch = watch.drain(2_000).unwrap();
    assert!(batch.lost.is_some() && watch.needs_rearm());
    assert!(watch.standing().is_none());
    watch.update(WatchSpec::default()).unwrap();
    assert!(watch.standing().is_some() && watch.stood(&asked));

    // The whole tree is another one, and no event tells of that.
    let mut watch = Watch::start(&root.join("src"), WatchSpec::default(), 0).unwrap();
    watch.drain(0).unwrap();
    fs::rename(&root, tmp.path().join("old")).unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    assert!(watch.standing().is_none());
    // A commit has no watch.
    let mut watch = Watch::commit(&root, WatchSpec::default(), 0).unwrap();
    assert!(watch.standing().is_none() && !watch.stood(&asked));
}
