import { describe, expect, it } from "vitest";
import { WorktreePaths } from "../../../../src/core/fs/worktree-paths.js";
import { parsePytestEvents } from "../../../../src/runners/pytest/run/events.js";
import { observeBatch } from "../../../../src/runners/pytest/run/observed.js";
import { readBatch } from "../../../../src/runners/pytest/run/report.js";

const paths = new WorktreePaths("/repo");
const file = { testFile: { project: "py", path: "b.py" }, real: "/repo/b.py" };
const item = { nodeid: "b.py::test_b", path: file.real };
const collected = { type: "collected", items: [item] };
const start = { type: "start" };
const end = { type: "session" };

function events(sequence: string) {
  return sequence.split(" ").map((token, i) => {
    if (token.endsWith(".py"))
      return { type: "import", from: null, ctx: file.real, to: `/repo/${token}` };
    const [when, outcome, error] = token.split(":");
    return {
      type: "phase",
      nodeid: item.nodeid,
      when: when === "sub" ? "call" : when,
      ...(when === "sub" ? { subtest: true } : {}),
      outcome,
      duration: 0.001,
      longrepr: `E   ValueError: ${error ?? i}`,
      crash: null,
      location: { path: "b.py", line: 0, domain: "test_b" },
    };
  });
}

function parsed(rows: unknown[]) {
  return parsePytestEvents(rows.map((e) => JSON.stringify(e)).join("\n"));
}
function report(rows: unknown[]) {
  return readBatch(parsed(rows), [file], "/repo", paths).files[0];
}
const retry = "setup:passed call:rerun teardown:passed";
const pass = "setup:passed call:passed teardown:passed";
const incomplete = { completed: false, results: [] };

