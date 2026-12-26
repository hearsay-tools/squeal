import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { main } from "./export-plans.js";
import { readClosure, readEdit, readOpen, readRun } from "./facts.js";
import type { Operation } from "./fixture.js";
import { judge } from "./judge.js";
import { type Plan, plans } from "./plan.js";

const all = plans();
function plan(id: string) {
  const found = all.find((p) => p.id === id);
  if (!found) throw new Error(id);
  return found;
}

describe("journal kit plans (032-304)", () => {
  it("exports every form in playback order, independent of temporary directories", () => {
    const expected = Object.entries({
      vitest: { K8: ["step-down", "it.fails, step-down"] },
      "node-test": { K5: ["--require", "quoted NODE_OPTIONS"], K10: ["slow"] },
      "jest-29": { K5: ["setupFilesAfterEnv"] },
      "jest-30": { K5: ["setupFilesAfterEnv"] },
      "pytest-3.10": { K5: ["conftest.py"] },
      "pytest-3.13": { K5: ["conftest.py"] },
    }).flatMap(([pack, variants]) =>
      Array.from({ length: 10 }, (_, n) => {
        const scenario = `K${n + 1}`;
        const extra: Record<string, string[]> = variants;
        return [null, ...(extra[scenario] ?? [])].map((variant) => ({
          id: [pack, scenario, variant].filter(Boolean).join("/"),
          scenario,
          variant,
        }));
      }).flat(),
    );
    expect(all.map(({ id, scenario, variant }) => ({ id, scenario, variant }))).toEqual(expected);
    expect(JSON.stringify(all)).toBe(JSON.stringify(plans()));
  });
});

it("uses the pack's configuration, links, hook forms and runtime policy", () => {
  for (const p of all)
    expect(p.policy).toMatchObject({
      observe: { runtimeInputs: true },
      lint: { enabled: false },
      coverage: { enabled: false },
      runner: { timeoutMs: 120000 },
    });
  const v = plan("vitest/K5");
  expect(v.files["vitest.config.ts"]).toContain('setupFiles: ["src/setup.ts"]');
  expect(v.links).toEqual({ "node_modules/vitest": "$REPO/node_modules/vitest" });
  const project = (id: string) => plan(id).policy.nodeTest?.[0];
  expect(project("node-test/K5")?.argv).toEqual(["--import", "./src/setup.mjs"]);
  expect(project("node-test/K5/--require")?.argv).toEqual(["--require", "./src/setup.cjs"]);
  expect(project("node-test/K5/quoted NODE_OPTIONS")?.env).toEqual({
    NODE_OPTIONS: '"--require" ./src/setup.cjs',
  });
  expect(project("node-test/K10/slow")?.slow).toBe(true);
  for (const major of [29, 30]) {
    const j = plan(`jest-${major}/K5/setupFilesAfterEnv`);
    expect(j.links).toEqual({ "node_modules/jest": `$JEST_${major}` });
    expect(j.files["jest.config.js"]).toContain('setupFilesAfterEnv: ["<rootDir>/src/setup.js"]');
    expect(plan(`jest-${major}/K6`).steps[2]).toMatchObject({
      write: { beside: { "node_modules/dep/package.json": expect.stringContaining("2.0.0") } },
    });
  }
  for (const version of ["3.10", "3.13"]) {
    const p = plan(`pytest-${version}/K6`);
    const site = `$VENV_${version}/lib/python${version}/site-packages`;
    expect(p.files[`${site}/dep/__init__.py`]).toBe("value = 1\n");
    expect(p.steps[2]).toMatchObject({
      write: {
        path: `${site}/dep/__init__.py`,
        text: "value = 2\n",
        remove: [`${site}/dep-1.0.dist-info/METADATA`],
        beside: { [`${site}/dep-2.0.dist-info/METADATA`]: expect.stringContaining("Version: 2.0") },
      },
    });
    expect(p.unset).toContain("PYTHONDONTWRITEBYTECODE");
    expect(plan(`pytest-${version}/K5`).policy.pytest?.[0]?.args).toEqual(["-p", "kit.setup"]);
    expect(plan(`pytest-${version}/K5/conftest.py`).policy.pytest?.[0]?.args).toEqual([]);
  }
});

