"""Print lines that say why a pass may store nothing. For a probe only."""
import re, sys
R = 'rust/crates/'
def sub(f, *prs):
    s = open(R + f).read()
    for a, b in prs:
        assert s.count(a) == 1, (f, a, s.count(a)); s = s.replace(a, b)
    open(R + f, 'w').write(s)
T = 'std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() % 1_000_000'
sub('squeal-daemon/src/registration/analysis/mod.rs', ('''                    self.lint.moved(e.pending_writes().filter(|_| next));
''', f'''                    let writes = e.pending_writes().filter(|_| next);
                    eprintln!("WHY {{}} moved n {{:?}} next {{next}} writes {{writes:?}} {{}}", {T}, r.number(), e.why());
                    self.lint.moved(writes);
'''))
sub('squeal-engine/src/assembly/in_place.rs', ('''impl WorktreeEngine {
''', '''impl WorktreeEngine {
    pub fn why(&self) -> String {
        self.pass.as_ref().map_or("no pass".into(), |p| p.why())
    }
'''))
sub('squeal-engine/src/assembly/writer.rs', ('''    pub(super) fn only_files(&self) -> bool {
''', '''    pub(super) fn why(&self) -> String {
        let rev = self.pass.revision();
        let watch = rev.trigger() == crate::revision::Trigger::Watch;
        let moved: Vec<_> = self.pass.moved().iter().collect();
        format!("watch {watch} moved {moved:?} lost {} revealed {} force {}", self.lost, self.revealed, self.force_withdrawal)
    }
    pub(super) fn only_files(&self) -> bool {
'''), ('''        self.cut_on_hint(batch)?;
        if let Some(loss) = &batch.lost {
''', f'''        self.cut_on_hint(batch)?;
        eprintln!("WHY {{}} observe {{batch:?}}", {T});
        if let Some(loss) = &batch.lost {{
'''))
sub('squeal-watch/src/fsevents.rs', ('''            inbox.lost.store(true, Ordering::Release);
            news = true;
            continue;
        }
        let raw =''', '''            eprintln!("WHY flags {:#x} of {count}", unsafe { *flags.as_ptr().add(i) });
            inbox.lost.store(true, Ordering::Release);
            news = true;
            continue;
        }
        let raw ='''), ('''        let git = |p: &Path|''', '''        if !path.starts_with(".git/squeal") {
            eprintln!("WHY event {path:?} {:#x}", unsafe { *flags.as_ptr().add(i) });
        }
        let git = |p: &Path|'''))
sub('squeal-daemon/src/registration/analysis/lane.rs', ('''            let mut slot = self.shared.slot.lock().unwrap();
            (slot.ended, slot.took)''', f'''            eprintln!("WHY {{}} pass of {{}} ended stale {{}} {{:?}}", {T}, self.kind.file_name(), self.stale(), result.as_ref().map(|_| ()));
            let mut slot = self.shared.slot.lock().unwrap();
            (slot.ended, slot.took)'''), ('''        if !self.shared.stands(active, needs.as_deref()) || self.broken''', f'''        if !self.shared.stands(active, needs.as_deref()) {{
            let moved = self.shared.moved.lock().unwrap();
            eprintln!("WHY {{}} refused {{}} active {{active}} other {{}} writes {{:?}} needs {{:?}}", {T}, self.kind.file_name(), moved.other, moved.writes, needs);
        }}
        if !self.shared.stands(active, needs.as_deref()) || self.broken'''))
sub('squeal-lint/src/pass/proof.rs', ('''        if self.session.open {
            provider.close();
        }
''', f'''        eprintln!("WHY {{}} unavailable {{why}}", {T});
        if self.session.open {{
            provider.close();
        }}
'''))