describe("the final pytest attempt (032-754)", () => {
  it.each([
    retry,
    "setup:rerun teardown:passed",
    "setup:passed call:passed teardown:rerun",
    `${retry} ${retry}`,
    "setup:passed call:rerun teardown:rerun",
    "setup:passed call:rerun",
  ])("keeps time and imports after %s", (first) => {
    const rows = [collected, ...events(`early.py ${first} late.py ${pass}`)];
    expect(report(rows)).toMatchObject({
      completed: true,
      durationMs: first.split(" ").length + 3,
      results: [{ outcome: "pass", errors: [] }],
    });
    expect(
      observeBatch(
        parsed(rows).filter((e) => e.type === "import"),
        [file],
        paths,
      ).closures[0]?.paths,
    ).toEqual(["b.py", "early.py", "late.py"]);
  });

  it.each([
    ["setup:failed teardown:passed", "[setup] 6"],
    ["setup:passed call:passed teardown:failed", "[teardown] 8"],
    ["setup:passed call:failed teardown:passed", "7"],
    ["setup:skipped teardown:passed", ""],
    ["setup:passed call:skipped teardown:passed", ""],
  ])("reports only the last attempt: %s", (last, message) => {
    const result = report([collected, ...events(`${retry} ${retry} ${last}`)])?.results[0];
    expect(result).toMatchObject(
      message ? { outcome: "fail", errors: [{ message }] } : { outcome: "skip", errors: [] },
    );
  });

  it.each([
    retry,
    `setup:passed call:failed teardown:rerun ${pass}`,
    `call:failed ${retry} ${pass}`,
    `call:failed ${retry} setup:skipped teardown:passed`,
    `setup:passed call:rerun teardown:failed ${pass}`,
    "setup:passed call:retried",
    "setup:passed call:retried teardown:passed",
    "setup:passed call:failed teardown:passed setup:passed call:retried teardown:passed",
    "setup:retried call:passed teardown:passed",
    "call:retried setup:passed call:passed teardown:passed",
    "setup:passed call:retried call:passed",
    `setup:passed teardown:failed ${pass}`,
    `setup:passed teardown:skipped ${pass}`,
    "setup:failed",
    `setup:passed teardown:passed setup:skipped teardown:passed ${pass}`,
    `setup:passed teardown:passed call:passed teardown:passed ${pass}`,
    "setup:passed call:passed teardown:retried",
    "call:retried call:passed teardown:passed",
    "setup:passed call:retried other:passed teardown:passed",
    "teardown:passed",
    "teardown:passed setup:passed",
    "setup:passed teardown:passed setup:passed",
    "setup:passed teardown:passed call:passed",
    "call:passed teardown:passed",
    `${retry} teardown:passed`,
    `${retry} setup:passed`,
    `${retry} setup:passed call:failed`,
    `${retry} setup:passed teardown:passed`,
    `${retry} call:passed teardown:passed`,
    `${retry} setup:skipped call:passed teardown:passed`,
    `${retry} ${pass} setup:passed`,
    `${retry} setup:passed other:passed call:passed teardown:passed`,
    `${retry} setup:passed setup:passed call:passed teardown:passed`,
    `${retry} setup:passed call:passed teardown:other`,
    `${retry} call:passed setup:passed teardown:passed`,
    `${retry} setup:passed call:passed other:passed`,
    `setup:unknown call:rerun ${pass}`,
    `setup:passed call:other teardown:passed`,
  ])("withholds %s", (sequence) => {
    expect(report([collected, ...events(sequence)])).toMatchObject(incomplete);
  });

  it.each([
    ["setup:passed teardown:failed:old", "setup:passed call:failed:last teardown:failed:hook"],
    [
      "setup:passed sub:failed:old teardown:passed",
      "setup:passed sub:failed:last call:failed:body teardown:passed",
    ],
    [`sub:failed:old ${retry}`, "sub:failed:last setup:passed call:failed:body teardown:passed"],
    [`sub:failed:old ${retry}`, "sub:failed:last setup:passed call:passed teardown:passed"],
  ])("retains the final failure despite earlier failures: %s then %s", (prior, last) => {
    const result = report([collected, ...events(`${prior} ${prior} ${last}`)])?.results[0];
    expect(result?.outcome).toBe("fail");
    expect(result?.errors.map((e) => e.message)).toEqual(
      last.includes(":hook")
        ? ["last", "[teardown] hook"]
        : last.includes(":body")
          ? ["last", "body"]
          : ["last"],
    );
  });

  it.each(["", " setup:passed", " setup:passed sub:passed teardown:passed"])(
    "a subtest is not flaky's hidden body, even if killed between attempts: %s",
    (rest) => {
      const hidden = "setup:passed sub:passed teardown:passed";
      expect(report([collected, ...events(hidden + rest)])).toMatchObject(incomplete);
    },
  );

  it("a green id executed twice in overlapping order is no hidden retry", () => {
    // `--dist each`: one controller logs both executions, the first teardown before the last.
    const twice =
      "setup:passed setup:passed call:passed call:passed teardown:passed teardown:passed";
    expect(report([collected, ...events(twice)])).toMatchObject({
      completed: true,
      results: [{ outcome: "pass", errors: [] }],
    });
  });

  it("keeps pytest-retry's setup and every call after its last retried call", () => {
    const first = "setup:passed call:retried call:passed call:retried";
    for (const [calls, outcome] of [
      ["call:passed", "pass"],
      ["call:failed", "fail"],
      ["call:passed call:failed call:passed", "fail"],
    ]) {
      const rows = events(`${first} ${calls} teardown:passed`);
      expect(report([collected, ...rows])).toMatchObject({
        completed: true,
        durationMs: rows.length,
        results: [
          {
            outcome,
            errors: outcome === "fail" ? [{ message: calls === "call:failed" ? "4" : "5" }] : [],
          },
        ],
      });
    }
  });

  it("keeps raw failures and takes a skip only from the enclosing call", () => {
    const retried = "setup:passed call:failed call:retried call:passed teardown:passed";
    expect(report([collected, ...events(retried)])?.results[0]).toMatchObject({
      outcome: "fail",
      errors: [{ message: "1" }],
    });
    const skipped = "setup:passed call:skipped call:passed teardown:passed";
    expect(report([collected, ...events(skipped)])?.results[0]?.outcome).toBe("pass");
  });

  it("does not count flaky's suppressed bodies as calls of the final attempt", () => {
    const hidden = "setup:passed teardown:passed";
    const last = "setup:passed call:passed call:failed:broken call:passed teardown:passed";
    expect(report([collected, ...events(`${hidden} ${hidden} ${last}`)])).toMatchObject({
      completed: true,
      results: [{ outcome: "fail", errors: [{ message: "broken" }] }],
      durationMs: 9,
    });
    expect(report([collected, ...events(`${hidden} ${pass}`)])).toMatchObject({
      completed: true,
      results: [{ outcome: "pass" }],
      durationMs: 5,
    });
  });

  it("retains a failed body closed by teardown when flaky omitted setup", () => {
    const result = report([
      collected,
      ...events("teardown:passed call:failed:no-setup teardown:passed"),
    ])?.results[0];
    expect(result).toMatchObject({ outcome: "fail", errors: [{ message: "no-setup" }] });
  });

  it("retains hook failures without a call and after hidden min_passes runs", () => {
    for (const sequence of [
      "setup:passed teardown:failed",
      "teardown:passed setup:passed call:passed teardown:failed",
    ]) {
      expect(report([collected, ...events(sequence)])?.results[0]?.outcome).toBe("fail");
    }
  });

  it("keeps failures before and after a passing or skipped subtest", () => {
    const rows = events(
      "setup:passed call:failed call:skipped call:failed call:passed teardown:failed",
    );
    expect(report([collected, ...rows])?.results[0]).toMatchObject({
      outcome: "fail",
      errors: [{ message: "1" }, { message: "3" }, { message: "[teardown] 5" }],
    });
  });

  it("never turns an unknown collector outcome into a completed empty file", () => {
    expect(
      report([
        { type: "collect", path: file.real, outcome: "other" },
        { type: "collected", items: [] },
      ]),
    ).toMatchObject(incomplete);
  });
});