it("pins absent, same-stat, cut and restart semantics", () => {
  expect(plan("node-test/K9").files["src/later.mjs"]).toBeUndefined();
  expect(plan("node-test/K9").steps[2]).toMatchObject({
    write: { path: "src/later.mjs" },
    added: true,
  });
  for (const p of all.filter((p) => p.scenario === "K8")) {
    expect(p.steps[1]).toMatchObject({
      cut: {
        cause: p.variant === null ? "stop" : "step-down",
        marker: "holds.started",
        waitMs: 60000,
      },
      expect: [{ outcome: "unknown" }],
    });
  }
  expect(plan("vitest/K8/it.fails, step-down").files["test/cut.test.ts"]).toContain(
    "cleanup aborted",
  );
  expect(
    plan("pytest-3.10/K7")
      .steps.filter((s) => s.kind === "edit")
      .map((s) => s.sameStat),
  ).toEqual([true, true]);
  expect(plan("vitest/K10").steps.map((s) => s.kind)).toEqual([
    "open",
    "lacks",
    "lacks",
    "run",
    "open",
    "holds",
    "holds",
    "edit",
    "edit",
    "switch",
    "restart",
    "holds",
    "holds",
    "edit",
    "edit",
    "run",
  ]);
});

// Synthetic independent journal facts. No assertion text or expected verdict crosses the bridge.
function fact(plan: Plan, op: Operation) {
  const { kind, at, tree } = op;
  const step = { kind, at, tree };
  switch (op.kind) {
    case "open":
    case "restart":
      return { ...step, listed: plan.tests.map((t) => t.path) };
    case "switch":
      return step;
    case "run":
      return {
        ...step,
        end: "completed",
        cut: op.cut && { wait: "cut", signal: op.cut.cause, stop: op.cut.cause === "stop" },
        files: op.expect.map(({ path, fullName, outcome }) => ({
          path,
          completed: outcome !== "unknown",
          fileError: outcome === "file-error",
          results: outcome === "pass" || outcome === "fail" ? [{ fullName, outcome }] : [],
          observed: [],
        })),
      };
    case "lacks":
    case "holds":
      return {
        ...step,
        readers: op.of.map(({ path }) => ({
          path,
          held: false,
          keyed: kind === "holds" && !(plan.known && op.path.includes("hidden")),
          listed: false,
        })),
      };
    case "edit":
      return {
        ...step,
        sameStat: op.sameStat ? true : null,
        readers: op.reaches.map(({ path }) => ({
          path,
          held: false,
          keyed: false,
          affected: plan.known && op.write.path.includes("hidden") ? "none" : "transitive",
          imports: [],
          recreated: false,
          environment: false,
          marked: op.direct.length > 0,
        })),
      };
  }
}
const sample = (of: readonly Plan[]) =>
  of.map((p) => ({ id: p.id, errors: [], steps: p.steps.map((op) => fact(p, op)) }));

/** The matrix with one listed gap: no pack has one since 032-621. */
const gapped = all.map((p) =>
  p.id === "vitest/K4" ? { ...p, known: { spec: "a listed gap", fails: ["step 2 edit"] } } : p,
);

it("accepts the matrix without a gap, and a listed gap that fails as listed", () => {
  const result = judge(sample(all));
  expect(result.accepted).toBe(true);
  expect(result.forms.filter((f) => f.verdict === "PASS")).toHaveLength(69);
  const listed = judge(sample(gapped), gapped);
  expect(listed.accepted).toBe(true);
  expect(listed.forms.filter((f) => f.verdict !== "PASS").map((f) => [f.id, f.verdict])).toEqual([
    ["vitest/K4", "KNOWN"],
  ]);
});

function replay(id: string, at: number, change: (raw: unknown) => unknown) {
  const facts = sample(gapped).map((f) =>
    f.id !== id ? f : { ...f, steps: f.steps.map((s) => (s.at !== at ? s : change(s))) },
  );
  const result = judge(facts, gapped);
  return result.forms.find((f) => f.id === id)?.verdict;
}

