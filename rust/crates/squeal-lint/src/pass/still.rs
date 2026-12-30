//! Proof that nothing a lint call reads by its path moved while it ran (032-1209).
//! Equal bytes before and after prove nothing: the tool can have read what stood
//! there between. So each input keeps the identity that no write gives back, and
//! the kernel names what moved in the folders above. What it cannot tell moved.
use super::*;
use std::{
    collections::BTreeSet,
    fs::Metadata,
    os::unix::fs::MetadataExt,
    path::PathBuf,
    time::{Duration, SystemTime},
};

/// More than the coarsest clock tick that stamps a change. Two writes within one
/// tick leave the same stamp.
const TICK: Duration = Duration::from_millis(20);
/// What can change a call in any folder above an input, there or not.
const ABOVE: [&str; 4] = [
    ".gitignore",
    "package.json",
    "node_modules",
    "node_modules/.pnpm",
];

#[derive(PartialEq)]
struct Stamp([i64; 7]);
impl Stamp {
    fn of(s: &Metadata, before: SystemTime) -> Option<Self> {
        let changed = Duration::new(s.ctime().try_into().ok()?, s.ctime_nsec() as u32);
        (SystemTime::UNIX_EPOCH + changed + TICK < before).then_some(Self([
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

/// None: what stands there now cannot be told from what stood there before.
struct Stamps {
    shared: Option<Vec<Stamp>>,
    optional: Option<Vec<[Option<Stamp>; 2]>>,
    folders: Option<Vec<Stamp>>,
    files: Vec<Option<Stamp>>,
}

pub(super) struct Still {
    tool: LintTool,
    /// When the provider loaded, which reads the shared inputs too.
    loaded: SystemTime,
    started: SystemTime,
    /// Inputs of every file: configs, plugins and their imports.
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
    /// milliseconds since 1970.
    pub fn start(
        root: &Path,
        tool: LintTool,
        loaded: i64,
        shared: Vec<String>,
        files: Vec<String>,
    ) -> Self {
        Self::watching(root, tool, loaded, shared, files, Watch::start)
    }
    fn watching(
        root: &Path,
        tool: LintTool,
        loaded: i64,
        shared: Vec<String>,
        files: Vec<String>,
        watch: impl FnOnce(&Path, &BTreeSet<&Path>) -> Option<Watch>,
    ) -> Self {
        let above = source::folders(shared.iter().chain(&files).map(String::as_str));
        let watch = watch(root, &above);
        let name = |path: &Path| path.to_string_lossy().into_owned();
        let folders = match &watch {
            Some(_) => vec![],
            None => above.iter().map(|dir| name(dir)).collect(),
        };
        let mut optional: Vec<_> = state::INSTALL.map(String::from).to_vec();
        for dir in &above {
            optional.extend(ABOVE.map(|p| name(&dir.join(p))));
            let modules = dir.join("node_modules");
            // A package manager replaces a scoped package inside its scope.
            for entry in std::fs::read_dir(root.join(&modules)).into_iter().flatten() {
                if let Ok(entry) = entry
                    && entry.file_name().as_encoded_bytes().starts_with(b"@")
                {
                    optional.push(name(&modules.join(entry.file_name())));
                }
            }
        }
        let loaded = Duration::from_millis(loaded.try_into().unwrap_or(0));
        let mut still = Self {
            tool,
            loaded: SystemTime::UNIX_EPOCH + loaded,
            started: SystemTime::now(),
            shared,
            optional,
            folders,
            files,
            stamps: None,
            watch,
        };
        still.stamps = Some(still.stamps(root));
        still
    }
    fn stamps(&self, root: &Path) -> Stamps {
        let input = |path: &String, before| Stamp::input(root, path, before);
        let (shared, folders) = (self.shared.iter(), self.folders.iter());
        let optional = self.optional.iter();
        Stamps {
            shared: shared.map(|p| input(p, self.loaded)).collect(),
            optional: (optional.map(|p| Stamp::optional(root, p, self.loaded))).collect(),
            folders: folders.map(|p| input(p, self.started)).collect(),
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
            Some(watch) => watch.names()?,
            None => HashSet::new(),
        };
        let moved = |path: &str| Path::new(path).ancestors().any(|p| named.contains(p));
        // A config can come and go, so its name counts wherever it was seen.
        if now.shared? != then.shared?
            || now.optional? != then.optional?
            || now.folders? != then.folders?
            || self.shared.iter().any(|p| moved(p))
            || (named.iter()).any(|p| state::config(self.tool, &p.to_string_lossy()))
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
    fn start(root: &Path, folders: &BTreeSet<&Path>) -> Option<Self> {
        use rustix::fs::inotify::{CreateFlags, WatchFlags as On, add_watch, init};
        let on = On::MODIFY | On::ATTRIB | On::CREATE | On::DELETE | On::MOVED_FROM | On::MOVED_TO;
        let on = on | On::DELETE_SELF | On::MOVE_SELF | On::ONLYDIR | On::DONT_FOLLOW;
        let fd = init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC).ok()?;
        // A folder comes before those in it, so none can be swapped unseen.
        let ids = folders.iter().map(|dir| {
            let at = add_watch(&fd, root.join(dir), on).ok()?;
            Some((at, dir.to_path_buf()))
        });
        let folders = ids.collect::<Option<_>>()?;
        Some(Self { fd, folders })
    }
    /// Every name that moved. None when a folder itself did, or events were lost.
    fn names(self) -> Option<HashSet<PathBuf>> {
        use std::{ffi::OsStr, mem::MaybeUninit, os::unix::ffi::OsStrExt};
        let mut buffer = [MaybeUninit::uninit(); 16 * 1024];
        let mut events = rustix::fs::inotify::Reader::new(&self.fd, &mut buffer);
        let mut names = HashSet::new();
        loop {
            match events.next() {
                Ok(event) => {
                    let folder = self.folders.get(&event.wd())?;
                    let name = event.file_name()?;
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
    fn start(_: &Path, _: &BTreeSet<&Path>) -> Option<Self> {
        None
    }
    fn names(self) -> Option<HashSet<PathBuf>> {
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
        [true, false].map(|watched| {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path().canonicalize().unwrap();
            for dir in ["d", "node_modules", "node_modules/@s", "node_modules/@s/p"] {
                fs::create_dir(root.join(dir)).unwrap();
            }
            for name in ["a.js", "b.js", "d/e.js", "plugin.js", "note.txt"] {
                fs::write(root.join(name), "old").unwrap();
            }
            std::thread::sleep(TICK * 3);
            let loaded = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
            let loaded = loaded.unwrap().as_millis() as i64;
            loading(&root);
            std::thread::sleep(TICK * 3);
            let files = ["a.js", "b.js", "d/e.js"].map(String::from).to_vec();
            let shared = vec!["plugin.js".into()];
            let start = |root: &Path, folders: &BTreeSet<&Path>| {
                (watched.then(|| Watch::start(root, folders))).flatten()
            };
            let tool = LintTool::Oxlint;
            let still = Still::watching(&root, tool, loaded, shared, files, start);
            during(&root);
            let mut kept: Vec<_> = still.kept(&root).into_iter().collect();
            kept.sort();
            kept
        })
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
        assert_eq!(by, [ALL, ALL]);
        // A test runner's own file beside the config: only its name tells it apart.
        let by = kept(|_| (), |root| come_and_gone(root.join("made.mjs")));
        let watched: &[&str] = if cfg!(target_os = "linux") { &ALL } else { &[] };
        assert_eq!(by, [watched, &[]]);
    }
    #[test]
    fn a_change_back_to_the_same_bytes_is_a_change() {
        let by = kept(|_| (), |root| there_and_back(root.join("b.js")));
        assert_eq!(by, [["a.js", "d/e.js"], ["a.js", "d/e.js"]]);
        let by = kept(|_| (), |root| there_and_back(root.join("plugin.js")));
        assert!(by.iter().all(Vec::is_empty), "{by:?}");
        for name in [".oxlintrc.json", ".eslintignore", "d/oxlint.config.ts"] {
            let by = kept(|_| (), |root| come_and_gone(root.join(name)));
            assert!(by.iter().all(Vec::is_empty), "{name}: {by:?}");
        }
    }
    #[test]
    fn a_shared_input_that_moved_since_the_provider_loaded_keeps_nothing() {
        let plugin = |root: &Path| there_and_back(root.join("plugin.js"));
        // An install that has not written its lockfile yet.
        let install = |root: &Path| {
            let p = root.join("node_modules/@s/p");
            fs::rename(&p, root.join("node_modules/@s/.p")).unwrap();
            fs::create_dir(p).unwrap();
        };
        for by in [
            kept(plugin, |_| ()),
            kept(install, |_| ()),
            kept(|_| (), install),
        ] {
            assert!(by.iter().all(Vec::is_empty), "{by:?}");
        }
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
