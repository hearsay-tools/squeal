from pathlib import Path
p=Path("rust/crates/squeal-engine/src/assembly/early.rs")
s=p.read_text()
if "fn cut_on_hint" in s:
    s=s.replace("            self.give_way(&lanes);\n            self.send_cuts()?;", "            self.give_way(&lanes);\n            if !self.yields.is_empty() { eprintln!(\"PROBE_HINT_CUT count={}\",self.yields.len()); }\n            self.send_cuts()?;")
s=s.replace("        self.give_way(&lanes);\n    }", "        let before = self.yields.len();\n        self.give_way(&lanes);\n        if self.yields.len() > before { eprintln!(\"PROBE_LOOK_CUT count={}\", self.yields.len()-before); }\n    }")
p.write_text(s)
