import re
r='rust/crates/squeal-daemon/src/'
def sub(f,*pairs):
    s=open(r+f).read()
    for a,b,n in pairs:
        assert s.count(a)>=1 and (n is None or s.count(a)==n),(f,a,s.count(a)); s=s.replace(a,b)
    open(r+f,'w').write(s)
open(r+'p1261.rs','w').write('''//! PROBE BRANCH ONLY (032-1261). One line per store job and per larger read.
use std::{fs, io::Write, panic::Location, sync::{LazyLock, Mutex}, time::{Duration, SystemTime, UNIX_EPOCH}};
static OUT: LazyLock<Mutex<Option<fs::File>>> = LazyLock::new(|| {
    Mutex::new(fs::OpenOptions::new().append(true).open("/tmp/probe1261.log").ok())
});
pub fn io() -> (u64, u64) {
    let text = fs::read_to_string("/proc/thread-self/io").unwrap_or_default();
    let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
    (get("rchar:"), get("wchar:"))
}
#[allow(clippy::too_many_arguments)]
pub fn say(what: &str, store: &str, root: &str, at: &Location<'_>, took: Duration, commit: Duration, rows: u64, before: (u64, u64)) {
    let now = io();
    let (r, w) = (now.0.saturating_sub(before.0), now.1.saturating_sub(before.1));
    if what == "read" && r < 1_000_000 && took < Duration::from_millis(20) { return; }
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    let line = format!("{ms}\\t{what}\\t{store}\\t{}\\t{}:{}\\t{}\\t{}\\t{rows}\\t{r}\\t{w}\\t{}\\n",
        root.get(..8).unwrap_or(root), at.file().rsplit("src/").next().unwrap_or(""), at.line(), took.as_millis(), commit.as_millis(),
        std::thread::current().name().unwrap_or("-"));
    if let Some(f) = OUT.lock().unwrap().as_mut() { let _ = f.write_all(line.as_bytes()); }
}
''')
s=open(r+'lib.rs').read(); s=s.replace('pub const VERSION','pub mod p1261;\npub const VERSION',1); open(r+'lib.rs','w').write(s)
s=open(r+'writer/mod.rs').read()
s=s.replace("    root: Arc<str>,\n    priority: Priority,\n    result:","    root: Arc<str>,\n    pub(crate) from: &'static std::panic::Location<'static>,\n    priority: Priority,\n    result:",1)
s=s.replace("            root: root.into(),\n            priority,\n            result: None,","            root: root.into(),\n            from: std::panic::Location::caller(),\n            priority,\n            result: None,",1)
for f in ("    pub fn new(\n        root","    pub(crate) fn journal(","    pub(crate) fn with_history(","    pub(crate) fn guarded(","    pub(crate) fn conditional(","    fn mutation("):
    assert s.count(f)==1,f; s=s.replace(f,"    #[track_caller]\n"+f)
open(r+'writer/mod.rs','w').write(s)
sub('writer/transaction.rs',
 ("        let before = db.total_changes();\n","        let before = db.total_changes();\n        let io = crate::p1261::io();\n",1),
 ("                    self.queue.record(&job, whole, rows, false);\n","                    self.queue.record(&job, whole, rows, false);\n                    crate::p1261::say(job.kind, self.store.kind.file_name(), &job.root, job.from, whole, committed - before_commit, rows, io);\n",1),
 ("        self.queue.record(&job, start.elapsed(), 0, true);\n","        self.queue.record(&job, start.elapsed(), 0, true);\n        crate::p1261::say(\"rollback\", self.store.kind.file_name(), &job.root, job.from, start.elapsed(), Duration::ZERO, 0, io);\n",1),
 ("        let start = Instant::now();\n        let checkpoint =","        let start = Instant::now();\n        let io = crate::p1261::io();\n        let checkpoint =",1),
 ("            .log_merged(self.store.kind, start.elapsed());\n","            .log_merged(self.store.kind, start.elapsed());\n        crate::p1261::say(\"checkpoint\", self.store.kind.file_name(), \"\", std::panic::Location::caller(), start.elapsed(), Duration::ZERO, 0, io);\n",1),
 ("pub fn snapshot<T>(","#[track_caller]\npub fn snapshot<T>(",1),
 ("pub(crate) fn pinned<T>(","#[track_caller]\npub(crate) fn pinned<T>(",1),
 ("    let mut read = Some(read);\n    let mut attempts = 0..3;\n","    let (from, begun, io) = (std::panic::Location::caller(), Instant::now(), crate::p1261::io());\n    let clone = scratch.clone_id().to_owned();\n    let _said = Said(move || crate::p1261::say(\"read\", kind.file_name(), &clone, from, begun.elapsed(), Duration::ZERO, 0, io));\n    let mut read = Some(read);\n    let mut attempts = 0..3;\n",1),
)
s=open(r+'writer/transaction.rs').read()+"\nstruct Said<F: Fn()>(F);\nimpl<F: Fn()> Drop for Said<F> {\n    fn drop(&mut self) {\n        (self.0)()\n    }\n}\n"; open(r+'writer/transaction.rs','w').write(s)
s=open(r+'registration/shared/mod.rs').read(); s=s.replace("    fn read<T>(","    #[track_caller]\n    fn read<T>(",1); open(r+'registration/shared/mod.rs','w').write(s)
s=open(r+'registration/analysis/lane.rs').read(); s=s.replace("    pub fn read<T>(","    #[track_caller]\n    pub fn read<T>(",1); s=s.replace("    pub fn write(\n","    #[track_caller]\n    pub fn write(\n",1); s=s.replace("    pub fn write_with(","    #[track_caller]\n    pub fn write_with(",1); open(r+'registration/analysis/lane.rs','w').write(s)
s=open(r+'journal/mod.rs').read(); assert s.count("fn main_snapshot<T>(")==1; s=s.replace("fn main_snapshot<T>(","#[track_caller]\nfn main_snapshot<T>(",1); open(r+'journal/mod.rs','w').write(s)
