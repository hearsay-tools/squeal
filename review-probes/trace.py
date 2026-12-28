from pathlib import Path
import sys
root=Path(sys.argv[1]);p=root/'rust/crates/squeal-scheduler/src/runs.rs';s=p.read_text()
s=s.replace('let spared = tier.kind == Kind::Backlog && self.spares(f, now);','let spared = tier.kind == Kind::Backlog && self.spares(f, now);\n        if spared { self.review_trace(now, f, "spared-fruitless"); }')
s=s.replace('if tier.kind == Kind::Turn {\n            return None;','if tier.kind == Kind::Turn {\n            self.review_trace(now, f, "turn-not-cut");\n            return None;')
s=s.replace('if e.cut || e.work.slot.is_some() {\n                return None;','if e.cut || e.work.slot.is_some() {\n                self.review_trace(now, f, "entry-already-cut-or-slot");\n                return None;')
s=s.replace('wake.at((end + 30_000.0).ceil() as u64);','self.review_trace(now, f, "within-estimated-end-plus-30s");\n            wake.at((end + 30_000.0).ceil() as u64);')
s=s.replace('let f = self.flights.get_mut(&run).unwrap();\n        if f.tier.kind', 'self.review_trace(now, &self.flights[&run], &format!("CANCEL-{reason:?}"));\n        let f = self.flights.get_mut(&run).unwrap();\n        if f.tier.kind',1)
s+='''
impl Scheduler {
    fn review_trace(&self, now: u64, f: &Flight, why: &str) {
        use std::io::Write;
        static SEEN: std::sync::OnceLock<std::sync::Mutex<BTreeSet<String>>> = std::sync::OnceLock::new();
        let key = format!("{}-{}-{why}", f.tier.id.0, now / 1000);
        if !SEEN.get_or_init(Default::default).lock().unwrap().insert(key) { return; }
        let rows: Vec<_> = f.tier.files.iter().filter_map(|id| self.files.get(id)).map(|e| (e.work.id.path, e.origin, e.cut, e.work.priority, e.work.edited)).collect();
        if let Ok(mut log) = std::fs::OpenOptions::new().create(true).append(true).open("/tmp/review-scheduler.log") {
            let _ = writeln!(log, "now={now} run={} kind={:?} why={why} estimated_end={} ended={} fruitless={:?} files={rows:?}", f.tier.id.0, f.tier.kind, f.tier.estimated_end, f.ended.len(), self.fruitless.get(&f.tier.lane));
        }
    }
}
'''
p.write_text(s)
