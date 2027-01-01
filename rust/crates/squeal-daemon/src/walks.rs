//! The walks that the worktrees of a clone share (032-1082), beside its store
//! but not in it: stable reads and checks that one. A cache, so it may be
//! deleted at any time, and whatever cannot be read counts as not there.
//!
//! One file for each `WalkScope`, replaced as a whole, with a digest at its
//! end. So nobody reads the list of one walk with the print of another.
mod marks;
use crate::scratch::Scratch;
use squeal_engine::assembly::{WalkMark, WalkPrint, WalkScope, WalkStore};
use squeal_keys::{
    digest::{hex, sha256},
    packages::{PackageImport, RunnerPackages},
};
use squeal_store::repos::TestFileRef;
use squeal_wire::runner::{Closure, FileImports};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, DirBuilder, OpenOptions},
    hash::Hash,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

/// Another number whenever what the runner says of a walk decides more than
/// before whether it may be shared: what an older one stored is then walked
/// again. Of 1 a list can lack an import that led nowhere (032-1244).
const FORMAT: &[u8] = b"squeal walks 2\n";
/// Of each test file: the states that branches switch between.
const PER_FILE: usize = 4;
/// Beyond these the files that were longest not written go.
const SCOPES: usize = 16;
const BYTES: u64 = 64 << 20;

const WALKS: &str = "walks";

pub(crate) struct Walks {
    folder: PathBuf,
}

/// Two worktrees that store at once: the second adds to the first. One daemon
/// serves a clone.
static WRITES: Mutex<()> = Mutex::new(());

struct Row {
    print: WalkPrint,
    walk: Closure,
}

impl Walks {
    pub fn new(scratch: &Scratch) -> io::Result<Self> {
        Ok(Self {
            folder: scratch.walks()?,
        })
    }

    fn path(&self, scope: &WalkScope) -> PathBuf {
        self.folder.join(format!("{}.{WALKS}", hex(scope)))
    }

    fn create(&self) -> io::Result<()> {
        let mut new = DirBuilder::new();
        new.recursive(true).mode(0o700).create(&self.folder)
    }

    /// None where nothing is, or nothing that this version can read.
    fn load(&self, scope: &WalkScope) -> io::Result<Vec<Row>> {
        let bytes = match fs::read(self.path(scope)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
            read => read?,
        };
        Ok(decode(&bytes).unwrap_or_default())
    }

    fn replace(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let new = self.folder.join(format!("new.{}", std::process::id()));
        let mut open = OpenOptions::new();
        open.write(true).create(true).truncate(true).mode(0o600);
        let written = open
            .custom_flags(libc::O_NOFOLLOW)
            .open(&new)
            .and_then(|mut file| file.write_all(bytes))
            .and_then(|()| fs::rename(&new, path));
        if written.is_err() {
            let _ = fs::remove_file(&new);
        }
        written
    }

