"""Log lines only, no other behaviour: what each lint pass had as changes, how it ended, when the changes were forgotten."""
import sys
def sub(p, a, b):
    s = open(p).read(); assert s.count(a) == 1, (p, a, s.count(a)); open(p, 'w').write(s.replace(a, b))
L = 'crates/squeal-daemon/src/registration/analysis/lint.rs'; S = 'crates/squeal-lint/src/pass/session.rs'; M = 'crates/squeal-lint/src/pass/mod.rs'; R = 'crates/squeal-lint/src/pass/rekey.rs'
sub(L, '            self.sources.ack();', '            squeal_lint::t1225(format!("T1225 {} ack rev {} forgets {:?} stale {}", db.id, input.revision, self.sources.changes, db.stale()));\n            self.sources.ack();')
sub(L, '            match (&report.failed, &report.off) {', '            squeal_lint::t1225(format!("T1225 {} end rev {} {:?} mode {:?} keyed {} linted {} interrupted {} wake {:?} failed {:?} off {:?} stale {}", db.id, input.revision, tool, report.mode, report.keyed, report.linted, report.interrupted, report.wake_at, report.failed, report.off, db.stale()));\n            match (&report.failed, &report.off) {')
sub(M, '        if result.is_err() {', '        if let Err(e) = &result { crate::t1225(format!("T1225 {} error rev {} {e}", self.options.worktree_id, source.revision)); }\n        if result.is_err() {')
sub(S, '                self.moving(&s, seen);', '                crate::t1225(format!("T1225 {} MOVING rev {} opened {opened} loaded {:?} others {:?} renew {:?} held {:?}", self.o.worktree_id, self.source.revision, seen.loaded.iter().map(|&i| self.paths.name(i)).collect::<Vec<_>>(), seen.others.len(), seen.renew.len(), seen.loaded.iter().map(|&i| s.environment.held.get(self.paths.name(i))).collect::<Vec<_>>()));\n                self.moving(&s, seen);')
sub(R, '        let edit = mode == PassMode::Edit;', '        crate::t1225(format!("T1225 {} rekey rev {} mode {:?} cursor {:?} changed {:?}", self.o.worktree_id, self.source.revision, mode, self.records.cursor.as_ref().map(|c| c.0), self.changed.iter().map(|&i| self.paths.name(i)).collect::<Vec<_>>()));\n        let edit = mode == PassMode::Edit;')

P = 'crates/squeal-lint/src/lib.rs'; s = open(P).read()
open(P, 'w').write(s + """
#[doc(hidden)]
pub fn t1225(line: String) {
    use std::io::Write;
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
    let home = std::env::var_os("HOME").unwrap_or_default();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::path::Path::new(&home).join("T1225.log")) {
        let _ = f.write_all(format!("{at} {line}\\n").as_bytes());
    }
}
""")
