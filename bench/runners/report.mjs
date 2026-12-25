// `node report.mjs <results dir>`: a Markdown table of both sides. Exit 1 when
// the beta gave more wrong results, or told more results twice, than stable.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const dir = process.argv[2];
const legs = readdirSync(dir)
  .filter((f) => f.endsWith(".json"))
  .map((f) => ({ file: f, ...JSON.parse(readFileSync(join(dir, f), "utf8")) }));
const setups = [...new Set(legs.map((l) => l.file.replace(/-(stable|beta)\.json$/, "")))].sort();
const seconds = (ms) => (ms == null ? "never" : `${(ms / 1000).toFixed(1)} s`);
const median = (list) => [...list].sort((a, b) => a - b)[list.length >> 1];
const find = (leg, title) => leg?.steps.find((s) => s.step === title);

function edits(leg) {
  const all = leg?.steps.filter((s) => "told" in s) ?? [];
  return {
    all,
    right: all.filter((s) => s.ok).length,
    // Exit 3 is no verdict; the opposite of what the edit did is a wrong one.
    wrong: all.filter((s) => !s.ok && (s.exit === 0 || s.exit === 1)).length,
    silent: all.filter((s) => s.ok && s.told === null).length,
    repeated: all.filter((s) => s.repeated > 0).length,
  };
}

function fix(leg, kind) {
  const right = (leg?.steps ?? []).filter((s) => s.edit && s.kind === kind && s.ok);
  const times = right.filter((s) => s.step.endsWith("fix")).map((s) => s.ms);
  return times.length > 0 ? seconds(median(times)) : "never";
}

function time(leg, title) {
  const s = find(leg, title);
  if (!s) return leg?.finished ? "-" : "not reached";
  return s.ok ? seconds(s.ms) : "never";
}

function verdict(leg) {
  const s = find(leg, "full run");
  if (!s) return "-";
  return s.ok ? "yes" : "none";
}

function reuse(leg) {
  const s = find(leg, "second worktree reuses the results");
  return s ? `${s.counts?.passing ?? 0} of ${s.of}` : "-";
}

const notes = [];
function note(setup, side, leg, e) {
  const say = (text) => notes.push(`- ${setup}, ${side}: ${text}`);
  if (!leg) return say("**no result file**");
  if (!leg.finished) say(`ended early after "${leg.steps.at(-1)?.step}"`);
  if (e.wrong) say(`**${e.wrong} WRONG result(s)**`);
  if (e.silent) say(`${e.silent} result(s) never told to the agent`);
  if (e.repeated) say(`${e.repeated} result(s) told more than once`);
  if (find(leg, "setup file, break")?.ok === false)
    say("**an old pass stayed after the setup file broke**");
  const removed = find(leg, "instances removed");
  if (removed?.ok === false) say(`**a remote instance may be left: ${removed.left}**`);
  for (const s of leg.steps) {
    if (s.reason) say(s.reason);
    if (s.step === "error") say(`harness error: ${s.text.split("\n")[0]}`);
  }
}

const columns = [
  "Setup",
  "Right results",
  "First full pass",
  "`run --all` verdict",
  "Fix has its result",
  "Setup file fixed, all pass",
  "Back on the old branch",
  "Second worktree reuses",
];
const lines = [
  'Each cell: stable / beta. "never": no result within the limit of that step.',
  "",
  `| ${columns.join(" | ")} |`,
  `|${"---|".repeat(columns.length)}`,
];
let worse = false;
for (const setup of setups) {
  const [stable, beta] = ["stable", "beta"].map((side) =>
    legs.find((l) => l.file === `${setup}-${side}.json`),
  );
  const [es, eb] = [edits(stable), edits(beta)];
  const pair = (get, ...rest) => `${get(stable, ...rest)} / ${get(beta, ...rest)}`;
  const kinds = [...new Set([...es.all, ...eb.all].filter((s) => s.edit).map((s) => s.kind))];
  const fixes = kinds.map((k) => `${kinds.length > 1 ? `${k} ` : ""}${pair(fix, k)}`);
  const cells = [
    setup,
    `${es.right} of ${es.all.length} / ${eb.right} of ${eb.all.length}`,
    pair(time, "first full pass"),
    pair(verdict),
    fixes.join("; ") || "never",
    pair(time, "setup file, fix"),
    pair(time, "back on the old branch"),
    pair(reuse),
  ];
  lines.push(`| ${cells.join(" | ")} |`);
  note(setup, "stable", stable, es);
  note(setup, "beta", beta, eb);
  if (eb.wrong > es.wrong || eb.repeated > es.repeated) worse = true;
}
console.log([...lines, "", ...(notes.length > 0 ? notes : ["No notes."])].join("\n"));
process.exitCode = worse ? 1 : 0;
