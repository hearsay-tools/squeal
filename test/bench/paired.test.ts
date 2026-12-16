import { join } from "node:path";
import { expect, it } from "vitest";

const load = (file: string) => import(join(import.meta.dirname, "../../bench", `${file}.mjs`));
const run = await load("run-all");
it("alternates each pair by cell and repetition and rejects TS-only cells", () => {
  const plugins = [
    { backend: "ts", label: "ts-a" },
    { backend: "rust", label: "rust-b" },
  ];
  expect(
    run
      .schedule(run.selectCells("ref,wt-3"), plugins, 3)
      .map((c: { backend: string }) => c.backend),
  ).toEqual(["ts", "rust", "rust", "ts", "ts", "rust", "rust", "ts", "ts", "rust", "rust", "ts"]);
  for (const name of ["store-7g", "age-store", "ff", "ff-ci", "churn"])
    expect(() => run.schedule([{ name }], plugins, 1)).toThrow(/unsupported.*Rust/i);
});
const proc = await load("processes");
it("attributes exact argv, pins identity, and never reports a missing PSS as zero", () => {
  const scope = {
    roots: ["/a b"],
    common: "/a b/.git",
    node: "/node",
    bundle: "/plugin/squeal.mjs",
  };
  const daemon = {
    pid: 7,
    startTicks: 9,
    exe: "/node",
    argv: ["node", scope.bundle, "daemon", "/a b"],
  };
  expect(proc.role(daemon, scope)).toBe("daemon");
  expect(proc.role({ ...daemon, argv: [...daemon.argv.slice(0, -1), "/a b2"] }, scope)).toBeNull();
  expect(proc.role({ ...daemon, exe: "/other" }, scope)).toBeNull();
  expect(proc.sameProcess(daemon, { ...daemon, startTicks: 10 })).toBe(false);
  expect(proc.rollup("Rss: 210 kB\nPss: 45 kB\nPss_Dirty: 3 kB")).toEqual({
    rss: 215040,
    pss: 46080,
  });
  expect(proc.rollup("Rss: 1 kB")).toBeNull();
});
it("counts each descendant once, omits unrelated processes and reports gaps", () => {
  const scope = { node: "/node", bundle: "/plugin", roots: ["/a"], common: "/a/.git" };
  const row = { pid: 1, startTicks: 9, exe: "/node", argv: ["node", "/plugin", "daemon", "/a"] };
  const child = { ...row, pid: 2, ppid: 1, argv: ["vitest"] };
  const rows = proc.attribute(
    [child, row, { ...child, pid: 3, ppid: 20 }],
    scope,
    new Map([["3:8", "child"]]),
  );
  expect(rows.map((p: { pid: number }) => p.pid)).toEqual([1, 2]);
  expect(proc.total(rows)).toBeNull();
  const clone = proc.total(rows.map(() => ({ memory: { rss: 8, pss: 4 } })));
  expect(proc.summarizeMemory([{ clone }, { clone: null }], 2, true)).toMatchObject({
    rss: 16,
    pss: 8,
    pssPerRoot: 4,
    rssPerRoot: 8,
    gaps: 1,
  });
});
