import { lstatSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ciImportCommands, sleep, timed } from "./lib.mjs";

/**
 * Spec 018's path for a base branch's results: in the upstream checkout, as CI would, run the
 * tests under `squeal ci record` and write one export with `squeal ci export`; then
 * `squeal import` the export into the shared store from the main worktree, before the
 * fast-forward. Each step's time, exit code and the import's own report are kept. The
 * record runs with CI=true, as in a CI job: Vitest then writes no snapshot, and `ci export`
 * refuses a run that may have written one (2026-11-21: "snapshot update new ... wrote nothing").
 */
export async function ciImport({ up, main, work, cli, env, run = timed, wait = sleep }) {
  const skipped = { skipped: true };
  const ci = { record: skipped, export: skipped, import: skipped };
  const copy = await run("cp", ["-a", join(main, "node_modules"), join(up, "node_modules")]);
  if (copy.code !== 0) {
    ci.copy = { code: copy.code, ms: copy.ms, tail: copy.stderr.slice(-400) };
    return ci;
  }
  const parts = join(work, "ci-parts");
  const failed = () => withPartSummary(ci, up, parts);
  const file = join(work, "ci-export.json.gz");
  const steps = ciImportCommands(cli, {
    parts,
    file,
    vitest: join(up, "node_modules/.bin/vitest"),
  });
  // Spec 018 D9/D31: even one read within 2 s of checkout cancels the input. Wait
  // after the last setup writes, before Vitest can discover tests, not before export.
  await wait(2200);
  const rec = await run(...steps.record, {
    env: { ...env, CI: "true" },
    cwd: up,
    timeoutMs: 3_600_000,
  });
  ci.record = { ms: rec.ms, code: rec.code, tail: (rec.stdout + rec.stderr).slice(-400) };
  if (rec.code !== 0) return failed();

  const exp = await run(...steps.export, { env, cwd: up, timeoutMs: 600_000 });
  ci.export = { ms: exp.ms, code: exp.code, tail: (exp.stdout + exp.stderr).slice(-600) };
  if (exp.code !== 0) return failed();
  if (!lstatSync(file, { throwIfNoEntry: false })?.isFile()) {
    ci.export.error = "missing export";
    return failed();
  }

  const imp = await run(...steps.import, { env, cwd: main, timeoutMs: 600_000 });
  ci.import = { ms: imp.ms, code: imp.code, out: (imp.stdout + imp.stderr).slice(-1500) };
  return imp.code === 0 ? ci : failed();
}

// One unsharded synthetic run writes one part. Keep counts and at most three generated
// names in cell.json, never the part's environment, test output, hashes or arbitrary paths.
const generated =
  /^(src\/(core|m\d{1,5})\.ts|test\/m\d{1,5}\.test\.ts|package\.json|vitest\.config\.ts)$/;
function withPartSummary(ci, up, parts) {
  try {
    const pkg = JSON.parse(readFileSync(join(up, "package.json"), "utf8"));
    if (pkg.name !== "squeal-bench-project") return ci;
    const name = readdirSync(parts, { withFileTypes: true }).find(
      (entry) => entry.isFile() && entry.name.endsWith(".json"),
    )?.name;
    if (!name) return { ...ci, part: { error: "no part" } };
    const path = join(parts, name);
    if (lstatSync(path).size > 16 * 1024 * 1024)
      return { ...ci, part: { error: "part too large" } };
    const data = JSON.parse(readFileSync(path, "utf8"));
    const touched = Array.isArray(data.touched) ? data.touched : null;
    const part = {
      testFiles: Array.isArray(data.testFiles) ? data.testFiles.length : null,
      evidence:
        data.evidence && typeof data.evidence === "object"
          ? Object.keys(data.evidence).length
          : null,
      unstable: Array.isArray(data.unstable) ? data.unstable.length : null,
      touched: data.touched === "all" ? "all" : (touched?.length ?? null),
      examples: touched?.filter((p) => typeof p === "string" && generated.test(p)).slice(0, 3),
    };
    return { ...ci, part };
  } catch {
    // Missing or malformed parts must not replace the original command's failure.
    return { ...ci, part: { error: "part unavailable" } };
  }
}
