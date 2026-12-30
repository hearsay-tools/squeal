//! Proof that nothing a call of oxlint's own rules reads by its path moved while it
//! ran (032-1209). Equal bytes before and after prove nothing: the tool can have
//! read what stood there between. What this cannot tell apart from a change counts
//! as one.
//!
//! What such a call reads (oxlint 1.90 under strace), and its proof:
//! - The linted file: its stamp, and its name and folders in the watch.
//! - Configs, what they extend, `.eslintignore` and `oxlint-suppressions.json`:
//!   the stamps, older than the load of the provider, which reads them too.
//! - The same names where none stands, as it looks in each folder up to the root,
//!   and without a config there in each folder up to `/`: they are absent before
//!   and after, and the watch saw no such name.
//! - Oxlint itself, found from the root up: the lockfiles and each `node_modules`,
//!   older than the load, there or not.
//! - `.git` and `.jj`, which bound its walk: the watch.
//! - Each folder up to `/`, as the paths go through them: the watch, else stamps.
//! - Other sources, for `import` rules: no result is kept (`Keys::whole`).
//! - With a JS plugin, also what its code looks up. The bytes it reads are hashed
//!   as it reads; that a name was there or not is not. So no name in the worktree
//!   may come or go from the load to the end, not even by a save that renames.
//!   Above the root that is only for `package.json`, `node_modules` and `tsconfig*`.
//!   What `stat` says of a file that a write changed in place and back is NOT seen.
//!
//! It does not read `.gitignore` or `.ignore` for a named file, and looks up no
//! `package.json` and no `tsconfig.json` by itself. The files inside its package, Node and the
//! system are in no key: every result trusts them as the lockfile names them. A
//! write from another machine to a network folder, or through memory mapped and
//! written before the call, leaves no trace here.
use super::*;
use std::{
    fs::Metadata,
    os::unix::fs::MetadataExt,
    path::PathBuf,
    time::{Duration, SystemTime},
};

/// More than the clock tick that stamps a change. Two writes within one tick
/// leave the same stamp.
const TICK: Duration = Duration::from_millis(20);

/// What says how an import of a plugin resolves, there or not.
const RESOLVES: [&str; 3] = ["package.json", "node_modules", "node_modules/.pnpm"];

