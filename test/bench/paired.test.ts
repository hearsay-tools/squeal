import { expect, it } from "vitest";

const run = await import("../../bench/run-all.mjs" as string);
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
const proc = await import("../../bench/processes.mjs" as string);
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
const bridge = await import("../../bench/bridge.mjs" as string);
it("dispatches the private wait and encodes only the explicit registration environment", () => {
  const o = {
    backend: "rust",
    "squeal-dev": "/dev-bin",
    anchor: "/a",
    server: "s",
    registration: "r",
  };
  expect(bridge.statusCommand(o, "/b", [])).toEqual([
    "/dev-bin",
    "bench-status",
    "/a",
    "s",
    "/b",
    "r",
    "--fresh",
  ]);
  expect(bridge.statusCommand(o, "/b", ["--wait", "50", "src/x", "--json"])).toEqual([
    "/dev-bin",
    "bench-status",
    "/a",
    "s",
    "/b",
    "r",
    "--json",
    "--wait",
    "50",
    "src/x",
  ]);
  const settings = bridge.settings("/a", "/b", "/plugin", {
    HOME: "/h",
    PATH: "/bin",
    GIT_NO_REPLACE_OBJECTS: "1",
    SECRET: "no",
  });
  const stdin = bridge.registerInput(settings);
  expect(stdin).toContain("PATH=/bin\0");
  expect(stdin).not.toContain("SECRET");
});
it("accepts a plain Rust cell and keeps hook and registration settings identical", () => {
  const o = {
    backend: "rust",
    name: "ref",
    ff: "none",
    "squeal-dev": "/dev",
    "squeal-bin": "/cli",
  };
  expect(() => bridge.validate(o)).not.toThrow();
  expect(() => bridge.validate({ ...o, "ff-at": "6" })).toThrow();
  const env = { PATH: "/n/bin:/bin", HOME: "/h" };
  expect(bridge.sessionPath("/n/bin/node", env.PATH)).toBe(env.PATH);
  expect(bridge.registerInput(bridge.settings("/a", "/a", "/p", env))).toBe(
    "HOME=/h\0PATH=/n/bin:/bin\0",
  );
});
it("requires a current named selection and an actual transition push", async () => {
  const { checkSession } = await import("../../bench/paired-sessions.mjs" as string);
  const rows = [
    {
      kind: "step",
      type: "break",
      step: 3,
      outcome: "settled",
      result: "fail",
      code: 1,
      hash: "h",
      selection: { tests: [] },
    },
  ];
  const errors = checkSession(rows, 24);
  expect(errors).toContain("missed break 0");
  expect(errors).toContain("wrong or late break 0");
});
it("counts reaped CPU only once while retaining detached owner CPU", () => {
  const cpu = proc.cloneClock();
  const owner = { pid: 1, ppid: 0, type: "daemon", startTicks: 1, ownCpuS: 1, childCpuS: 0 };
  const child = { ...owner, pid: 2, ppid: 1, type: "child", ownCpuS: 2 };
  const store = { ...owner, pid: 3, type: "store", ownCpuS: 4 };
  expect(cpu([owner, child, store])).toBe(7);
  expect(cpu([{ ...owner, childCpuS: 2 }])).toBe(7);
  expect(cpu([{ ...owner, ownCpuS: 2, childCpuS: 2 }])).toBe(8);
});
it("separates Oxlint templates, preserves dependency pins and forecasts both long idles", async () => {
  const { pairBudget } = await import("../../bench/build-pair.mjs" as string);
  const { dependencies, BENCH_DEPS } = await import("../../bench/lib.mjs" as string);
  const shape = { files: 500, profile: "oxlint" };
  expect(run.templateKey(shape)).not.toBe(run.templateKey({ ...shape, profile: "default" }));
  expect(dependencies()).toEqual(BENCH_DEPS);
  expect(dependencies("oxlint")).toEqual({ ...BENCH_DEPS, oxlint: "1.90.0" });
  expect(() => dependencies("bad")).toThrow();
  expect(pairBudget({ ...shape, postStop: true }) - pairBudget(shape)).toBeGreaterThanOrEqual(
    2 * 420000,
  );
  expect(pairBudget(shape, 3800000)).toBeGreaterThan(3800000);
});
it("includes all descendants, bounded by the generated group and the final short group", async () => {
  const { reach } = await import("../../bench/module-tree.mjs" as string);
  expect([...reach(1, 500)]).toEqual([1, 3, 4, 7, 8, 9, 10, 15, 16, 17, 18, 19, 20, 21, 22]);
  expect([...reach(25, 51)]).toEqual(Array.from({ length: 25 }, (_, i) => i + 25));
  expect([...reach(51, 55)]).toEqual([51, 53, 54]);
});
