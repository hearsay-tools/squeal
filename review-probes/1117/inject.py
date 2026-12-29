from pathlib import Path
import sys
kind = sys.argv[1]
root = Path('rust/crates/squeal-engine/src/keying')
if kind == 'equality':
    source = Path('review-probes/1117/equality.rs').read_text()
    if 'fn fixture(' not in (root/'reads/differential.rs').read_text():
        (root/'reads/differential/review_fixture.rs').write_text(Path('review-probes/1117/fixture.rs').read_text())
        with (root/'reads/differential.rs').open('a') as f: f.write('\ninclude!("differential/review_fixture.rs");\n')
    (root/'reads/differential/review.rs').write_text(source)
    (root/'reads/differential/review_edges.rs').write_text(Path('review-probes/1117/edges.rs').read_text())
    (root/'reads/differential/review_order.rs').write_text(Path('review-probes/1117/order.rs').read_text())
    with (root/'reads/differential.rs').open('a') as f: f.write('\nmod review;\nmod review_edges;\nmod review_order;\n')
    with (root/'reads.rs').open('a') as f: f.write('\n#[cfg(test)] static REVIEW_HITS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);\n')
    p = root/'reads/memo.rs'
    p.write_text(p.read_text().replace('let key = saved.key.clone();', 'super::REVIEW_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);\n            let key = saved.key.clone();'))
    with p.open('a') as f: f.write('''
#[cfg(test)] impl Memo {
 pub(in crate::keying) fn review_stats(&self) -> (usize,usize,usize,usize) {
  (self.projects.len(), self.files.len(), self.graphs.0.len(), self.files.capacity()*std::mem::size_of::<(TestFileRef,Saved)>() + self.files.values().map(|s| s.paths.capacity()*std::mem::size_of::<Name>() + s.hashes.capacity()*std::mem::size_of::<Option<Arc<str>>>() + s.views.capacity()*std::mem::size_of::<ViewRead>()).sum::<usize>())
 }
}
''')
    has_tests = 'tests: HashMap' in (root/'policy.rs').read_text()
    with (root/'policy.rs').open('a') as f: f.write('''
#[cfg(test)] impl Selection {
 pub(super) fn review_stats(&self) -> (usize,usize,usize) {
 (self.tests.len(), self.rules.len(), self.tests.capacity()*std::mem::size_of::<(Name,Box<[usize]>)>() + self.tests.values().map(|s| std::mem::size_of_val(&**s)).sum::<usize>())
 }
}
''')
    if not has_tests:
        p = root/'policy.rs'
        text = p.read_text()
        start = text.index('#[cfg(test)] impl Selection {')
        text = text[:start] + '#[cfg(test)] impl Selection { pub(super) fn review_stats(&self)->(usize,usize,usize) {(0,self.rules.len(),0)} }\n'
        p.write_text(text)
    if (root.parent/'revision/mod.rs').read_text().find('fn reuses(') >= 0:
        with (root.parent/'revision/mod.rs').open('a') as f: f.write(Path('review-probes/1117/racy-edge.rs').read_text())
    with (root.parent/'install/root_tests.rs').open('a') as f: f.write(Path('review-probes/1117/root-edge.rs').read_text())
elif kind == 'e2e':
    p = Path('rust/crates/squeal-daemon/tests/journal/growth')
    (p/'review.rs').write_text(Path('review-probes/1117/e2e.rs').read_text())
    with (p.parent/'growth.rs').open('a') as f: f.write('\nmod review;\n')
