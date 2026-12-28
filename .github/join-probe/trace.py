# Throwaway: each event that ends the rest of a worktree is written down with the way it came.
import re, sys, pathlib
src = pathlib.Path(sys.argv[1])
def edit(p, f):
    t = (src / p).read_text(); n = f(t); assert n != t, p; (src / p).write_text(n)
def once(a, b):
    def f(t):
        assert t.count(a) == 1, (a, t.count(a)); return t.replace(a, b)
    return f
A = "assembly/"
edit(A + "scan/cache.rs", once("fn regrow(&mut self) {\n", "fn regrow(&mut self) {\n        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(format!(\"/tmp/join-marks/{}\", std::process::id())) { let _ = std::io::Write::write_all(&mut f, b\".\"); }\n"))
FN = '''
    pub(super) fn trace_rest(&self, why: &str) {
        if self.state != State::Quiet { return; }
        let stack = std::backtrace::Backtrace::force_capture().to_string();
        let names: Vec<_> = stack.lines().map(str::trim).filter(|l| l.contains("squeal_")).map(|l| l.split_once(": ").map_or(l, |x| x.1)).take(9).collect();
        self.trace_line(why, &names.join(" < "));
    }
    pub(super) fn trace_line(&self, why: &str, more: &str) {
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
        let line = format!("{at}\\t{}\\t{why}\\t{}\\n", self.worktree, more.replace(['\\n', '\\t'], " "));
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open("/tmp/rest-trace") { let _ = std::io::Write::write_all(&mut f, line.as_bytes()); }
    }
'''
edit(A + "mod.rs", once("    pub fn reconcile(&mut self) {\n", FN + "    pub fn reconcile(&mut self) {\n        self.trace_rest(\"reconcile\");\n"))
for p in sorted((src / "assembly").rglob("*.rs")):
    t = p.read_text(); name = p.name
    n = re.sub(r"^( +)self\.state = State::(Dirty|Publish);", lambda m: f'{m[1]}self.trace_rest("{name} {m[2]}");\n{m[0]}', t, flags=re.M)
    if n != t: p.write_text(n)
edit(A + "writer.rs", once("        let moved = quiet && (full || hinted || pass.changed()) && self.environment_moved()?;\n",
  '''        let moved = quiet && (full || hinted || pass.changed()) && self.environment_moved()?;
        if quiet && (moved || hinted || pass.force_withdrawal || self.ledger.head() != Some(pass.pass.revision().head())) {
            self.trace_line("batch", &format!("moved {moved} full {full} forced {} head {} paths {:?}", pass.force_withdrawal, self.ledger.head() != Some(pass.pass.revision().head()), batch_paths));
        }
'''))
edit(A + "writer.rs", once("        let hinted = !batch.paths.is_empty();\n", "        let hinted = !batch.paths.is_empty();\n        let batch_paths: Vec<String> = batch.paths.iter().take(12).map(|p| format!(\"{p:?}\")).collect();\n"))
edit(A + "learn.rs", once("        if growth.shared || !self.can_grow_files() {\n", '''        if self.state == State::Quiet {
            let text = observed.map(squeal_json::to_string).unwrap_or_default();
            let env = text.find("environmentObserved").map_or(String::new(), |n| text[n..].chars().take(1500).collect());
            self.trace_line("growth", &format!("shared {} files {} known {} globs {} text {} first {} env {env}", growth.shared, growth.files.len(), self.inventory.rows().count(), globs.len(), text.len(), text.chars().take(1500).collect::<String>()));
        }
        if growth.shared || !self.can_grow_files() {
'''))
edit(A + "learn.rs", once("        } else if ids.is_empty() || !self.can_grow_files() {\n            self.reconcile();\n", '''        } else if ids.is_empty() || !self.can_grow_files() {
            self.trace_line("restore", &format!("files {} ids {}", files.len(), ids.len()));
            self.reconcile();
'''))
