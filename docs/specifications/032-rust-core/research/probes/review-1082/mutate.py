"""Independent mutation checks. Disposable GitHub runner checkout only."""
import json
import os
import pathlib
import subprocess
import sys

if os.environ.get("GITHUB_ACTIONS") != "true":
    raise SystemExit("GitHub runner only")
source, probes, mutation, output = map(pathlib.Path, sys.argv[1:])
output.mkdir(parents=True, exist_ok=True)
case = str(mutation)
module = source / "rust/crates/squeal-engine/src/assembly/shared_walks/mod.rs"
printer = module.with_name("print.rs")
plugin = source / "src/runners/vitest/shared-walk.ts"
original = {p: p.read_text() for p in (module, printer, plugin)}
summary = {"case": case, "status": "not completed"}


def command(label, args, cwd):
    result = subprocess.run(args, cwd=cwd, text=True, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, timeout=420)
    (output / f"{label}.log").write_text(result.stdout)
    summary[label] = {"exit": result.returncode, "command": args}
    return result.returncode


def omit(path, before, after):
    text = path.read_text()
    if text.count(before) != 1:
        raise RuntimeError(f"not exactly one mutation site: {case}")
    path.write_text(text.replace(before, after))


try:
    if case == "plugin":
        cmd = ["pnpm", "exec", "tsx", str((probes / "plugin-probe.ts").resolve())]
        cwd = source
    else:
        include = (probes / "print-probes.rs").resolve()
        module.write_text(original[module] + f'\n#[cfg(test)]\n#[path = "{include}"]\nmod independent_review1082;\n')
        test = {
            "near": "review1082_near_names_reject_new_extension",
            "manifest": "review1082_manifest_bytes_reject_changed_import_mapping",
            "links": "review1082_links_reject_retargeted_workspace_path",
            "tsconfig": "review1082_tsconfig_reject_changed_extended_compiler_input",
            "public": "review1082_public_names_reject_new_public_import",
            "aliases": "review1082_alias_target_reject_new_file_at_formerly_missing_target",
            "install": "review1082_install_fingerprint_reject_changed_install",
            "ctime": "review1082_change_time_refuses_walk_asked_before_current_file",
        }[case]
        cmd = ["cargo", "test", "--locked", "-p", "squeal-engine", "--lib", test, "--", "--test-threads=1"]
        cwd = source / "rust"
        summary["test"] = test
    baseline = command("unmutated", cmd, cwd)
    if baseline != 0:
        summary["status"] = "unmutated test failed; mutation not run"
    else:
        if case == "near":
            omit(printer, "for i in names.near(name) {", "for i in BTreeSet::<usize>::new() {")
        elif case == "manifest":
            omit(printer, "said.push(squeal_keys::digest::hex(&sha256(&[&bytes])));", 'said.push("omitted".into());')
        elif case == "links":
            omit(printer, 'said.insert(format!("link {link} {}", self.link(&link)?));', 'let _ = &link;')
            omit(printer, "self.common.push(id);", "let _ = id;")
        elif case == "tsconfig":
            omit(printer, "self.tsconfigs(configs, &mut said)?;", "let _ = configs;")
        elif case == "public":
            text = printer.read_text()
            begin = text.index("        let mut said = BTreeSet::new();", text.index("pub fn served("))
            end = text.index("    /// With what they extend:", begin)
            printer.write_text(text[:begin] + '        let _ = folder;\n        Ok(texts(["omitted"]))\n    }\n\n' + text[end:])
        elif case == "aliases":
            omit(printer, "for target in targets {", "for target in std::iter::empty::<&String>() {")
        elif case == "install":
            omit(module, "let install = installs.of(&source, &p.folder).ok()?;", 'let install = "omitted";')
        elif case == "ctime":
            omit(module, "if changed < asked &&", "if true &&")
        elif case == "plugin":
            omit(plugin, "if (plugins.some((p) => leads(p, react6))) return;", "// Mutation: do not refuse plugins that can lead imports.")
        mutated = command("mutated", cmd, cwd)
        log = (output / "mutated.log").read_text()
        # A compiler or loader error is not a killed mutation.
        red = ("test result: FAILED" in log and "panicked at" in log) if case != "plugin" else "AssertionError" in log
        summary["status"] = "killed" if mutated != 0 and red else "survived or not built"
except Exception as error:
    summary["status"] = "probe error"
    summary["error"] = repr(error)
finally:
    for path, text in original.items():
        path.write_text(text)
    (output / "summary.json").write_text(json.dumps(summary, indent=2))
    print(json.dumps(summary))
sys.exit(0 if summary["status"] == "killed" else 2)
