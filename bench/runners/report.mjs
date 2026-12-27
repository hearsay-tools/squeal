// `node report.mjs <results dir> [setup]...`: a Markdown table of both sides for
// the setups that ran (default: those with a file). Exit 1 when the beta gave
// more wrong results than stable, or told more of them twice or not at all.
// Exit 2 when a leg is missing or cut short, or stable never passed, so that
// part compares nothing. A worse beta wins over an incomplete comparison.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const [dir, ...expected] = process.argv.slice(2);
const found = readdirSync(dir).filter((f) => /-(stable|beta)\.json$/.test(f));
const named = found.map((f) => f.replace(/-(stable|beta)\.json$/, ""));
const setups = [...new Set([...expected, ...named])].sort();

/** Null for a file that is missing or not a whole record. */
function read(file) {
  try {
    const leg = JSON.parse(readFileSync(join(dir, file), "utf8"));
    return Array.isArray(leg.steps) ? leg : null;
  } catch {
    return null;
  }
}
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
/** Whether the leg ran to its end without a fault of the harness. */
const whole = (leg) => Boolean(leg?.finished) && !find(leg, "error");

function note(setup, side, leg, e) {
  const say = (text) => notes.push(`- ${setup}, ${side}: ${text}`);
  if (!leg) return say("**no result file, or a damaged one**");
  if (!leg.finished) say(`ended early after "${leg.steps.at(-1)?.step}"`);
  if (e.wrong) say(`**${e.wrong} WRONG result(s)**`);
  if (e.silent) say(`${e.silent} result(s) never told to the agent`);
  if (e.repeated) say(`${e.repeated} result(s) told more than once`);
  if (find(leg, "setup file, break")?.ok === false)
    say("**an old pass stayed after the setup file broke**");
  const all = find(leg, "full run");
  if (all?.ok === false) say(`\`run --all\`: ${(all.text ?? "").split("\n")[0] || "no reason"}`);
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
let incomplete = setups.length === 0;
for (const setup of setups) {
  const [stable, beta] = ["stable", "beta"].map((side) => read(`${setup}-${side}.json`));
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
  if (["wrong", "repeated", "silent"].some((k) => eb[k] > es[k])) worse = true;
  if (!whole(stable) || !whole(beta)) incomplete = true;
  else if (!find(stable, "first full pass")?.ok) {
    notes.push(`- ${setup}: stable never passed, so this setup compares nothing`);
    incomplete = true;
  }
}
console.log([...lines, "", ...(notes.length > 0 ? notes : ["No notes."])].join("\n"));
if (incomplete) console.log("\n**INCOMPLETE: at least one setup compares nothing.**");
process.exitCode = worse ? 1 : incomplete ? 2 : 0;