    /// Only files of this module. Those that were longest not written go.
    fn prune(&self, kind: &str, most: usize) -> io::Result<()> {
        let mut all = vec![];
        for entry in fs::read_dir(&self.folder)? {
            let entry = entry?;
            let path = entry.path();
            let meta = entry.metadata()?;
            if meta.is_file() && path.extension().is_some_and(|e| e == kind) {
                all.push((meta.modified()?, meta.len(), path));
            }
        }
        all.sort_unstable_by(|a, b| b.cmp(a));
        let mut size = 0;
        for (n, (_, len, path)) in all.into_iter().enumerate() {
            size += len;
            if n > 0 && (n >= most || size > BYTES) {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}

impl WalkStore for Walks {
    fn is_empty(&self) -> bool {
        let Ok(mut entries) = fs::read_dir(&self.folder) else {
            return true;
        };
        let is = |e: io::Result<fs::DirEntry>| {
            e.is_ok_and(|e| e.path().extension().is_some_and(|e| e == WALKS))
        };
        !entries.any(is)
    }

    fn read(
        &self,
        scope: &WalkScope,
        files: &HashSet<&TestFileRef>,
    ) -> io::Result<Vec<(WalkPrint, Closure)>> {
        let rows = self.load(scope)?.into_iter();
        let asked = rows.filter(|row| files.contains(&row.walk.test_file));
        Ok(asked.map(|row| (row.print, row.walk)).collect())
    }

    fn write(&self, walks: &[(WalkScope, WalkPrint, Closure)]) -> io::Result<()> {
        if walks.is_empty() {
            return Ok(());
        }
        self.create()?;
        let _one = WRITES.lock().unwrap();
        let scopes: HashSet<_> = walks.iter().map(|(scope, ..)| scope).collect();
        for scope in scopes {
            let old = self.load(scope)?;
            let new = walks.iter().filter(|(s, ..)| s == scope);
            let new = new.map(|(_, print, walk)| (print, walk));
            let mut kept: HashMap<&TestFileRef, Vec<&WalkPrint>> = HashMap::new();
            let mut rows = vec![];
            for (print, walk) in new.chain(old.iter().map(|r| (&r.print, &r.walk))) {
                let prints = kept.entry(&walk.test_file).or_default();
                if prints.len() < PER_FILE && !prints.contains(&print) {
                    prints.push(print);
                    rows.push((print, walk));
                }
            }
            self.replace(&self.path(scope), &encode(&rows))?;
        }
        self.prune(WALKS, SCOPES)
    }

    fn marks(&self, root: &Path) -> HashSet<WalkMark> {
        marks::read(self, root)
    }
    fn mark(&self, root: &Path, new: &[WalkMark]) -> io::Result<()> {
        marks::write(self, root, new)
    }
}

/// Equal values, once each.
struct Table<T>(HashMap<T, u64>, Vec<u8>);

impl<T: Hash + Eq> Default for Table<T> {
    fn default() -> Self {
        Self(HashMap::new(), vec![])
    }
}

impl<T: Hash + Eq> Table<T> {
    fn id(&mut self, value: T, write: impl FnOnce(&mut Vec<u8>)) -> u64 {
        let next = self.0.len() as u64;
        *self.0.entry(value).or_insert_with(|| {
            write(&mut self.1);
            next
        })
    }
}

fn number(out: &mut Vec<u8>, mut n: u64) {
    while n > 0x7f {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}
fn numbers(out: &mut Vec<u8>, list: &[u64]) {
    number(out, list.len() as u64);
    list.iter().for_each(|&n| number(out, n));
}

fn encode(rows: &[(&WalkPrint, &Closure)]) -> Vec<u8> {
    let (mut texts, mut modules) = (Table::default(), Table::default());
    let mut body = vec![];
    let mut count = 0;
    for (print, walk) in rows {
        let mut text = |t: &str| {
            texts.id(t.to_owned(), |out| {
                number(out, t.len() as u64);
                out.extend_from_slice(t.as_bytes());
            })
        };
        // The engine offers no other.
        let (Some(imports), Some(packages)) = (&walk.imports, &walk.packages) else {
            continue;
        };
        let names = |list: &[PackageImport]| -> Option<Vec<(String, bool, String)>> {
            let one =
                |p: &PackageImport| Some((p.from.clone(), p.manifest, p.name.as_str()?.into()));
            list.iter().map(one).collect()
        };
        let (Some(led), Some(runner)) = (names(&packages.imports), names(&packages.runner)) else {
            continue;
        };
        count += 1;
        body.extend_from_slice(*print);
        let file = &walk.test_file;
        let mut own = vec![text(&file.project), text(&file.path)];
        numbers(&mut body, &own);
        own.clear();
        own.extend(walk.paths.iter().map(|p| text(p)));
        numbers(&mut body, &own);
        own.clear();
        for i in imports {
            let fixed = [text(&i.path), text(&i.sha1)];
            let led: Vec<_> = i.static_paths.iter().map(|p| text(p)).collect();
            let later: Vec<_> = i.dynamic.iter().map(|p| text(p)).collect();
            let mut module = vec![];
            numbers(&mut module, &fixed);
            numbers(&mut module, &led);
            numbers(&mut module, &later);
            own.push(modules.id(module.clone(), |out| out.extend_from_slice(&module)));
        }
        numbers(&mut body, &own);
        for list in [led, runner] {
            number(&mut body, list.len() as u64);
            for (from, manifest, name) in list {
                numbers(&mut body, &[text(&from), text(&name), u64::from(manifest)]);
            }
        }
        own.clear();
        own.extend(packages.builtins.iter().map(|b| text(b)));
        numbers(&mut body, &own);
    }
    let mut out = FORMAT.to_vec();
    for table in [&texts.0.len(), &modules.0.len(), &count] {
        number(&mut out, *table as u64);
    }
    out.extend(texts.1);
    out.extend(modules.1);
    out.extend(body);
    let end = sha256(&[&out]);
    out.extend_from_slice(&end);
    out
}

/// Reads what `encode` wrote. The digest was right, so a `None` is a fault here.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (now, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(now)
    }
    fn number(&mut self) -> Option<usize> {
        let mut n = 0_u64;
        for shift in (0..64).step_by(7) {
            let byte = self.take(1)?[0];
            n |= u64::from(byte & 0x7f).checked_shl(shift)?;
            if byte < 0x80 {
                return usize::try_from(n).ok();
            }
        }
        None
    }
    fn of<T: Clone>(&mut self, table: &[T]) -> Option<Vec<T>> {
        let count = self.number()?;
        (0..count)
            .map(|_| table.get(self.number()?).cloned())
            .collect()
    }
    fn packages(&mut self, texts: &[Arc<str>]) -> Option<Vec<PackageImport>> {
        let count = self.number()?;
        let one = |_| {
            (self.number()? == 3).then_some(())?;
            let from = texts.get(self.number()?)?.to_string();
            let name = texts.get(self.number()?)?;
            Some(PackageImport {
                from,
                name: (&**name).into(),
                manifest: self.number()? == 1,
            })
        };
        (0..count).map(one).collect()
    }
}

fn decode(bytes: &[u8]) -> Option<Vec<Row>> {
    let (body, end) = bytes.split_at_checked(bytes.len().checked_sub(32)?)?;
    if sha256(&[body]) != end {
        return None;
    }
    let mut b = Bytes(body.strip_prefix(FORMAT)?);
    let (texts, modules, rows) = (b.number()?, b.number()?, b.number()?);
    let text = |_| {
        let len = b.number()?;
        std::str::from_utf8(b.take(len)?).ok().map(Arc::from)
    };
    let texts: Vec<Arc<str>> = (0..texts).map(text).collect::<Option<_>>()?;
    let module = |_| {
        let fixed = b.of(&texts)?;
        let [path, sha1] = fixed.as_slice() else {
            return None;
        };
        Some(Arc::new(FileImports {
            path: path.clone(),
            sha1: sha1.to_string(),
            static_paths: b.of(&texts)?,
            dynamic: b.of(&texts)?,
        }))
    };
    let modules: Vec<_> = (0..modules).map(module).collect::<Option<_>>()?;
    let row = |_| {
        let print = b.take(32)?.try_into().ok()?;
        let file = b.of(&texts)?;
        let [project, path] = file.as_slice() else {
            return None;
        };
        let paths = b.of(&texts)?;
        let imports = b.of(&modules)?;
        let packages = RunnerPackages {
            imports: b.packages(&texts)?,
            runner: b.packages(&texts)?,
            builtins: b.of(&texts)?.iter().map(|t| t.to_string()).collect(),
        };
        let walk = Closure {
            test_file: TestFileRef::new(&**project, &**path),
            paths,
            packages: Some(packages),
            imports: Some(imports),
            globs: None,
            own_walk: false,
        };
        Some(Row { print, walk })
    };
    (0..rows).map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn walk(file: &str, paths: &[&str]) -> Closure {
        let names = |list: &[&str]| list.iter().map(|&p| Arc::from(p)).collect::<Vec<_>>();
        let import = |name: &str, manifest| PackageImport {
            from: "test".into(),
            name: name.into(),
            manifest,
        };
        Closure {
            test_file: TestFileRef::new("app", file),
            paths: names(paths),
            packages: Some(RunnerPackages {
                imports: vec![import("dep", false), import("@s/dep", true)],
                builtins: vec!["fs".into()],
                runner: vec![import("vitest", false)],
            }),
            imports: Some(vec![Arc::new(FileImports {
                path: file.into(),
                sha1: "ab".into(),
                static_paths: names(paths),
                dynamic: names(&["later.ts"]),
            })]),
            globs: None,
            own_walk: false,
        }
    }
    pub fn walks(folder: &Path) -> Walks {
        Walks {
            folder: folder.join("walks"),
        }
    }
    pub fn read(store: &Walks, scope: u8, file: &str) -> Vec<(u8, String)> {
        let file = TestFileRef::new("app", file);
        let found = store.read(&[scope; 32], &HashSet::from([&file])).unwrap();
        let found = found.into_iter();
        found.map(|(p, w)| (p[0], format!("{w:?}"))).collect()
    }

    #[test]
    fn a_walk_comes_back_as_it_was_and_only_under_its_scope() {
        let dir = tempfile::tempdir().unwrap();
        let store = walks(dir.path());
        assert!(store.is_empty());
        let (a, b) = (walk("a.ts", &["a.ts", "x.ts"]), walk("b.ts", &["é.ts"]));
        let (a_text, b_text) = (format!("{a:?}"), format!("{b:?}"));
        store
            .write(&[([1; 32], [7; 32], a), ([2; 32], [8; 32], b)])
            .unwrap();
        assert!(!store.is_empty());
        assert_eq!(read(&store, 1, "a.ts"), [(7, a_text)]);
        assert_eq!(read(&store, 2, "b.ts"), [(8, b_text)]);
        assert_eq!(read(&store, 2, "a.ts"), []);
        assert_eq!(read(&store, 3, "a.ts"), []);
    }

    #[test]
    fn the_newest_few_of_a_file_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let store = walks(dir.path());
        for print in 1..=6 {
            let new = walk("a.ts", &[&format!("{print}.ts")]);
            store.write(&[([1; 32], [print; 32], new)]).unwrap();
        }
        let prints = |store: &Walks| -> Vec<u8> {
            read(store, 1, "a.ts").into_iter().map(|(p, _)| p).collect()
        };
        assert_eq!(prints(&store), [6, 5, 4, 3]);
        store
            .write(&[([1; 32], [4; 32], walk("a.ts", &["4.ts"]))])
            .unwrap();
        assert_eq!(prints(&store), [4, 6, 5, 3]);
    }

    /// Whole and under the right scope, but by the rules of an older one.
    #[test]
    fn a_walk_that_an_older_version_stored_is_not_there() {
        let dir = tempfile::tempdir().unwrap();
        let store = walks(dir.path());
        let one = |file: &str| [([1; 32], [7; 32], walk(file, &[file]))];
        store.write(&one("a.ts")).unwrap();
        let path = store.path(&[1; 32]);
        let mut old = fs::read(&path).unwrap();
        old[FORMAT.len() - 2] = b'1';
        let end = old.len() - 32;
        let digest = sha256(&[&old[..end]]);
        old[end..].copy_from_slice(&digest);
        fs::write(&path, old).unwrap();
        assert_eq!(read(&store, 1, "a.ts"), []);
        // Nor does it come back with the next one.
        store.write(&one("b.ts")).unwrap();
        assert_eq!(read(&store, 1, "a.ts"), []);
        assert_eq!(read(&store, 1, "b.ts").len(), 1);
    }

    /// Two worktrees that store at once lose nothing, and a reader never sees
    /// a list with the print of another one.
    #[test]
    fn many_that_store_and_read_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let store = walks(dir.path());
        std::thread::scope(|s| {
            for n in 0..8_u8 {
                let store = &store;
                s.spawn(move || {
                    let file = format!("{n}.ts");
                    for print in 0..10 {
                        let new = walk(&file, &[&format!("{print}.ts")]);
                        store.write(&[([1; 32], [print; 32], new)]).unwrap();
                        for (print, text) in read(store, 1, &file) {
                            assert!(text.contains(&format!("\"{print}.ts\"")), "{text}");
                        }
                    }
                });
            }
        });
        for n in 0..8 {
            assert_eq!(read(&store, 1, &format!("{n}.ts")).len(), PER_FILE);
        }
    }

