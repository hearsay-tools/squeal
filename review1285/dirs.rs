#[cfg(test)]
pub(super) mod r2_dirs {
    //! Every change, at every folder on the way, after every compared folder. Base and head
    //! print the same table, so a line that only the head accepts is a finding.
    use super::*;
    use std::{cell::RefCell, fs as os, os::unix::fs::symlink, time::{Duration, SystemTime, UNIX_EPOCH}};
    type Hook = Box<dyn FnMut(usize)>;
    thread_local! { static HOOK: RefCell<Option<(usize, Hook)>> = const { RefCell::new(None) }; }
    pub fn after(_: &Path) {
        HOOK.with_borrow_mut(|h| if let Some((n, f)) = h { let at = *n; *n += 1; f(at); });
    }
    const LEAVES: [&str; 6] = ["a", "a/b", "a/b/c", "a/e", "f",
        "z/1/2/3/4/5/6/7/8/9/10/11/12/13/14/15/16/17"];
    fn build(dir: &Path, what: &str) {
        for f in LEAVES {
            os::create_dir_all(dir.join(f)).unwrap();
            os::write(dir.join(f).join("file"), what).unwrap();
        }
    }
    fn change(how: &str, at: &Path, aside: &Path, other: &Path) {
        match how {
            // Rename away, and a new folder with the same names in its place.
            "new" => { os::rename(at, aside).unwrap(); os::rename(other, at).unwrap(); }
            // The same children (same inodes) under another folder.
            "moved-in" => {
                os::rename(at, aside).unwrap(); os::create_dir(at).unwrap();
                for e in os::read_dir(aside).unwrap() { let n = e.unwrap().file_name(); os::rename(aside.join(&n), at.join(&n)).unwrap(); }
            }
            "gone" => os::rename(at, aside).unwrap(),
            "link" => { os::rename(at, aside).unwrap(); symlink(aside, at).unwrap(); }
            "link-other" => { os::rename(at, aside).unwrap(); symlink(other, at).unwrap(); }
            "remade" => { os::remove_dir_all(at).unwrap(); copy(other, at); }
            "git" => os::create_dir(at.join(".git")).unwrap(),
            "gitfile" => os::write(at.join(".git"), "gitdir: x").unwrap(),
            "add" => os::write(at.join("added"), "x").unwrap(),
            _ => panic!(),
        }
    }
    fn copy(from: &Path, to: &Path) {
        os::create_dir(to).unwrap();
        for e in os::read_dir(from).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_dir() { copy(&e.path(), &to.join(e.file_name())) } else { os::copy(e.path(), to.join(e.file_name())).unwrap(); }
        }
    }
    fn second() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() }
    #[test]
    fn r2_dirs() {
        let tmp = PathBuf::from(std::env::var("R2_DIR").unwrap());
        let mode = std::env::var("R2_MODE").unwrap();
        let coarse = mode == "coarse";
        let targets = ["a", "a/b", "a/b/c", "z/1/2", "z/1/2/3/4/5/6/7/8/9/10/11/12/13", "z/1/2/3/4/5/6/7/8/9/10/11/12/13/14", "z/1/2/3/4/5/6/7/8/9/10/11/12/13/14/15", "z/1/2/3/4/5/6/7/8/9/10/11/12/13/14/15/16"];
        let mut trials = 0;
        for how in ["new", "moved-in", "gone", "link", "link-other", "remade", "git", "gitfile", "add"] {
            for target in targets {
                // 1000: before the first one. Folders in path order: a a/b a/b/c a/e f z z/1 ...
                let mut points = vec![1000, 0, 1, 2, 3, 4];
                if target.starts_with('z') { points = vec![1000, 5, 7, 16, 17, 18, 19, 20, 21, 22]; }
                for k in points {
                    let (mut ok, mut n) = (0, 0);
                    for round in 0..60 {
                        if n == 3 { break; }
                        let dir = tmp.join(format!("{mode}-{how}-{trials}-{round}"));
                        let (repo, aside, other) = (dir.join("repo"), dir.join("aside"), dir.join("other"));
                        // All of it within one second where the times are whole seconds.
                        if coarse && SystemTime::now().duration_since(UNIX_EPOCH).unwrap().subsec_millis() > 900 { std::thread::sleep(Duration::from_millis(120)); }
                        let from = second();
                        build(&repo, "old"); build(&dir.join("new"), "new");
                        os::rename(dir.join("new").join(target), &other).unwrap();
                        let root = Root::open(&repo).unwrap();
                        let mut walk = Walk::default();
                        for f in LEAVES { assert!(matches!(walk.inspect(&root, &Path::new(f).join("file")), Ok(Entry::File(..)))); }
                        if mode == "fine" { std::thread::sleep(Duration::from_millis(12)); }
                        let at = repo.join(target);
                        if k == 1000 { change(how, &at, &aside, &other); } else {
                            let (at, aside, other) = (at.clone(), aside.clone(), other.clone());
                            HOOK.set(Some((0, Box::new(move |i| if i == k { change(how, &at, &aside, &other) }))));
                        }
                        let accepted = walk.verify(Threads::new(1), &root).is_ok();
                        HOOK.set(None);
                        let whole = !coarse || second() == from;
                        os::remove_dir_all(&dir).unwrap();
                        if whole { n += 1; ok += usize::from(accepted); }
                    }
                    trials += 1;
                    let deep = target.split('/').count();
                    println!("R2DIR {mode} {how} {}{deep} after={k} accepted={ok}/{n}", &target[..1]);
                }
            }
        }
        println!("R2DIR {mode} done trials={trials}");
    }
}