#[derive(PartialEq)]
struct Stamp([i64; 7]);
impl Stamp {
    fn of(s: &Metadata, before: SystemTime) -> Option<Self> {
        let changed = Duration::new(s.ctime().try_into().ok()?, s.ctime_nsec() as u32);
        // Whole seconds hide a second write. One through another link of the file
        // has its name in a folder that nobody watches.
        let clear = s.ctime_nsec() != 0 && (s.is_dir() || s.nlink() == 1);
        (clear && SystemTime::UNIX_EPOCH + changed + TICK < before).then_some(Self([
            s.dev() as i64,
            s.ino() as i64,
            s.size() as i64,
            s.mtime(),
            s.mtime_nsec(),
            s.ctime(),
            s.ctime_nsec(),
        ]))
    }
    fn input(root: &Path, path: &str, before: SystemTime) -> Option<Self> {
        Self::of(&source::lookup(root, path).ok()?.metadata().ok()?, before)
    }
    fn folder(root: &Path, path: &str, before: SystemTime) -> Option<Self> {
        let s = root.join(path).symlink_metadata().ok()?;
        s.is_dir().then(|| Self::of(&s, before))?
    }
    /// The name, then what it leads to: an installed package can be a link.
    fn optional(root: &Path, path: &str, before: SystemTime) -> Option<[Option<Self>; 2]> {
        let path = root.join(path);
        match path.symlink_metadata() {
            Ok(link) => {
                let to = path.metadata().ok()?;
                Some([Some(Self::of(&link, before)?), Some(Self::of(&to, before)?)])
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some([None, None]),
            Err(_) => None,
        }
    }
}

/// Adds the folders without any file, which no revision tells of.
fn empty_folders(root: &Path, folders: &mut Vec<PathBuf>) -> Option<()> {
    let listed: HashSet<_> = folders.iter().cloned().collect();
    let mut n = 0;
    while let Some(dir) = folders.get(n).cloned() {
        n += 1;
        for entry in std::fs::read_dir(root.join(&dir)).ok()? {
            let entry = entry.ok()?;
            let path = dir.join(entry.file_name());
            let skipped = [".git", ".jj", "node_modules"];
            if !entry.file_type().ok()?.is_dir()
                || skipped.iter().any(|p| path.ends_with(p))
                || listed.contains(&path)
            {
                continue;
            }
            let mut inside = std::fs::read_dir(entry.path()).ok()?;
            if inside.all(|e| e.is_ok_and(|e| e.file_type().is_ok_and(|t| t.is_dir()))) {
                folders.push(path);
            }
        }
    }
    Some(())
}

/// None: what stands there now cannot be told from what stood there before.
struct Stamps {
    shared: Option<Vec<Stamp>>,
    optional: Option<Vec<[Option<Stamp>; 2]>>,
    folders: Option<Vec<Stamp>>,
    files: Vec<Option<Stamp>>,
}

pub(super) struct Still {
    /// The call runs a JS plugin.
    code: bool,
    /// When the provider loaded, which reads the shared inputs too.
    loaded: SystemTime,
    started: SystemTime,
    /// Inputs of every file: the configs and what they extend.
    shared: Vec<String>,
    optional: Vec<String>,
    /// Without a watch, a folder's own stamp stands for the names in it.
    folders: Vec<String>,
    files: Vec<String>,
    stamps: Option<Stamps>,
    watch: Option<Watch>,
}
impl Still {
    /// Before the bytes are proven that the call is keyed by. `loaded` is in
    /// milliseconds since 1970. `tree` has the worktree's folders for a call that
    /// runs a JS plugin, which can look anywhere.
    pub fn start(
        root: &Path,
        loaded: i64,
        shared: Vec<String>,
        files: Vec<String>,
        tree: Option<Vec<PathBuf>>,
    ) -> Option<Self> {
        Self::watching(root, loaded, shared, files, tree, Watch::start)
    }
    fn watching(
        root: &Path,
        loaded: i64,
        shared: Vec<String>,
        files: Vec<String>,
        mut tree: Option<Vec<PathBuf>>,
        watch: impl FnOnce(&Path, &[&Path]) -> Option<Watch>,
    ) -> Option<Self> {
        let loaded = Duration::from_millis(loaded.try_into().unwrap_or(0));
        let loaded = SystemTime::UNIX_EPOCH + loaded;
        if let Some(folders) = &mut tree {
            empty_folders(root, folders)?;
        }
        // A folder comes before those in it, so none can be swapped unseen.
        let mut above: Vec<_> = root.ancestors().skip(1).collect();
        above.reverse();
        above.extend(source::folders(
            shared.iter().chain(&files).map(String::as_str),
        ));
        let resolves = above.len();
        let known: HashSet<_> = above.iter().copied().collect();
        let mut more: Vec<_> = tree.iter().flatten().map(PathBuf::as_path).collect();
        more.retain(|dir| !known.contains(dir));
        above.extend(more);
        let watch = watch(root, &above);
        let name = |path: &Path| path.to_string_lossy().into_owned();
        let folders = match &watch {
            Some(_) => vec![],
            None => above.iter().map(|dir| name(dir)).collect(),
        };
        let mut optional: Vec<_> = state::INSTALL.map(String::from).to_vec();
        for dir in root.ancestors() {
            let names = ["node_modules", "node_modules/.pnpm"];
            let names = names.iter().chain(&oxlint::CONFIG_NAMES);
            optional.extend(names.map(|p| name(&dir.join(p))));
            let modules = dir.join("node_modules");
            // A package manager replaces a scoped package inside its scope.
            for entry in std::fs::read_dir(&modules).into_iter().flatten() {
                if let Ok(entry) = entry
                    && entry.file_name().as_encoded_bytes().starts_with(b"@")
                {
                    optional.push(name(&modules.join(entry.file_name())));
                }
            }
        }
        if tree.is_some() {
            for dir in &above[..resolves] {
                optional.extend(RESOLVES.map(|p| name(&dir.join(p))));
            }
            // Only now, with the watch on: no name came or went since the load.
            for dir in above.iter().filter(|dir| dir.is_relative()) {
                Stamp::folder(root, dir.to_str()?, loaded)?;
            }
        }
        let mut still = Self {
            code: tree.is_some(),
            loaded,
            started: SystemTime::now(),
            shared,
            optional,
            folders,
            files,
            stamps: None,
            watch,
        };
        still.stamps = Some(still.stamps(root));
        Some(still)
    }
    fn stamps(&self, root: &Path) -> Stamps {
        let input = |path: &String, before| Stamp::input(root, path, before);
        let (shared, folders) = (self.shared.iter(), self.folders.iter());
        let optional = self.optional.iter();
        Stamps {
            shared: shared.map(|p| input(p, self.loaded)).collect(),
            optional: (optional.map(|p| Stamp::optional(root, p, self.loaded))).collect(),
            folders: (folders.map(|p| Stamp::folder(root, p, self.started))).collect(),
            files: self.files.iter().map(|p| input(p, self.started)).collect(),
        }
    }
    /// After the call: the files whose every input stood still.
    pub fn kept(self, root: &Path) -> HashSet<String> {
        self.still(root).unwrap_or_default()
    }
    fn still(mut self, root: &Path) -> Option<HashSet<String>> {
        let (then, now) = (self.stamps.take()?, self.stamps(root));
        let named = match self.watch.take() {
            Some(watch) => watch.names(self.code)?,
            None => HashSet::new(),
        };
        let moved = |path: &str| Path::new(path).ancestors().any(|p| named.contains(p));
        // A config can come and go, so its name counts wherever it was seen.
        let config = |p: &Path| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            oxlint::is_oxlint_config_input(&p.to_string_lossy())
                || matches!(&*name, ".git" | ".jj")
                || self.code
                    && p.is_absolute()
                    && (RESOLVES.contains(&&*name) || name.starts_with("tsconfig"))
        };
        // Through a link the tool's own path to the root has other folders above.
        if root.canonicalize().ok()? != root
            || now.shared? != then.shared?
            || now.optional? != then.optional?
            || now.folders? != then.folders?
            || self.shared.iter().any(|p| moved(p))
            || named.iter().any(|p| config(p))
        {
            return None;
        }
        let files = self
            .files
            .into_iter()
            .zip(then.files.iter().zip(&now.files));
        let kept = files.filter(|(p, (then, now))| then.is_some() && then == now && !moved(p));
        Some(kept.map(|(path, _)| path).collect())
    }
}

