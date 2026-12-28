"""Take one part of the print or of the plugin rule out: which test of the repository goes red?
python3 mutate.py <head checkout> <out> <name>...   (only on a disposable GitHub runner)"""
import json, os, pathlib, re, subprocess, sys, time
if os.environ.get("GITHUB_ACTIONS") != "true":
    raise SystemExit("GitHub runner only")
source, out = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve()
out.mkdir(parents=True, exist_ok=True)
E = "rust/crates/squeal-engine/src/assembly/"
C = E + 'shared_walks/confirm.rs'
MUTATIONS = {
    'save': [(E+'drive.rs','if self.awaits_walks() {','if false && self.awaits_walks() {')],
    'run': [('rust/crates/squeal-cli/src/run/selection.rs','if f.confirms && current(row) && !force {','if false && f.confirms && current(row) && !force {'), ('rust/crates/squeal-daemon/src/registration/drive/checkpoint.rs','self.confirms = !owed &&','self.confirms = false && !owed &&')],
    'difference': [(C,'known.is_some_and(|known| same(known, &walk))','true || known.is_some_and(|known| same(known, &walk))')],
    'rest': [(E+'rest.rs','&& self.walks.unconfirmed.is_empty()',''), (E+'quiet.rs','!self.walks.unconfirmed.is_empty() || ','')],
    'failed': [(C,'Some(Err(e)) => {','Some(Err(_)) => { self.walks.unconfirmed.drop(&call.file); self.walks.unconfirmed.same += 1; }\n                Some(Err(e)) => {')],
    'none': []
}
WHOLE = ["cargo", "test", "--locked", "-p", "squeal-engine", "--test", "assembly", "shared_walks", "--", "--include-ignored"]
CLI = ["cargo", "test", "--locked", "-p", "squeal-cli", "--test", "cli", "run::shared_walks", "--", "--include-ignored"]
rows = []


def run(label, args, cwd):
    began = time.time()
    r = subprocess.run(args, cwd=cwd, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    (out / f"{label}.log").write_text(r.stdout)
    text = re.sub(r"\x1b\[[0-9;]*m", "", r.stdout)
    red = sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", text, re.M)) | set(re.findall(r"^\s*FAIL\s+(.+)$", text, re.M)))
    built = "error: could not compile" not in text
    passed = re.findall(r"test result: \w+\. (\d+) passed", text) or re.findall(r"Tests\s+.*?(\d+) passed", text)
    return {"exit": r.returncode, "built": built, "red": red, "passed": passed, "s": round(time.time() - began)}


for name in sys.argv[3:]:
    originals = {}
    row = {"mutation": name}
    rows.append(row)
    try:
        for path, old, new in MUTATIONS[name]:
            file=source/path
            text=file.read_text()
            if text.count(old)!=1: raise RuntimeError(f"{text.count(old)} places")
            originals[file]=text
            file.write_text(text.replace(old,new))
        steps=[]
        if name != 'run': steps.append(('engine',WHOLE,source/'rust'))
        if name in ['none','run','failed']: steps.append(('cli',CLI,source/'rust'))
        for label, args, cwd in steps:
            row[label] = run(f"{name}-{label}", args, cwd)
        parts = [v for v in row.values() if isinstance(v, dict)]
        row["status"] = "not built" if not all(p["built"] for p in parts) else "red" if any(p["red"] for p in parts) else "green" if all(p["exit"] == 0 for p in parts) else "unclear"
    except Exception as error:
        row["status"] = f"probe error {error!r}"
    finally:
        for file,text in originals.items(): file.write_text(text)
    print(json.dumps(row), flush=True)
    (out / "summary.json").write_text(json.dumps(rows, indent=1))