    #[test]
    fn a_file_with_one_wrong_byte_counts_as_not_there() {
        let dir = tempfile::tempdir().unwrap();
        let store = walks(dir.path());
        store
            .write(&[([1; 32], [7; 32], walk("a.ts", &["a.ts"]))])
            .unwrap();
        let path = store.path(&[1; 32]);
        let good = fs::read(&path).unwrap();
        for at in [0, FORMAT.len() + 4, good.len() - 1] {
            let mut bad = good.clone();
            bad[at] ^= 1;
            fs::write(&path, bad).unwrap();
            assert_eq!(read(&store, 1, "a.ts"), []);
        }
        fs::write(&path, &good[..good.len() / 2]).unwrap();
        assert_eq!(read(&store, 1, "a.ts"), []);
    }

    #[test]
    fn old_scopes_go() {
        let dir = tempfile::tempdir().unwrap();
        let store = walks(dir.path());
        for scope in 0..SCOPES as u8 + 3 {
            store
                .write(&[([scope; 32], [1; 32], walk("a.ts", &["a.ts"]))])
                .unwrap();
            // The times of a file system have steps.
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        let there = (0..SCOPES as u8 + 3).filter(|&s| !read(&store, s, "a.ts").is_empty());
        assert_eq!(
            there.collect::<Vec<_>>(),
            (3..SCOPES as u8 + 3).collect::<Vec<_>>()
        );
    }
}
