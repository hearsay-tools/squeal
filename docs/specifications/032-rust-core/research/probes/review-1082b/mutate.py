"""Take one part of the print or of the plugin rule out: which test of the repository goes red?
python3 mutate.py <head checkout> <out> <name>...   (only on a disposable GitHub runner)"""
import json, os, pathlib, re, subprocess, sys, time
if os.environ.get("GITHUB_ACTIONS") != "true":
    raise SystemExit("GitHub runner only")
source, out = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve()
out.mkdir(parents=True, exist_ok=True)
S = "rust/crates/squeal-engine/src/assembly/shared_walks/"
P, M, T, A = S + "print.rs", S + "mod.rs", "src/runners/vitest/shared-walk.ts", "src/runners/vitest/adapter.ts"
MUTATIONS = {
    "near": (P, "for i in names.near(name) {", "for i in BTreeSet::<usize>::new() {"),
    "manifest": (P, "said.push(squeal_keys::digest::hex(&sha256(&[&bytes])));", 'said.push(if name == "package.json" { "omitted".into() } else { squeal_keys::digest::hex(&sha256(&[&bytes])) });'),
    "links": (P, 'said.insert(format!("link {link} {}", self.link(&link)?));', ""),
    "links-near": (P, "self.common.push(id);", "let _ = id;"),
    "tsconfig": (P, "self.tsconfigs(configs, &mut said)?;", "let _ = configs;"),
    "public": (P, "said.insert(path);", "let _ = path;"),
    "aliases": (P, "for target in targets {\n            open.push(", "for target in targets.iter().take(0) {\n            open.push("),
    "packages": (P, 'self.packages(&modules, "", dir.is_empty(), &mut said, &mut at)?;', "let _ = (&modules, &mut at);"),
    "manifest-targets": (P, "next.extend(joined(dir, &target).map(|to| self.id(Ask::Near(to))));", "let _ = &target;"),
    "index": (P, "said.append(&mut index);", ""),
    "bytes": (P, 'digest: texts(["bytes", path, &said]),', 'digest: texts(["bytes", path, if said == "not there" { "no" } else { "yes" }]),'),
    "skipped": (P, 'self.skipped.push(format!("{dir}/"));', ""),
    "install": (M, "let install = installs.of(&source, &p.folder).ok()?;", 'let install = installs.of(&source, &p.folder).ok().map(|i| if i == "none" { i } else { "some".into() })?;'),
    "settings-files": (M, "vec![&whole[..], &p.said, &files, install.as_bytes()]", "vec![&whole[..], &p.said, install.as_bytes()]"),
    "said": (M, "vec![&whole[..], &p.said, &files, install.as_bytes()]", "vec![&whole[..], &files, install.as_bytes()]"),
    "whole": (M, "vec![&whole[..], &p.said, &files, install.as_bytes()]", "vec![&p.said[..], &files, install.as_bytes()]"),
    "ctime": (M, "if changed < asked && ", "if changed < i128::MAX && asked < i128::MAX && "),
    "sha1": (M, "all(|i| tree.has(&i.path, &i.sha1))", "all(|i| tree.has(&i.path, &i.sha1) || !i.sha1.is_empty())"),
    "before": (M, "now.get(name) == before.get(name)", "now.get(name) == before.get(name) || true"),
    "lost": (M, "if is_lost(tree, &walk) {", "if is_lost(tree, &walk) && walk.paths.is_empty() {"),
    "ts-plugin": (T, "if (plugins.some((p) => leads(p, react6))) return;", ""),
    "ts-twice": (T, "if (new Set(known).size < known.length) return;", ""),
    "ts-alias-once": (T, 'if (!known.includes("alias")) return;', ""),
    "ts-custom": (T, "if (customResolver !== undefined && customResolver !== null) return;", "void customResolver;"),
    "ts-paths": (T, "if (resolve.tsconfigPaths === true || resolve.preserveSymlinks) return;", ""),
    "ts-names": (T, "plugins: leading.map((p) => p.name)", "plugins: leading.length"),
    "ts-own": (A, "const ownWalk = globs.length > 0 || resolution.lost || leftWorktree(graph, this.paths);", "const ownWalk = false;"),
    "ts-react": (T, 'react6 && plugin.name === "vite:react-babel"', 'plugin.name === "vite:react-babel"'),
}
LIB = ["cargo", "test", "--locked", "-p", "squeal-engine", "--lib", "shared_walks"]
WHOLE = ["cargo", "test", "--locked", "-p", "squeal-engine", "--test", "assembly", "shared_walks", "--", "--include-ignored"]
NODE = ["pnpm", "exec", "vitest", "run", "test/runners/vitest/shared-walk.test.ts", "test/runners/vitest/resolution-inputs.test.ts"]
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
    path, old, new = MUTATIONS.get(name, (None, None, None))
    row = {"mutation": name}
    rows.append(row)
    try:
        if path:
            file = source / path
            text = file.read_text()
            if text.count(old) != 1:
                raise RuntimeError(f"{text.count(old)} places")
            file.write_text(text.replace(old, new))
        ts = name.startswith("ts-")
        steps = [("node", NODE, source)] if ts else [("lib", LIB, source / "rust")]
        if name == "none":
            steps = [("node", NODE, source), ("lib", LIB, source / "rust"), ("whole", WHOLE, source / "rust")]
        for label, args, cwd in steps:
            row[label] = run(f"{name}-{label}", args, cwd)
        if not ts and name != "none" and row["lib"]["exit"] == 0:
            row["whole"] = run(f"{name}-whole", WHOLE, source / "rust")
        parts = [v for v in row.values() if isinstance(v, dict)]
        row["status"] = "not built" if not all(p["built"] for p in parts) else "red" if any(p["red"] for p in parts) else "green" if all(p["exit"] == 0 for p in parts) else "unclear"
    except Exception as error:
        row["status"] = f"probe error {error!r}"
    finally:
        if path:
            file.write_text(text)
    print(json.dumps(row), flush=True)
    (out / "summary.json").write_text(json.dumps(rows, indent=1))
