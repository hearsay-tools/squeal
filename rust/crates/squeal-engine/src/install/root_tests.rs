//! 032-1066: the folder of a path is opened in one call where no link is in it.
//! It finds and refuses what the walk by steps does.
use super::root::{Root, escapes};
use super::*;
use std::{fs, os::unix::fs::symlink};

struct Trees(PathBuf);

impl Trees {
    fn new(name: &str) -> Self {
        let base = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../target/root-{name}-{}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        let t = Self(base.canonicalize().unwrap());
        t.write("tree/a/b/c/file", "in");
        t.write("main/node_modules/.pnpm/p/node_modules/p/file", "out");
        t.write("main/plain/x/y/file", "out");
        t
    }
    fn write(&self, name: &str, text: &str) {
        let file = self.0.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    fn link(&self, name: &str, target: impl AsRef<Path>) {
        symlink(target, self.0.join(name)).unwrap();
    }
    fn root(&self, stepwise: bool) -> Root {
        let mut root = Root::new(&self.0.join("tree")).unwrap();
        root.stepwise = stepwise;
        root
    }
}
impl Drop for Trees {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn text(root: &Root, path: &str) -> Result<String, String> {
    let read = root.at(path, true, |dir, name, stat| {
        Ok(read_file(dir, name, stat)?.map(|(bytes, _)| String::from_utf8(bytes).unwrap()))
    });
    read.map(|text| text.unwrap_or("no file".into()))
        .map_err(|e| format!("{:?} {}", e.kind(), escapes(&e)))
}

#[test]
fn one_call_finds_and_refuses_what_the_steps_do() {
    let t = Trees::new("same");
    let main = t.0.join("main");
    t.link("tree/node_modules", main.join("node_modules"));
    t.link("tree/a/up", "../../main/plain");
    t.link("tree/a/abs", main.join("plain"));
    t.link("tree/a/near", "b/c");
    t.link("tree/a/leaf", "b/c/file");
    t.link("tree/a/loop", "loop");
    t.link("tree/a/gone", "none/../../../../main/plain");
    t.link("main/node_modules/p", ".pnpm/p/node_modules/p");
    t.link("main/node_modules/plain", "../plain");
    let (fast, slow) = (t.root(false), t.root(true));
    let mut found = vec![];
    for path in [
        "a/b/c/file",
        "a/b/c/none",
        "a/b/none/file",
        "a/b/c/file/below",
        "a/b/c",
        "a/near/file",
        "a/leaf",
        "a/loop/x/file",
        "a/up/x/y/file",
        "a/abs/x/y/file",
        "a/gone/x/y/file",
        "node_modules/p/file",
        "node_modules/plain/x/y/file",
        "node_modules/.pnpm/p/node_modules/p/file",
        "node_modules/.pnpm/none/node_modules/p/file",
    ] {
        let (a, b) = (text(&fast, path), text(&slow, path));
        assert_eq!(a, b, "{path}");
        found.push(a);
        let stat = |root: &Root| {
            let stat = root.at(path, false, |_, _, s| Ok((s.st_dev, s.st_ino)));
            stat.map_err(|e| (e.kind(), escapes(&e)))
        };
        assert_eq!(stat(&fast), stat(&slow), "{path}");
    }
    // Not all the same way.
    for expected in [Ok("in".to_owned()), Ok("out".to_owned())] {
        assert!(found.contains(&expected));
    }
    assert!(found[8].is_err() && found[9].is_err(), "{found:?}");
    let named = real_path(&t.0.join("tree/node_modules/p")).unwrap();
    assert_eq!(named, main.join("node_modules/.pnpm/p/node_modules/p"));
}

/// The kernel refuses a wrong flag for each path, and the steps hide that.
#[cfg(target_os = "linux")]
#[test]
fn one_call_opens_a_folder_in_and_outside_the_worktree() {
    use super::root::{DIRECTORY, SEARCH, straight};
    let t = Trees::new("call");
    let rest = |path: &str| path.rsplit('/').map(Into::into).collect::<Vec<_>>();
    for flags in [DIRECTORY, SEARCH] {
        let top = openat(rustix::fs::CWD, &t.0, flags, Mode::empty()).unwrap();
        assert!(straight(&top, &rest("tree/a/b/c/file"), flags).is_some());
        assert!(straight(&top, &rest("tree/a/none/c/file"), flags).is_none());
        assert!(straight(&top, &rest("tree/a/../a/b/file"), flags).is_none());
    }
    t.link("tree/a/near", "b/c");
    let top = openat(rustix::fs::CWD, &t.0, SEARCH, Mode::empty()).unwrap();
    assert!(straight(&top, &rest("tree/a/near/file"), SEARCH).is_none());
}

/// A folder on the way is renamed or replaced while a path in it is read. That
/// read ends in the folder that it opened, and the next one finds the new.
#[test]
fn a_folder_replaced_during_a_read_is_found_by_the_next() {
    for (path, folder) in [
        ("a/b/c/file", "tree/a/b"),
        (
            "node_modules/.pnpm/p/node_modules/p/file",
            "main/node_modules/.pnpm/p",
        ),
    ] {
        for stepwise in [false, true] {
            let t = Trees::new(&format!("moved-{}-{stepwise}", path.len()));
            t.link("tree/node_modules", t.0.join("main/node_modules"));
            let root = t.root(stepwise);
            let old = text(&root, path).unwrap();
            let inside = Path::new(path).strip_prefix(if folder.starts_with("tree") {
                "a/b"
            } else {
                "node_modules/.pnpm/p"
            });
            let inside = inside.unwrap().to_str().unwrap();
            let during = root.at(path, true, |dir, name, stat| {
                fs::rename(t.0.join(folder), t.0.join("away")).unwrap();
                t.write(&format!("{folder}/{inside}"), "another");
                Ok(read_file(dir, name, stat)?.unwrap().0)
            });
            assert_eq!(during.unwrap(), old.as_bytes(), "{path}");
            assert_eq!(text(&root, path).unwrap(), "another", "{path}");
            fs::remove_dir_all(t.0.join(folder)).unwrap();
            assert!(text(&root, path).is_err(), "{path}");
        }
    }
}

/// The link itself leads to another install during the reads.
#[test]
fn a_link_that_leads_elsewhere_during_the_reads_is_followed_anew() {
    let t = Trees::new("led");
    let path = "node_modules/.pnpm/p/node_modules/p/file";
    t.write(&format!("other/{path}"), "other");
    t.link("tree/node_modules", t.0.join("main/node_modules"));
    let root = t.root(false);
    assert_eq!(text(&root, path).unwrap(), "out");
    fs::remove_file(t.0.join("tree/node_modules")).unwrap();
    t.link("tree/node_modules", t.0.join("other/node_modules"));
    assert_eq!(text(&root, path).unwrap(), "other");
}

#[cfg(target_os = "linux")]
#[test]
fn a_pnpm_look_stats_each_name_without_rebuilding_its_parent() {
    use super::root::SPLITS;
    let t = Trees::new("literal");
    let dir = "node_modules/.pnpm/p/node_modules";
    t.write(&format!("tree/{dir}/p/file"), "here");
    t.link(&format!("tree/{dir}/dep"), "p/file");
    let root = t.root(false);
    let kind = |leaf| {
        root.at(&format!("{dir}/{leaf}"), false, |_, _, s| {
            Ok(FileType::from_raw_mode(s.st_mode))
        })
        .unwrap()
    };
    SPLITS.set(0);
    for _ in 0..2 {
        assert_eq!(kind("p"), FileType::Directory);
        assert_eq!(kind("dep"), FileType::Symlink);
    }
    assert_eq!(SPLITS.get(), 0);
    assert_eq!(text(&root, &format!("{dir}/dep")).unwrap(), "here");
    fs::remove_file(t.0.join(format!("tree/{dir}/dep"))).unwrap();
    t.write(&format!("tree/{dir}/dep"), "now a file");
    assert_eq!(kind("dep"), FileType::RegularFile);
}

/// One group of exact inputs in a key step. A neighbouring name is not
/// below the vanished folder, and the next step must resolve every prefix anew.
#[test]
fn one_absence_check_for_a_gone_subtree() -> io::Result<()> {
    let t = Trees(
        std::env::temp_dir()
            .canonicalize()?
            .join(format!("squeal-closure-{}", std::process::id())),
    );
    fs::create_dir(&t.0)?;
    t.write("tree/src/.tmp-next/a", "neighbour");
    let source = DiskInstall::new(&t.0.join("tree"))?;
    {
        #[cfg(target_os = "linux")]
        super::root::SPLITS.set(0);
        let mut holds = source.absence_checks();
        for n in 0..256 {
            assert!(!holds(&format!("src/.tmp/{n}/pkg/entry.ts"))?);
        }
        #[cfg(target_os = "linux")]
        assert_eq!(super::root::SPLITS.get(), 1);
        assert!(holds("src/.tmp-next/a")?);
    }
    t.link("tree/src/.tmp", ".tmp-next");
    {
        let mut holds = source.absence_checks();
        assert!(!holds("src/.tmp/missing/leaf")?);
        assert!(holds("src/.tmp/a")?);
        // Missing behind a link cannot prove anything about its siblings.
        t.link("tree/src/link", ".tmp-next/missing");
        assert!(!holds("src/link/absent")?);
        t.write("tree/src/.tmp-next/missing/file", "appeared");
        assert!(holds("src/link/file")?);
    }
    source.finish()
}
