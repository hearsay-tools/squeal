import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { dependencies, installedVersions, timed } from "./lib.mjs";
import { machineAfter, machineBefore, machineRecord, machineText } from "./machine.mjs";

const HERE = import.meta.dirname;
export async function prepareTemplates(out, o, meta, log) {
  const { cells } = meta;
  // Templates: one generated, committed, installed project per shape (templateKey).
  const templates = new Map();
  for (const c of cells) {
    const key = templateKey(c);
    if (templates.has(key)) continue;
    const dir = join(`${out}-templates`, key);
    if (!existsSync(join(dir, "node_modules"))) {
      log(`template ${key}`);
      const gen = await timed(process.execPath, [
        join(HERE, "gen-project.mjs"),
        dir,
        String(c.files),
        "--profile",
        o.profile,
        "--cases",
        String(c.cases ?? 6),
        "--functions",
        String(c.functions ?? 0),
      ]);
      if (gen.code !== 0) throw Error(gen.stderr);
      const gitEnv = {
        ...process.env,
        GIT_AUTHOR_NAME: "bench",
        GIT_AUTHOR_EMAIL: "bench@example.invalid",
        GIT_COMMITTER_NAME: "bench",
        GIT_COMMITTER_EMAIL: "bench@example.invalid",
      };
      const inst = await timed("pnpm", ["install", "--silent"], { cwd: dir, timeoutMs: 600_000 });
      if (inst.code !== 0) throw new Error(`pnpm install failed: ${inst.stderr}`);
      for (const args of [
        ["init", "-q", "-b", "main"],
        ["add", "-A"],
        ["commit", "-qm", "bench project"],
      ]) {
        const g = await timed("git", args, { cwd: dir, env: gitEnv });
        if (g.code !== 0) throw Error(g.stderr);
      }
    }
    templates.set(key, dir);
  }
  // What each template installed (BENCH_DEPS pins them; this records that the pin held).
  meta.deps = Object.fromEntries(
    [...templates].map(([key, dir]) => [key, installedVersions(dir, o.profile)]),
  );

  if (o.rust || o.profile === "oxlint")
    for (const deps of Object.values(meta.deps))
      for (const [name, v] of Object.entries(dependencies(o.profile)))
        if (deps[name] !== v) throw Error(`missing ${name}@${v}`);
  return templates;
}
export async function runLeg({ o, plugins, out, pairedWork, binaryArgs, templates }, c, log) {
  log(`cell ${c.name}: ${c.files} files, ${c.worktrees} worktrees, ${c.load}% load`);
  const before = machineBefore();
  const r = await timed(
    process.execPath,
    [
      join(HERE, "run-cell.mjs"),
      "--name",
      c.name,
      "--template",
      templates.get(templateKey(c)),
      "--files",
      String(c.files),
      "--worktrees",
      String(c.worktrees),
      "--load",
      String(c.load),
      "--plugin",
      plugins.find((p) => p.label === c.plugin).dir,
      "--out",
      join(out, "cells", c.name),
      "--steps",
      o.steps,
      "--profile",
      o.profile,
      ...(c.postStop ? ["--post-stop-idle"] : []),
      ...(pairedWork ? ["--backend", c.backend, "--work", pairedWork, ...binaryArgs] : []),
      "--age-rounds",
      String(c.ageRounds ?? 0),
      "--age-span-days",
      String(c.spanDays ?? 7),
      "--age-lists",
      c.lists ?? "none",
      "--ff",
      c.ff ?? "none",
      "--ff-mode",
      c.ffMode ?? "merge",
      ...(c.churn ? ["--churn"] : []),
    ],
    { timeoutMs: 7_200_000 },
  );
  writeFileSync(join(out, `cell-${c.name}.log`), r.stdout + r.stderr);
  c.exit = r.code;
  const machine = recordMachine(join(out, "cells", c.name), before, machineAfter());
  log(`cell ${c.name} exit ${r.code} in ${(r.ms / 60000).toFixed(1)} min, ${machineText(machine)}`);
  return r.code;
}
/** The template a cell runs on: one per project shape (files, cases per file, helper functions). */
export function templateKey(c) {
  const cases = c.cases ?? 6;
  const functions = c.functions ?? 0;
  const shape =
    cases === 6 && functions === 0 ? `p${c.files}` : `p${c.files}-c${cases}-f${functions}`;
  return c.profile === "oxlint" ? `${shape}-oxlint` : shape;
}

/** Adds the machine speed around the cell to its cell.json (row 025-27); returns the record. */
export function recordMachine(cellDir, before, after) {
  const machine = machineRecord(before, after);
  const file = join(cellDir, "cell.json");
  if (existsSync(file)) {
    const cell = JSON.parse(readFileSync(file, "utf8"));
    writeFileSync(file, `${JSON.stringify({ ...cell, machine }, null, 2)}\n`);
  }
  return machine;
}
