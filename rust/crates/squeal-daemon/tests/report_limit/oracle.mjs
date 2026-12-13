// Run with Node --import tsx. The Rust fixture uses the same synthetic check rows,
// prices warning/primer before assembly and appends the Stop suffix afterwards.
import {
  formatDelta,
  formatRegistration,
  notValidatedLine,
} from "../../../../../src/core/delivery/format.ts";
import { withPrimer } from "../../../../../src/harness/shared/primer.ts";
import { knownFailuresLine } from "../../../../../src/harness/shared/text.ts";

const cmd = "my sq";
const header = {
  revision: 0,
  testFilesListed: false,
  daemon: { state: "alive", lastHeartbeatAt: 10 },
};
const cases = {};
function failures(n) {
  return Array.from({ length: n }, (_, i) => {
    const id = String(i + 1).padStart(2, "0");
    return {
      check: {
        kind: "test",
        project: "app",
        testPath: "x",
        fullName: `case ${id} ${"n".repeat(60)}`,
      },
      kind: "pass-to-fail",
      from: "pass",
      to: "fail",
      origin: { kind: "own" },
      validity: "stale",
      observedAt: 1,
      location: null,
      summary: `${id} 💡${"x".repeat(295)}`,
    };
  });
}
function report(n, pad, command = cmd, edited = false) {
  const entries = failures(n);
  const down = { state: "down", since: null };
  const delta = {
    header: edited ? { ...header, daemon: down } : header,
    entries,
    code: { entries: [], more: 0, recount: { reason: "threshold", threshold: 22, over: 0 } },
    lint: { entries: [], more: 0, failed: `lint 💡${"a".repeat(pad)}` },
  };
  const line = edited ? `\n${notValidatedLine(down, command)}` : "";
  return {
    tool: formatDelta(delta, command, 10000 - line.length) + line,
    stop:
      formatDelta(delta, command, 10000, "full") +
      "\n" +
      knownFailuresLine(entries, command, header),
  };
}
const ordinary = failures(21);
ordinary.at(-1).check.fullName += "n".repeat(141);
cases.ordinary = formatDelta({ header, entries: ordinary }, cmd);
cases.ordinaryCut = formatDelta({ header, entries: ordinary }, "c".repeat(700));
for (const pad of [41, 42, 43]) {
  const { tool, stop } = report(21, pad);
  cases[`tool${pad}`] = tool;
  cases[`stop${pad}`] = stop;
}
cases.overflow = report(40, 0).tool;
cases.warning = report(40, 0, cmd, true).tool;
cases.cut = report(40, 0, "c".repeat(700)).tool;
for (const primer of [false, true]) {
  const reg = (pad) => {
    const seed = { header, knownFailures: [], lint: { failed: `💡${"a".repeat(pad)}` } };
    return primer ? withPrimer(seed, cmd) : formatRegistration(seed, 10000, cmd);
  };
  for (const n of [9999, 10000, 10001]) cases[`reg${primer}${n}`] = reg(n - reg(0).length);
}
const seed = (pad) =>
  formatRegistration(
    {
      header,
      knownFailures: failures(1).map((f) => ({ ...f, recordedUnknown: true })),
      lint: { failed: `💡${"a".repeat(pad)}` },
    },
    10000,
    cmd,
  );
const exact = 9500 + 10000 - seed(9500).length;
cases.disclosed = seed(exact);
cases.clipped = seed(exact + 20);
process.stdout.write(JSON.stringify(cases));
