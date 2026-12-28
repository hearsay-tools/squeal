# Throwaway: writes when a rest begins, ends, and is asked to learn. Changes nothing else.
import re, sys, pathlib
src = pathlib.Path(sys.argv[1]) / "assembly"
def edit(p, a, b):
    t = (src / p).read_text(); assert t.count(a) == 1, (p, a, t.count(a)); (src / p).write_text(t.replace(a, b))
FN = '''    pub(super) fn trace_rest(&self, what: &str) {
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
        let line = format!("{at}\\t{}\\t{what}\\n", self.worktree);
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open("/tmp/rv-trace") { let _ = std::io::Write::write_all(&mut f, line.as_bytes()); }
    }
'''
edit("mod.rs", "    pub fn reconcile(&mut self) {\n", FN + "    pub fn reconcile(&mut self) {\n        if self.state == State::Quiet { self.trace_rest(\"wake\"); }\n")
edit("quiet.rs", "        self.state = State::Quiet;\n", "        self.state = State::Quiet;\n        self.trace_rest(\"rest\");\n")
edit("learn.rs", "        if growth.shared || !self.can_grow_files() {\n", "        self.trace_rest(&format!(\"grow quiet={} shared={} files={}\", self.state == State::Quiet, growth.shared, growth.files.len()));\n        if growth.shared || !self.can_grow_files() {\n")
t = (src / "writer.rs").read_text()
a = "            pass.force_withdrawal = true;\n            self.state = State::Dirty;\n"
assert t.count(a) == 1; (src / "writer.rs").write_text(t.replace(a, a + "            self.trace_rest(\"wake edit\");\n"))
