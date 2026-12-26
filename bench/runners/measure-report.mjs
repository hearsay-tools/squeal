// `node measure-report.mjs <results dir> <runs> <setup>...`: every run of a
// `run.sh --measure`, as Markdown. Exit 1 when a side gave a wrong result, 2 when
// a run is missing or cut short, or its `run --all` had no verdict. Times change
// no exit code.
import { readFileSync } from "node:fs";
import { join } from "node:path";

const [dir, count, ...setups] = process.argv.slice(2);
const runs = Array.from({ length: Number(count) }, (_, i) => i + 1);
const SIDES = ["stable", "beta"];
const notes = [];
let wrong = false;
let incomplete = false;

/** The opposite of what the edit did, or a failure where every test passes. */
const isWrong = (s) =>
  ("told" in s && !s.ok && (s.exit === 0 || s.exit === 1)) ||
  (s.counts?.failing ?? s.after?.counts?.failing) > 0;

function checkStep(s, say) {
  if (isWrong(s)) {
    wrong = true;
    say(`**WRONG result in "${s.step}"**`);
  } else if (s.ok === false) {
    incomplete = true;
    say(`"${s.step}" did not get there: ${String(s.text ?? s.outcome ?? "").split("\n")[0]}`);
  }
  // Every file can pass in the end, but the command that asked had no answer: its
  // time is not that of a finished `run --all`, so it is here and in no table.
  if ("verdictMs" in s && s.exit !== 0) {
    incomplete = true;
    const passed = s.ok ? `; every file passed after ${(s.ms / 1000).toFixed(1)} s` : "";
    say(
      `no rate for "${s.step}": \`run --all\` exited ${s.exit} after ${(s.verdictMs / 1000).toFixed(1)} s, ${s.text.split("\n")[0].replace(/^Checkpoint \S+ /, "")}${passed}`,
    );
  }
  if (s.told === null) say(`"${s.step}" was never told to the agent`);
  if (s.repeated > 0) say(`"${s.step}" was told more than once`);
}

function checkHooks(hooks, say) {
  const failed = hooks.filter((h) => h.code !== 0).length;
  if (failed) say(`${failed} hook call(s) did not exit 0`);
  const late = hooks.filter((h) => h.ms > 2000).length;
  if (late) say(`${late} hook call(s) over Claude Code's limit of 2 s`);
}

function read(setup, side, run) {
  const name = `${setup}-${side}-r${run}`;
  const say = (text) => notes.push(`- ${name}: ${text}`);
  let leg = null;
  try {
    leg = JSON.parse(readFileSync(join(dir, `${name}.json`), "utf8"));
  } catch {}
  if (!leg?.finished) {
    incomplete = true;
    say(leg ? `ended early after "${leg.steps.at(-1)?.step}"` : "no result file");
  }
  for (const s of leg?.steps ?? []) checkStep(s, say);
  checkHooks(leg?.hooks ?? [], say);
  return leg;
}

const legs = new Map();
for (const setup of setups)
  for (const side of SIDES)
    legs.set(
      `${setup}-${side}`,
      runs.map((run) => read(setup, side, run)),
    );

