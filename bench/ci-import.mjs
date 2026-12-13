import { statSync } from "node:fs";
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
  if (rec.code !== 0) return ci;

  const exp = await run(...steps.export, { env, cwd: up, timeoutMs: 600_000 });
  ci.export = { ms: exp.ms, code: exp.code, tail: (exp.stdout + exp.stderr).slice(-600) };
  if (exp.code !== 0) return ci;
  if (!statSync(file, { throwIfNoEntry: false })?.isFile()) {
    ci.export.error = "missing export";
    return ci;
  }

  const imp = await run(...steps.import, { env, cwd: main, timeoutMs: 600_000 });
  ci.import = { ms: imp.ms, code: imp.code, out: (imp.stdout + imp.stderr).slice(-1500) };
  return ci;
}
