import sys, pathlib, shutil
label, here = sys.argv[1], pathlib.Path(sys.argv[2])
d = pathlib.Path('rust/crates/squeal-daemon')
def sub(path, old, new, n=1):
    s = path.read_text(); assert s.count(old) == n, (str(path), old, s.count(old)); path.write_text(s.replace(old, new))
def add(path, text):
    path.write_text(path.read_text() + text)
sh = d/'src/registration/shared'
(sh/'take').mkdir(exist_ok=True)
shutil.copy(here/'review.rs', sh/'take/review.rs')
add(sh/'take.rs', '\n#[cfg(all(test, feature = "dev-harness"))]\npub(super) mod review;\n')
sub(sh/'mod.rs', 'Step::Committed(()) => return Ok(()),', 'Step::Committed(()) => {\n #[cfg(all(test, feature = "dev-harness"))]\n take::review::between();\n return Ok(());\n }')
add(d/'src/lib.rs', '\n#[cfg(all(test, feature = "dev-harness"))]\n#[path = "../tests/common/engine/mod.rs"]\nmod review_engine;\n')
add(d/'src/registration/analysis/mod.rs', '\n#[cfg(all(test, feature = "dev-harness"))]\npub(in crate::registration) use walks::ReviewLists;\n')
add(d/'src/registration/analysis/walks.rs', '''
#[cfg(all(test, feature = "dev-harness"))]
#[derive(Default)]
pub(in crate::registration) struct ReviewLists(Walks);
#[cfg(all(test, feature = "dev-harness"))]
impl ReviewLists {
    pub fn stage(&mut self, e: &WorktreeEngine) {
        if let Some((_, Write::Inventory(index))) = e.pending() {
            let files = (e.inventory_files()).filter_map(|f| index.get(e.ledger(), &f).map(|key| (f, key)));
            self.0.stage(e.ledger(), files, &HashMap::new()).unwrap();
        }
    }
    pub fn acknowledge(&mut self) {
        self.0.acknowledge();
    }
    pub fn view(&self) -> ListsView {
        self.0.view()
    }
}
''')
add(d/'tests/common/engine/journal.rs', '''
impl Repo {
    /// Another clone with its own store, for what CI would run.
    pub fn cloned(from: &Path) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("repo");
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        git(&root, &["clone", "-q", from.to_str().unwrap(), "."]);
        fs::create_dir(root.join("node_modules")).unwrap();
        let scratch = Scratch::initialize(&root).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        Self { writer: writers.writer(StoreKind::Main), scratch, root, _writers: writers, _tmp: tmp }
    }
}
''')
j = d/'src/journal/mod.rs'
add(j, '''
/// Imports noticed, those that taught something, with a candidate, and skipped.
#[cfg(test)]
pub(crate) static REVIEW_SYNC: [std::sync::atomic::AtomicUsize; 4] = [const { std::sync::atomic::AtomicUsize::new(0) }; 4];
''')
count = '''#[cfg(test)]
        if imported {
            for (n, yes) in [true, changed, %s, !(changed || restore.is_some() || lost || %s)].into_iter().enumerate() {
                REVIEW_SYNC[n].fetch_add(usize::from(yes), std::sync::atomic::Ordering::Relaxed);
            }
        }
        '''
if label == 'base':
    sub(j, '    #[cfg(feature = "dev-harness")]\n    pub fn replay_stats', '''    #[cfg(feature = "dev-harness")]
    pub fn enable_result_lookup(&mut self) {
        let scratch = self.scratch.clone();
        let id = self.engine.worktree().to_owned();
        self.engine.dormant_results(move |files| {
            writer::snapshot(&scratch, StoreKind::Main, |tx| results::dormant::lookup(tx, &id, files))
        });
    }

    #[cfg(feature = "dev-harness")]
    pub fn replay_stats''')
    sub(j, 'let look = imported && self.engine', count % ('true', 'true') + 'let look = imported && self.engine')
else:
    sub(j, 'let look = imported\n', count % ('candidate', 'candidate') + 'let look = imported\n')
if label == 'keep':  # control: verified stays although a key was touched
    c = d/'src/test_news/cache.rs'
    sub(c, 'Effect::Unknown | Effect::Unchanged | Effect::Shared { .. } => {\n                return Self::default();', 'Effect::Unknown | Effect::Unchanged | Effect::Shared { .. } => {\n                return Self { verified: next.verified, ..Self::default() };')
if label == 'skip':  # control: the guard always skips
    sub(j, '&& (changed || restore.is_some() || lost || candidate)', '&& (false && (changed || restore.is_some() || lost || candidate))')
if label == 'nogrow':  # is the condition on what an import teaches needed?
    sub(j, '&& (changed || restore.is_some() || lost || candidate)', '&& candidate')

# what each engine asked for, and when
e = pathlib.Path('rust/crates/squeal-engine/src/assembly')
sub(e/'complete.rs', '        let mut hits = match read(&files) {', """        eprintln!("T   {} reads store for {:?} left_out={} look={}", self.worktree, files.iter().map(|(f, k)| format!("{}@{}", f.path, &k[..8])).collect::<Vec<_>>(), self.scan.left_out, self.look.len());
        let mut hits = match read(&files) {""")
sub(e/'complete.rs', '                self.look.clear();', """                if !self.look.is_empty() { eprintln!("T   {} clears look {:?} left_out={}", self.worktree, self.look.iter().map(|f| f.path.clone()).collect::<Vec<_>>(), self.scan.left_out); }
                self.look.clear();""")
sub(e/'learn.rs', '        self.look.extend(files.iter().cloned());\n        self.restore_keys(&files, merged)?;', """        eprintln!("T   {} look_again {:?} state={}", self.worktree, files.iter().map(|f| f.path.clone()).collect::<Vec<_>>(), self.trace_state());
        self.look.extend(files.iter().cloned());
        self.restore_keys(&files, merged)?;""")
add(e/'learn.rs', """
impl WorktreeEngine {
    pub(super) fn trace_state(&self) -> &'static str {
        match self.state { State::Ready => "ready", State::Quiet => "quiet", State::Publish => "publish", State::Dirty => "dirty", _ => "other" }
    }
}
""")
c = 'candidate' if label != 'base' else 'true'
sub(j, 'let look = imported', 'if imported { let c = self.engine.control(); eprintln!("T   {} noticed import changed={changed} restore={} lost={lost} candidate={} ready={} no_edit={} running={}", self.engine.worktree(), restore.is_some(), ' + c + ', c.ready, c.no_edit, c.running); }\n        let look = imported')

sub(e/'complete.rs', """            if !self.may_lookup(f, &key.key)
                || !first""", """            {
                let known = self.outcomes.known(&self.ledger, f).and_then(|k| k.key.clone()).unwrap_or_default();
                let old = before.and_then(|i| i.get(&self.ledger, f)).map(|b| b.key.clone()).unwrap_or_default();
                if old != key.key || known != key.key {
                    let n = |k: &str| k.get(..8).unwrap_or("-").to_owned();
                    eprintln!("T     {} lists {} {}>{} known={} may={} first={first} look={} runs={runs} incomplete={} forced={}", self.worktree, f.path, n(&old), n(&key.key), n(&known), self.may_lookup(f, &key.key), self.look.contains(f), self.scan.incomplete.contains_key(f), self.forced(f));
                }
            }
            if !self.may_lookup(f, &key.key)
                || !first""")