/// The kernel queues an event before the change's system call returns: once the
/// tool has ended, nothing that it can have read is still on its way.
#[cfg(target_os = "linux")]
struct Watch {
    fd: std::os::fd::OwnedFd,
    folders: HashMap<i32, PathBuf>,
}
#[cfg(target_os = "linux")]
impl Watch {
    fn start(root: &Path, folders: &[&Path]) -> Option<Self> {
        use rustix::fs::inotify::{CreateFlags, WatchFlags as On, add_watch, init};
        let on = On::MODIFY | On::ATTRIB | On::CREATE | On::DELETE | On::MOVED_FROM | On::MOVED_TO;
        let on = on | On::DELETE_SELF | On::MOVE_SELF | On::ONLYDIR | On::DONT_FOLLOW;
        let fd = init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC).ok()?;
        let ids = folders.iter().map(|dir| {
            let at = add_watch(&fd, root.join(dir), on).ok()?;
            Some((at, dir.to_path_buf()))
        });
        let folders = ids.collect::<Option<_>>()?;
        Some(Self { fd, folders })
    }
    /// Every name that moved. None when a folder itself did, or events were lost,
    /// or with `code` when a name of the worktree came or went.
    fn names(self, code: bool) -> Option<HashSet<PathBuf>> {
        use rustix::fs::inotify::ReadFlags as On;
        use std::{ffi::OsStr, mem::MaybeUninit, os::unix::ffi::OsStrExt};
        let mut buffer = [MaybeUninit::uninit(); 16 * 1024];
        let mut events = rustix::fs::inotify::Reader::new(&self.fd, &mut buffer);
        let mut names = HashSet::new();
        loop {
            match events.next() {
                Ok(event) => {
                    let folder = self.folders.get(&event.wd())?;
                    let name = event.file_name()?;
                    let came = On::CREATE | On::DELETE | On::MOVED_FROM | On::MOVED_TO;
                    if code && folder.is_relative() && event.events().intersects(came) {
                        return None;
                    }
                    names.insert(folder.join(OsStr::from_bytes(name.to_bytes())));
                }
                Err(rustix::io::Errno::AGAIN) => return Some(names),
                Err(_) => return None,
            }
        }
    }
}
#[cfg(not(target_os = "linux"))]
enum Watch {}
#[cfg(not(target_os = "linux"))]
impl Watch {
    fn start(_: &Path, _: &[&Path]) -> Option<Self> {
        None
    }
    fn names(self, _: bool) -> Option<HashSet<PathBuf>> {
        match self {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Which of `a.js`, `b.js` and `d/e.js` stay, by the kernel's names and by
    /// stamps. `loading` runs after the provider loaded, `during` in the call.
    fn kept(loading: impl Fn(&Path), during: impl Fn(&Path)) -> [Vec<String>; 2] {
        kept_by(false, loading, during)
    }
    /// `js`: the call runs a plugin's code.
    fn kept_by(js: bool, loading: impl Fn(&Path), during: impl Fn(&Path)) -> [Vec<String>; 2] {
        [true, false].map(|watched| {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path().canonicalize().unwrap().join("tree");
            fs::create_dir(&root).unwrap();
            for dir in ["d", "more", "none/none", "node_modules/@s/p"] {
                fs::create_dir_all(root.join(dir)).unwrap();
            }
            fs::write(root.join("more/x.txt"), "old").unwrap();
            for name in ["a.js", "b.js", "d/e.js", "extended.json", "note.txt"] {
                fs::write(root.join(name), "old").unwrap();
            }
            std::thread::sleep(TICK * 3);
            let loaded = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
            let loaded = loaded.unwrap().as_millis() as i64;
            loading(&root);
            std::thread::sleep(TICK * 3);
            let files = ["a.js", "b.js", "d/e.js"].map(String::from).to_vec();
            let shared = vec!["extended.json".into()];
            let start = |root: &Path, folders: &[&Path]| {
                (watched.then(|| Watch::start(root, folders))).flatten()
            };
            let tree = js.then(|| ["", "d", "more"].map(PathBuf::from).to_vec());
            let still = Still::watching(&root, loaded, shared, files, tree, start);
            during(&root);
            let mut kept: Vec<_> = still.map(|s| s.kept(&root)).into_iter().flatten().collect();
            kept.sort();
            kept
        })
    }
    /// By stamps a new name in any folder above counts, and tests beside this one
    /// make theirs in the temporary folder: then nothing is kept.
    #[track_caller]
    fn only(by: [Vec<String>; 2], paths: &[&str]) {
        let certain = usize::from(cfg!(target_os = "linux"));
        assert!(by[..certain].iter().all(|kept| kept == paths), "{by:?}");
        let rest = &by[certain..];
        assert!(
            rest.iter().all(|kept| kept == paths || kept.is_empty()),
            "{by:?}"
        );
    }
    fn there_and_back(path: PathBuf) {
        fs::write(&path, "new").unwrap();
        fs::write(path, "old").unwrap();
    }
    fn come_and_gone(path: PathBuf) {
        fs::write(&path, "new").unwrap();
        fs::remove_file(path).unwrap();
    }
    const ALL: [&str; 3] = ["a.js", "b.js", "d/e.js"];

    #[test]
    fn an_unrelated_change_keeps_every_file() {
        let by = kept(|_| (), |root| there_and_back(root.join("note.txt")));
        only(by, &ALL);
        // A test runner's own file beside the config: only its name tells it apart.
        let by = kept(|_| (), |root| come_and_gone(root.join("made.mjs")));
        let watched: &[&str] = if cfg!(target_os = "linux") { &ALL } else { &[] };
        assert_eq!(by, [watched, &[]]);
    }
    #[test]
    fn a_change_back_to_the_same_bytes_is_a_change() {
        let by = kept(|_| (), |root| there_and_back(root.join("b.js")));
        only(by, &["a.js", "d/e.js"]);
        let by = kept(|_| (), |root| there_and_back(root.join("extended.json")));
        assert!(by.iter().all(Vec::is_empty), "{by:?}");
        let above = "../.oxlintrc.json";
        for name in [
            ".oxlintrc.json",
            ".eslintignore",
            "d/oxlint.config.ts",
            above,
        ] {
            let by = kept(|_| (), |root| come_and_gone(root.join(name)));
            assert!(by.iter().all(Vec::is_empty), "{name}: {by:?}");
        }
    }
    #[test]
    fn a_shared_input_that_moved_since_the_provider_loaded_keeps_nothing() {
        let extended = |root: &Path| there_and_back(root.join("extended.json"));
        // An install that has not written its lockfile yet.
        let install = |root: &Path| {
            let p = root.join("node_modules/@s/p");
            fs::rename(&p, root.join("node_modules/@s/.p")).unwrap();
            fs::create_dir(p).unwrap();
        };
        for by in [
            kept(extended, |_| ()),
            kept(install, |_| ()),
            kept(|_| (), install),
        ] {
            assert!(by.iter().all(Vec::is_empty), "{by:?}");
        }
    }
    #[test]
    fn with_a_plugin_no_name_may_come_or_go() {
        let none = |by: [Vec<String>; 2], what: &str| {
            assert!(by.iter().all(Vec::is_empty), "{what}: {by:?}");
        };
        for name in ["tsconfig.json", "d/x", "more/a.tmp", "none/none/x"] {
            let gone = |root: &Path| come_and_gone(root.join(name));
            none(kept_by(true, |_| (), gone), name);
            none(kept_by(true, gone, |_| ()), name);
        }
        let above = |root: &Path| come_and_gone(root.join("../tsconfig.json"));
        none(kept_by(true, |_| (), above), "above");
        let save = |root: &Path| {
            fs::write(root.join("note.tmp"), "new").unwrap();
            fs::rename(root.join("note.tmp"), root.join("note.txt")).unwrap();
        };
        none(kept_by(true, |_| (), save), "a save by a rename");
        let by = kept_by(true, |_| (), |root| there_and_back(root.join("note.txt")));
        only(by, &ALL);
    }
    #[test]
    fn a_stamp_that_cannot_tell_a_second_write_is_none() {
        let by = kept(
            |root| fs::hard_link(root.join("a.js"), root.join("../a")).unwrap(),
            |_| (),
        );
        only(by, &["b.js", "d/e.js"]);
    }
    #[test]
    fn a_folder_that_was_away_loses_its_files() {
        let by = kept(
            |_| (),
            |root| {
                let (d, away) = (root.join("d"), root.join("away"));
                fs::rename(&d, &away).unwrap();
                fs::create_dir(&d).unwrap();
                fs::write(d.join("e.js"), "new").unwrap();
                fs::remove_dir_all(&d).unwrap();
                fs::rename(&away, &d).unwrap();
            },
        );
        assert!(by.iter().flatten().all(|p| p != "d/e.js"), "{by:?}");
    }
}
