// The table of D17 (spec 032): what it calls above the limit, and what it never calls met.
import { expect, test } from "vitest";

const { jobsOf } = await import("../../bench/d17/jobs.mjs" as string);
const { anonymous, processSeconds } = await import("../../bench/d17/meter.mjs" as string);
const { build, judge, render } = await import("../../bench/d17/table.mjs" as string);

const pairs = (stable: number[], beta: number[], control: number[]) =>
  stable.map((s, i) => ({ stable: s, beta: beta[i], control: control[i] }));

test("a cell is above the limit only outside of what stable shows against itself", () => {
  expect(judge(pairs([1, 1, 1], [1.3, 1.2, 1.4], [1.02, 0.99, 1])).mark).toBe("**ABOVE**");
  const noisy = judge(pairs([1, 1, 1], [1.3, 0.9, 1.4], [1.5, 1, 1]));
  expect([noisy.ratio, noisy.noise]).toEqual([1.3, 1.5]);
  expect(noisy.mark).toBe("over, but stable differs from itself as much");
  expect(judge(pairs([1, 1, 1], [1.09, 1.05, 1.1], [1, 1, 1])).mark).toBe("");
});

test("one far pair of stable hides no beta whose every run is slower", () => {
  expect(judge(pairs([1, 1.6, 1], [1.7, 1.8, 1.9], [1, 1, 1])).mark).toBe("**ABOVE**");
});

test("without a control an excess is said, and a single run proves nothing by being apart", () => {
  expect(judge([{ stable: 1, beta: 2, control: undefined }]).mark).toBe("over, no control");
  expect(judge(pairs([1], [1.2], [1.3])).mark).toMatch(/^over, but/);
});

const record = (value: number | null, more = {}) => ({
  finished: true,
  wrong: [],
  cells: { edit: [value, value], "hook, ms": Array.from({ length: 30 }, (_, i) => i + 1) },
  ...more,
});
const jobs = [{ lane: "jest", files: 100, pairs: 3 }];
const all = (beta: (pair: number) => object | undefined) =>
  new Map(
    [1, 2, 3].flatMap((n) => [
      [`jest-stable-${n}`, record(1)],
      [`jest-control-${n}`, record(1)],
      ...(beta(n) ? [[`jest-beta-${n}`, beta(n)]] : []),
    ]) as [string, object][],
  );

test("the worst ratio comes first, and a hook has its slowest tenth too", () => {
  const { rows, missing } = build(
    all(() => record(2)),
    jobs,
  );
  expect(missing).toEqual([]);
  expect(rows.map((r: { cell: string }) => r.cell)).toEqual([
    "edit",
    "hook, ms",
    "hook, ms, slowest tenth",
  ]);
  expect(rows[2]?.stable).toBe(27);
});

test("a lost run, a run that ended early and a cell without a result are named, never met", () => {
  const broken = (n: number) =>
    n === 1 ? undefined : record(null, n === 2 ? { finished: false } : {});
  const table = build(all(broken), jobs);
  expect(table.missing).toEqual([
    "jest, beta, run 1",
    "jest, beta, run 2 (ended early)",
    "jest, edit: 0 of 3 pairs",
    "jest, hook, ms: 2 of 3 pairs",
    "jest, hook, ms, slowest tenth: 2 of 3 pairs",
  ]);
  expect(table.rows[0]).toMatchObject({ cell: "edit", mark: "not measured" });
  expect(render(table, { beta: "b", stable: "s" })).toContain("INCOMPLETE: 5");
});

test("a wrong result stands above the table", () => {
  const text = render(
    build(
      all(() => record(1, { wrong: ["edit 5: exit 0"] })),
      jobs,
    ),
    {
      beta: "b",
      stable: "s",
    },
  );
  expect(text.indexOf("jest, run 1: edit 5: exit 0")).toBeGreaterThan(0);
  expect(text.indexOf("edit 5: exit 0")).toBeLessThan(text.indexOf("| Runner |"));
});

test("the run file chooses lanes, files and pairs, and the whole table takes one pair of the long-used store", () => {
  expect(jobsOf({}).map((j: { lane: string; pairs: number }) => [j.lane, j.pairs])).toEqual([
    ["vitest-5", 3],
    ["beside", 3],
    ["writer", 3],
    ["vitest-4", 3],
    ["jest", 3],
    ["node-test", 3],
    ["pytest", 3],
    ["lint", 3],
    ["writes", 3],
    ["used", 1],
    ["docker-jest", 3],
    ["docker-node-test", 3],
    ["docker-pytest", 3],
  ]);
  expect(jobsOf({ lanes: "used", results: "1c40" })).toEqual([
    { lane: "used", files: 2950, pairs: 3, results: "1c40" },
  ]);
  expect(jobsOf({ lanes: "vitest-3,jest", files: 60, pairs: 1 })).toEqual([
    { lane: "vitest-3", files: 60, pairs: 1 },
    { lane: "jest", files: 60, pairs: 1 },
  ]);
});

test("the table names the commit whose CI results the long-used store took", () => {
  const used = [{ lane: "used", files: 2950, pairs: 1 }];
  const records = new Map(
    ["stable", "control", "beta"].map((arm) => [
      `used-${arm}-1`,
      record(1, { commit: "0c96c4c0" }),
    ]),
  );
  const run = { beta: "b", stable: "s" };
  expect(render(build(records, used), run)).toContain(
    "repository at 0c96c4c0, with its CI results",
  );
  expect(render(build(new Map(), used), run)).not.toContain("with its CI results");
});

test("the meter reads a process by its whole time and its anonymous memory", () => {
  const stat = `12 (a (b) c) S 1 12 12 0 -1 4194560 1 0 0 0 250 50 7 7 20 0 9 0 1 1 1`;
  expect(processSeconds(stat)).toBe(3);
  expect(processSeconds("")).toBe(0);
  expect(anonymous("VmRSS:\t 9 kB\nRssAnon:\t    2048 kB\n")).toBe(2 ** 21);
});

test("an unnamed wait that answers before the result is not compared", () => {
  const cell = "fix until its result, wait for no name";
  const run = (took: number | null, holds: boolean) =>
    record(1, {
      cells: { [cell]: [took] },
      answers: [
        { what: "fix", way: "no name", answered: 450, recorded: 600, holds, says: "1 running" },
      ],
    });
  const one = [{ lane: "jest", files: 100, pairs: 1 }];
  const table = (stable: object) =>
    build(
      new Map([
        ["jest-stable-1", stable],
        ["jest-control-1", stable],
        ["jest-beta-1", run(1.2, true)],
      ]),
      one,
    );
  const early = table(run(null, false));
  expect(early.rows[0].mark).toBe(
    "not comparable: stable and control can answer before the result",
  );
  expect(early.missing).toEqual([]);
  expect(render(early, { beta: "b", stable: "s" })).toContain(
    "| jest | fix | stable | 0 of 1 | 1 | 0.45 | 0.60 | 1 running |",
  );
  expect(table(run(0.45, true)).rows[0].mark).toBe("**ABOVE**");
});