const median = (list) => {
  const s = [...list].sort((a, b) => a - b);
  return s.length % 2 ? s[s.length >> 1] : (s[s.length / 2 - 1] + s[s.length / 2]) / 2;
};
const rate = (s) => (s?.ok && s.exit === 0 ? s.count / (s.ms / 1000) : null);
function hook(name, phase, at) {
  return (leg) => {
    const ms = (leg?.hooks ?? [])
      .filter((h) => h.name === name && h.phase === phase)
      .map((h) => h.ms)
      .sort((a, b) => a - b);
    return ms.length < 100 ? null : ms[Math.max(0, Math.ceil(ms.length * at) - 1)];
  };
}
const metrics = [
  ["first full pass, files/s", (leg) => rate(leg?.steps.find((s) => s.step === "first full pass"))],
  [
    "branch switch, files/s (median of the run's switches)",
    (leg) => {
      const rates = (leg?.steps ?? [])
        .filter((s) => s.step.startsWith("branch switch"))
        .map(rate)
        .filter((r) => r !== null);
      return rates.length ? median(rates) : null;
    },
  ],
];
// Every run's list of files, also of a run that was cut: above 100 of 100, files went to a runner twice.
const named = (which) => (leg) => {
  const steps = (leg?.steps ?? []).filter((s) => s.step.startsWith(which));
  const shares = steps.filter((s) => s.ran > 0).map((s) => (100 * s.ran) / s.count);
  return steps.length && shares.length === steps.length ? median(shares) : null;
};
metrics.push(
  ["first full pass, files sent to a runner for each 100 to run", named("first full pass")],
  [
    "branch switch, files sent to a runner for each 100 to run (median of the run's switches)",
    named("branch switch"),
  ],
);
/** These calls are in no phase above: too few for a percentile, and slower than the rest. */
metrics.push([
  "PostToolBatch, first call after a branch switch, ms (median of the run's switches)",
  (leg) => {
    const first = (leg?.hooks ?? []).filter((h) => h.name === "post-tool-batch").slice(0, 3);
    return first.length === 3 && first.every((h) => h.phase === null)
      ? median(first.map((h) => h.ms))
      : null;
  },
]);
/** One call in a run, before any daemon: with no phase, unlike the sessions at the end of a run. */
const starts = (leg, phase) =>
  (leg?.hooks ?? []).filter((h) => h.name === "session-start" && h.phase === phase);
metrics.push(
  [
    "SessionStart, the first in the clone, no Squeal running, ms",
    (leg) => starts(leg, null)[0]?.ms ?? null,
  ],
  [
    "SessionStart, Squeal running and idle, median of 20, ms",
    (leg) => {
      const ms = starts(leg, "new session").map((h) => h.ms);
      return ms.length === 20 ? median(ms) : null;
    },
  ],
);
for (const [name, title] of [
  ["post-tool-batch", "PostToolBatch"],
  ["pre-tool-use", "PreToolUse"],
])
  for (const phase of ["idle", "running"])
    for (const [at, label] of [
      [0.5, "p50"],
      [0.95, "p95"],
      [1, "longest"],
    ])
      metrics.push([
        `${title}, ${phase === "idle" ? "idle" : "tests run"}, ${label} ms`,
        hook(name, phase, at),
      ]);

const show = (n) => (n === null ? "-" : n.toFixed(1));
/** The difference of the medians, when it is larger than the spread of either side's own runs. */
function compare(from, to) {
  const [a, b] = [from, to].map((list) => list.filter((n) => n !== null));
  if (a.length < 2 || b.length < 2) return "too few valid runs";
  const spread = Math.max(...[a, b].map((l) => Math.max(...l) - Math.min(...l)));
  const by = median(b) - median(a);
  if (Math.abs(by) <= spread) return "not shown";
  return `${by > 0 ? "+" : ""}${show(by)} (${(median(b) / median(a)).toFixed(2)}x)`;
}

function table(title, left, right, names) {
  const lines = [
    `## ${title}`,
    "",
    `| | ${names[0]}, each run | ${names[1]}, each run | ${names[1]} against ${names[0]} |`,
    "|---|---|---|---|",
  ];
  for (const [label, get] of metrics) {
    const [a, b] = [left.map(get), right.map(get)];
    lines.push(
      `| ${label} | ${a.map(show).join(", ")} | ${b.map(show).join(", ")} | ${compare(a, b)} |`,
    );
  }
  return [...lines, ""].join("\n");
}

console.log(
  '"not shown": the medians differ by no more than the spread of one side\'s own runs. "-": fewer than 100 calls, no result, or a `run --all` without a verdict.\n',
);
for (const setup of setups)
  console.log(table(setup, legs.get(`${setup}-stable`), legs.get(`${setup}-beta`), SIDES));
if (setups.includes("vitest") && setups.includes("mixed"))
  for (const side of SIDES)
    console.log(
      table(
        `mixed against vitest, ${side}`,
        legs.get(`vitest-${side}`),
        legs.get(`mixed-${side}`),
        ["vitest", "mixed"],
      ),
    );
console.log((notes.length ? notes : ["No notes."]).join("\n"));
if (incomplete) console.log("\n**INCOMPLETE: at least one run has no full result or no verdict.**");
process.exitCode = wrong ? 1 : incomplete ? 2 : 0;
