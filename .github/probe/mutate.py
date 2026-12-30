"""Takes one part of the rule away. Runs in rust/."""
import re, sys
def sub(path, *pairs):
    s = open(path).read()
    for a, b in pairs:
        n = len(re.findall(a, s)); assert n == 1, (n, a)
        s = re.sub(a, lambda _: b, s)
    open(path, "w").write(s)
if sys.argv[1] == "one":
    sub("crates/squeal-engine/src/assembly/in_place.rs",
        (r"if rev\.trigger\(\) != Trigger::Watch[^{]*\{", "if false && (same || rev.trigger() != Trigger::Watch || self.pass.as_ref()?.only_files()) {"),
        (r"self\.ledger\.record\(update\.path\)\?;", "self.ledger.record(update.path);"),
        (r"update\.record\.as_ref\(\)\?;", "update.record.as_ref();"),
        (r"if !there\.is_ok_and", "if false && !there.is_ok_and"))
elif sys.argv[1] == "five":
    sub("crates/squeal-lint/src/pass/mod.rs", (r"\.chain\(&env\.closure\)\s*\.chain\(env\.held\.keys\(\)\)", ""))
elif sys.argv[1] == "four":
    sub("crates/squeal-lint/src/pass/parts.rs", (r"!written\.contains\(self\.paths\.name\(id\)\)", "id == id || !written.contains(self.paths.name(id))"))
else:
    ox = "crates/squeal-lint/src/provider/oxlint/"
    sub(ox + "provider.rs", (r"if source::stamp\(&self\.options\.root, &f\.path\) != before", "if false && source::stamp(&self.options.root, &f.path) != before"))
    sub(ox + "run.rs", (r"position\(\|\(a, b\)\| a != b\)", "position(|(a, b)| false && a != b)"))
