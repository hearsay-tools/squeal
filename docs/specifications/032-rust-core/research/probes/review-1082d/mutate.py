"""One rule taken out of the head: which test of the repository goes red?
python3 mutate.py <head checkout> <out> <name>   (only on a disposable GitHub runner)"""
import json, os, pathlib, re, subprocess, sys
if os.environ.get("GITHUB_ACTIONS") != "true":
    raise SystemExit("GitHub runner only")
source, out, name = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve(), sys.argv[3]
out.mkdir(parents=True, exist_ok=True)
E = "rust/crates/squeal-engine/src/assembly/"
W, C, P = E + "shared_walks/mod.rs", E + "shared_walks/confirm.rs", E + "shared_walks/print.rs"
NEXT = "            let Some(file) = next else { break };\n"
MUTATIONS = {
    "none": [],
    # No confirmation where the file has a result already.
    "skip-with-result": [(C, NEXT, NEXT + "            if self.outcomes.known(&self.ledger, &file).is_some() {\n                self.walks.unconfirmed.drop(&file);\n                continue;\n            }\n")],
    # The three places that keep an unconfirmed walk apart.
    "mark-results": [(E + "drive.rs", "if self.awaits_walks() {", "if false && self.awaits_walks() {")],
    "mark-walks": [(W, "            self.unconfirmed.take(&walk.test_file);\n", "            self.unconfirmed.take(&walk.test_file);\n            self.asked.insert(walk.test_file.clone(), now() - STEP_NS);\n")],
    "mark-row": [("rust/crates/squeal-daemon/src/service/output.rs", "    if unconfirmed && let", "    if false && unconfirmed && let")],
    "all-daemon": [("rust/crates/squeal-daemon/src/registration/drive/checkpoint.rs", "self.confirms = !owed &&", "self.confirms = false && !owed &&")],
    "all-cli": [("rust/crates/squeal-cli/src/run/selection.rs", "if f.confirms && current(row) && !force {", "if false && f.confirms && current(row) && !force {")],
    # The missing-import part of the last commit.
    "missing-package": [(P, "        for (from, name) in packages {\n", "        for (from, name) in packages.into_iter().take(0) {\n")],
    "missing-above": [(P, "        if !there\n            && from", "        if false && !there\n            && from")],
    "missing-free": [(W, "named.contains(to) && tree.is_free(to)", "named.contains(to) || tree.is_free(to)")],
}
rows = {"mutation": name}
for path, old, new in MUTATIONS[name]:
    file = source / path
    text = file.read_text()
    if text.count(old) != 1:
        raise SystemExit(f"{name}: {text.count(old)} places in {path}")
    file.write_text(text.replace(old, new))
engine = ["cargo", "test", "--locked", "-p", "squeal-engine"]
STEPS = {
    "lib": engine + ["--lib", "shared_walks"],
    "engine": engine + ["--test", "assembly", "shared_walks", "--", "--include-ignored"],
    "cli": ["cargo", "test", "--locked", "-p", "squeal-cli", "--test", "cli", "run::shared_walks", "--", "--include-ignored"],
    "daemon": ["cargo", "test", "--locked", "-p", "squeal-daemon", "--lib", "service::output"],
}
which = {"all-daemon": ["cli"], "all-cli": ["cli"], "mark-row": ["daemon", "cli"], "none": ["lib", "engine", "cli"]}.get(name, ["lib", "engine"])
for step in which:
    r = subprocess.run(STEPS[step], cwd=source / "rust", text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    (out / f"{name}-{step}.log").write_text(r.stdout)
    rows[step] = {"exit": r.returncode, "built": "could not compile" not in r.stdout, "red": re.findall(r"^test (\S+) \.\.\. FAILED", r.stdout, re.M), "result": re.findall(r"test result: .*", r.stdout)}
    if not rows[step]["built"]:
        print(r.stdout[-3000:])
print("SUMMARY " + json.dumps(rows))
(out / "summary.json").write_text(json.dumps(rows, indent=1))