it("rejects unexpected passes, unlisted failures, missing or surplus evidence and cleanup errors", () => {
  const facts = sample(all);
  expect(() => judge(facts.slice(1))).toThrow(/form count/);
  expect(() => judge([...facts].reverse())).toThrow(/expected form/);
  expect(() => judge(facts.map((f) => ({ ...f, steps: f.steps.slice(1) })))).toThrow(/step count/);
  expect(replay("vitest/K4", -1, (s) => ({ ...readOpen(s), listed: ["step 2 edit"] }))).toBe(
    "FAIL",
  );
  expect(replay("vitest/K4", 1, (s) => ({ ...readRun(s), end: "crashed" }))).toBe("FAIL");
  expect(() => replay("vitest/K1", 0, () => null)).toThrow(/step 0/);
  expect(() =>
    replay("vitest/K4", 2, (s) => {
      const edit = readEdit(s);
      return { ...edit, readers: [...edit.readers, ...edit.readers] };
    }),
  ).toThrow(/order or count/);
  expect(() => replay("vitest/K4", 2, (s) => ({ ...readEdit(s), assertions: [] }))).toThrow(
    /fact fields/,
  );
  expect(
    replay("vitest/K4", 2, (s) => {
      const edit = readEdit(s);
      return { ...edit, readers: edit.readers.map((r) => ({ ...r, affected: "direct" })) };
    }),
  ).toBe("UNEXPECTED PASS");
  expect(
    replay("vitest/K4", 0, (s) => {
      const step = readClosure(s);
      return { ...step, readers: step.readers.map((r) => ({ ...r, listed: true })) };
    }),
  ).toBe("FAIL");
  expect(
    judge(facts.map((f) => ({ ...f, errors: f.id === "vitest/K4" ? ["close failed"] : [] })))
      .accepted,
  ).toBe(false);
});

it("requires the live cut, requested signals and incomplete file, not just a missing result", () => {
  const id = "vitest/K8";
  for (const patch of [{ wait: "ended" }, { wait: "waited" }, { signal: null }, { stop: false }]) {
    expect(
      replay(id, 0, (s) => {
        const run = readRun(s);
        return { ...run, cut: { ...run.cut, ...patch } };
      }),
    ).toBe("FAIL");
  }
  expect(replay(id, 0, (s) => ({ ...readRun(s), end: "crashed" }))).toBe("FAIL");
  expect(
    replay(id, 0, (s) => {
      const run = readRun(s);
      return { ...run, files: run.files.map((f) => ({ ...f, completed: true })) };
    }),
  ).toBe("FAIL");
});

it("distinguishes reach from direct, including package lookup and stored marks", () => {
  const patch = (id: string, at: number, change: object) =>
    replay(id, at, (s) => {
      const edit = readEdit(s);
      return { ...edit, readers: edit.readers.map((r) => ({ ...r, ...change })) };
    });
  expect(patch("node-test/K10", 7, { marked: false })).toBe("FAIL");
  expect(patch("node-test/K10", 13, { marked: false, affected: "direct" })).toBe("PASS");
  expect(patch("node-test/K10", 13, { affected: "none" })).toBe("FAIL");
  expect(
    patch("node-test/K6", 1, { affected: "none", imports: [{ name: "dep", from: "test" }] }),
  ).toBe("PASS");
  expect(
    patch("node-test/K6", 1, { affected: "none", imports: [{ name: "other", from: "test" }] }),
  ).toBe("FAIL");
  expect(
    replay("node-test/K10", 10, (s) => {
      const step = readClosure(s);
      return { ...step, readers: step.readers.map((r) => ({ ...r, keyed: false, listed: true })) };
    }),
  ).toBe("FAIL");
});

it("writes portable plans and rejects a failed form through the CLI", () => {
  const root = mkdtempSync(join(tmpdir(), "kit-plan-"));
  try {
    const file = join(root, "kit.json");
    expect(main(["--export", file], () => {})).toBe(0);
    expect(JSON.parse(readFileSync(file, "utf8"))).toEqual(all);
    const facts = sample(all);
    writeFileSync(file, JSON.stringify(facts));
    expect(main(["--judge", file], () => {})).toBe(0);
    const step = facts.find((f) => f.id === "vitest/K5")?.steps[3];
    if (!step || !("readers" in step)) throw new Error("missing edit");
    if ("sameStat" in step) for (const r of step.readers) r.affected = "none";
    writeFileSync(file, JSON.stringify(facts));
    expect(main(["--judge", file], () => {})).toBe(1);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