describe("xdist reporters (032-754)", () => {
  const other = { testFile: { project: "py", path: "other.py" }, real: "/repo/other.py" };
  const neighbour = { nodeid: "other.py::test_pass", path: other.real };
  function read(...phases: unknown[]) {
    const rows = [
      start,
      start,
      { type: "collected", items: [item, neighbour] },
      ...phases,
      ...events(pass).map((e) => ({ ...e, pid: 3, nodeid: neighbour.nodeid })),
      end,
    ];
    const [own, kept] = readBatch(parsed(rows), [file, other], "/repo", paths).files;
    expect(kept).toMatchObject({ completed: true, results: [{ outcome: "pass" }] });
    return own;
  }
  const stream = (pid: number, sequence: string) => events(sequence).map((e) => ({ ...e, pid }));
  const fail = "setup:passed call:failed:broken teardown:passed";
  const sub = "setup:passed call:passed call:failed:broken call:passed teardown:passed";
  it("keeps completed files even when a worker disappears before its first phase", () => {
    expect(read()).toMatchObject(incomplete);
    expect(read(...stream(1, pass))).toMatchObject({ completed: true, durationMs: 3 });
    // For ordinary reports stable requires only a teardown, not a whole copy.
    expect(read(...stream(1, "call:failed:broken"), ...stream(2, "teardown:passed"))).toMatchObject(
      {
        completed: true,
        results: [{ outcome: "fail", errors: [{ message: "broken" }] }],
      },
    );
  });
  it("keeps stable's first reports and total time for ordinary duplicate executions", () => {
    // Under --dist each the controller can see both calls before either teardown.
    const controller = "setup:passed setup:passed call:passed call:passed teardown:passed";
    expect(read(...stream(1, pass), ...stream(2, pass), ...stream(3, controller))).toMatchObject({
      completed: true,
      durationMs: 11,
      results: [{ outcome: "pass" }],
    });
    expect(read(...stream(1, `setup:skipped teardown:passed ${pass}`))).toMatchObject({
      completed: true,
      durationMs: 5,
      results: [{ outcome: "skip", errors: [] }],
    });
  });
  it("does not borrow another reporter's teardown or require its session end", () => {
    expect(
      read(...stream(1, `${retry} setup:passed call:passed`), ...stream(2, "teardown:passed")),
    ).toMatchObject(incomplete);
    expect(
      read(...stream(1, "setup:passed call:passed"), ...stream(2, "teardown:passed")),
    ).toMatchObject(incomplete);
    expect(read(...stream(1, "setup:passed call:retried"), ...stream(2, pass))).toMatchObject({
      completed: true,
      durationMs: 3,
      results: [{ outcome: "pass" }],
    });
    expect(read(...stream(1, `${retry} ${fail}`), ...stream(2, retry))).toMatchObject({
      completed: true,
      durationMs: 6,
      results: [{ outcome: "fail", errors: [{ message: "broken" }] }],
    });
  });
  it("reads identical zero-duration subtests by reporter, not by content", () => {
    const [setup, call, teardown] = stream(1, pass);
    const same = { ...call, duration: 0 };
    const copy = [setup, same, same, call, teardown].map((e) => ({ ...e, pid: 2 }));
    expect(read(setup, same, same, ...copy, call, teardown)).toMatchObject({
      completed: true,
      results: [{ outcome: "pass" }],
    });
  });
  it("never discards a failed report beside a complete pass", () => {
    for (const complete of [pass, `${retry} ${pass}`, sub.replace("failed", "passed")]) {
      expect(read(...stream(1, complete), ...stream(42, "call:failed call:passed"))).toMatchObject(
        incomplete,
      );
    }
    expect(read(...stream(1, pass), ...stream(2, fail))).toMatchObject(incomplete);
    expect(read(...stream(1, pass), ...stream(2, "teardown:failed"))).toMatchObject(incomplete);
    expect(
      read(...stream(1, "setup:passed"), ...stream(2, "call:passed teardown:passed")),
    ).toMatchObject(incomplete);
    expect(read(...stream(1, `${pass} setup:passed call:failed`))).toMatchObject(incomplete);
    expect(read(...stream(1, `${pass} setup:passed sub:failed teardown:passed`))).toMatchObject(
      incomplete,
    );
    expect(read(...stream(1, `${pass} setup:failed:broken teardown:passed`))).toMatchObject({
      completed: true,
      results: [{ outcome: "fail", errors: [{ message: "[setup] broken" }] }],
    });
    expect(read(...stream(1, `setup:skipped teardown:passed ${fail}`))).toMatchObject({
      completed: true,
      results: [{ outcome: "fail", errors: [{ message: "broken" }] }],
    });
  });
  it.each([fail, "setup:passed sub:failed:broken call:passed teardown:passed"])(
    "keeps a failed execution and its same-file neighbour: %s",
    (failed) => {
      const sameFile = { ...item, nodeid: "b.py::test_other" };
      for (const [first, second] of [
        [pass, failed],
        [failed, pass],
      ]) {
        const duplicates = stream(1, `${first} ${second}`);
        for (const each of [true, false]) {
          const items = each ? [item, sameFile] : [item, item, sameFile];
          const rows = [
            { type: "collected", items },
            ...duplicates,
            ...(each ? [...stream(2, pass), ...stream(3, failed)] : []),
            ...stream(1, pass).map((p) => ({ ...p, nodeid: sameFile.nodeid })),
          ];
          const failure = { outcome: "fail", errors: [{ message: "broken" }] };
          expect(report(rows)).toMatchObject({
            completed: true,
            results: [...(each ? [failure] : [failure, failure]), { outcome: "pass" }],
          });
        }
      }
    },
  );
  it("requires agreement between complete streams, not identical timings", () => {
    expect(
      read(...stream(1, sub), ...stream(2, sub).map((e) => ({ ...e, duration: 1 }))),
    ).toMatchObject({
      completed: true,
      durationMs: 5,
      results: [{ outcome: "fail", errors: [{ message: "broken" }] }],
    });
    expect(
      read(...stream(1, sub), ...stream(2, "setup:passed call:failed:broken"))?.results[0]?.outcome,
    ).toBe("fail");
    expect(read(...stream(1, retry), ...stream(2, sub))).toMatchObject({
      completed: true,
      results: [{ outcome: "fail", errors: [{ message: "broken" }] }],
    });
    expect(read(...stream(1, sub), ...stream(2, sub), ...stream(3, pass))).toMatchObject(
      incomplete,
    );
    expect(read(...stream(1, `${retry} ${fail}`), ...stream(2, `${retry} ${pass}`))).toMatchObject(
      incomplete,
    );
    expect(
      read(...stream(1, `${retry} ${pass}`), ...stream(2, "setup:skipped teardown:passed")),
    ).toMatchObject(incomplete);
    expect(read(...stream(1, sub), ...stream(2, sub.replace("broken", "different")))).toMatchObject(
      incomplete,
    );
    expect(
      read(...stream(1, sub), ...stream(2, "setup:passed call:other teardown:passed")),
    ).toMatchObject(incomplete);
  });
});
