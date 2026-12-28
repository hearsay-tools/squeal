import sys, pathlib
p = pathlib.Path("rust/crates/squeal-engine/src/assembly/learn.rs"); t = p.read_text()
i = t.index("        if growth.shared || !self.can_grow_files() {"); head, body = t[:i], t[i:]
def sub(a, b):
    global body
    assert a in body; body = body.replace(a, b, 1)
m = sys.argv[1]
if m == "missed": sub("                self.later.missed = true;\n", "")
elif m == "withdrawal": sub("            self.note_withdrawal()?;\n", "")
elif m == "invalidate": sub("            self.keying.invalidate();\n", "")
elif m == "shared": sub("self.state == State::Quiet && !growth.shared", "self.state == State::Quiet")
elif m != "none": raise SystemExit(m)
p.write_text(head + body)
