"""PROBE ONLY (032-1438): says what the engine and the scheduler do with each run. Run in rust/crates."""
import shutil
from pathlib import Path
here = Path(__file__).parent
def put(path, before, text, after=False):
    p = Path(path); s = p.read_text(); assert s.count(before) == 1, (path, before, s.count(before))
    p.write_text(s.replace(before, before + text if after else text + before))
for crate in ('squeal-engine/src/assembly', 'squeal-scheduler/src'):
    shutil.copy(here / 'whylog.rs', f'{crate}/whylog.rs')
put('squeal-engine/src/assembly/mod.rs', 'mod asked;\n', 'pub(crate) mod whylog;\n')
put('squeal-scheduler/src/lib.rs', 'mod early;\n', 'pub(crate) mod whylog;\n')
put('squeal-engine/src/assembly/drive.rs', '            let may_end = !self.restart\n', '''            {
                let name = |p: &str| p.rsplit('/').next().unwrap_or("").trim_end_matches(".test.ts").to_owned();
                let files: Vec<_> = f.tier.files.iter().zip(&f.files).map(|(id, t)| format!("{}{}{}{}{}", name(&t.path),
                    if self.affected.contains(id) {"+affected"} else {""}, if f.barred.contains(id) {"+barred"} else {""},
                    if f.by_run.contains(id) {"+byrun"} else {""}, if f.env.contains_key(id) {"+env"} else {""})).collect();
                let said = format!("RUN {:?} {:?} routed {} beside {} overtaken {} cutting {} bar_all {} owned {} restart {} partial {} | {}", f.tier.id, f.tier.kind, f.routed, f.beside, f.overtaken, f.cutting(), f.bar_all, f.owned.is_some(), self.restart, self.inventory.partial, files.join(" "));
                thread_local!(static LAST: std::cell::RefCell<std::collections::HashMap<String, String>> = std::cell::RefCell::default());
                LAST.with(|l| if l.borrow().get(&format!("{:?}", f.tier.id)) != Some(&said) {
                    crate::assembly::whylog::say(format_args!("{said} | left {:.1} s, affected {} changed {}", (f.tier.estimated_end - now as f64) / 1000.0, self.affected.len(), self.changed.len()));
                    l.borrow_mut().insert(format!("{:?}", f.tier.id), said);
                });
            }
''')
put('squeal-scheduler/src/runs.rs', '        // A named batch runs on: its edited member runs beside it.\n', '''        {
            let waits = self.due(now).filter(|e| e.work.lane == tier.lane).count();
            let later = self.due(now).filter(|e| e.work.lane == tier.lane && e.origin == Origin::Edit && e.seq > f.seq).count();
            let files: Vec<_> = tier.files.iter().map(|id| match self.files.get(id) {
                None => format!("{id:?} gone"),
                Some(e) => format!("{id:?} {:?} {:?} cut {} by_run {} by_edit {} {}", e.phase, e.origin, e.cut, e.by_run, e.by_edit, if f.ended.contains(id) {"ended"} else {""}),
            }).collect();
            let said = format!("LOOK {:?} {:?} waiting {waits} of later edits {later} | {}", tier.id, tier.kind, files.join("; "));
            thread_local!(static LAST: std::cell::RefCell<std::collections::HashMap<String, String>> = std::cell::RefCell::default());
            LAST.with(|l| if l.borrow().get(&format!("{:?}", tier.id)) != Some(&said) {
                crate::whylog::say(format_args!("{said} | left {:.1} s", (tier.estimated_end - now as f64) / 1000.0));
                l.borrow_mut().insert(format!("{:?}", tier.id), said);
            });
        }
''')
put('squeal-scheduler/src/runs.rs', '        f.cancelled = Some(reason);\n', '        crate::whylog::say(format_args!("CUT {run:?} {reason:?}"));\n')
p = Path('squeal-engine/src/assembly/drive.rs'); s = p.read_text()
a = '        let now = self.now;\n'; i = s.index('sample: impl FnOnce() -> Option<f64>,'); j = s.index(a, i) + len(a)
p.write_text(s[:j] + '''        {
            let state = match self.state { State::Dirty => "Dirty", State::Discover => "Discover", State::Fence => "Fence", State::Key => "Key", State::Publish => "Publish", State::Ready => "Ready", State::Quiet => "Quiet" };
            let said = format!("STATE {state} restart {} partial {} runs {}", self.restart, self.inventory.partial, self.flights.iter().count());
            thread_local!(static LAST: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) });
            LAST.with(|l| if *l.borrow() != said { crate::assembly::whylog::say(format_args!("{said}")); *l.borrow_mut() = said; });
        }
''' + s[j:])
