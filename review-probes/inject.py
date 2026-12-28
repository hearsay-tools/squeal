from pathlib import Path
v=Path('rust/crates/squeal-engine/src/listing/views.rs')
s=v.read_text().replace('thread_local!(pub(super) static OBSERVATIONS:', 'thread_local!(pub(super) static REUSED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });\nthread_local!(pub(super) static OBSERVATIONS:')
v.write_text(s)
p=Path('rust/crates/squeal-engine/src/listing/trees.rs')
s=p.read_text().replace('self.views[dir].as_ref()?.holds(stat, at).then_some(())', '''let holds = self.views[dir].as_ref()?.holds(stat, at);
            #[cfg(test)]
            if holds { crate::listing::views::REUSED.set(crate::listing::views::REUSED.get() + 1); }
            holds.then_some(())''')
p.write_text(s)
p=Path('rust/crates/squeal-engine/src/listing/scratch/tests.rs')
p.write_text(p.read_text()+'\n'+Path('review-probes/model.rs').read_text())
