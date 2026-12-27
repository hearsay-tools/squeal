// The scorecard's "Used store" section (README, "The used-store cell"). It reads what a leg
// left, also a leg that failed or stopped early, so it takes nothing for granted: a number
// that was not measured says so. Longest and count, never only a mean.
import { USUAL_MS } from "./edit-limit.mjs";
import { legFacts } from "./used-facts.mjs";

const TABLES = {
  store: [
    "worktrees",
    "known_states",
    "state_born",
    "test_file_keys",
    "file_hashes",
    "results",
    "runs",
    "imports",
    "import_files",
    "import_rekeys",
  ],
  code: ["files", "coverage"],
};
const NOT = "not measured";

/**
 * A leg's errors for a reader: the steps' own reasons in full, then the checks of the scripted
 * edits as one count with the first of them. `scores.json` keeps every one (`gateFails`).
 */
export function briefErrors(errors) {
  const edit = /(?:^|: )(?:missing (?:failure|recovery) delivery|wrong or late|missed) /;
  const reasons = errors.filter((e) => !edit.test(e));
  // The leg and the report both check a session; the report's lines have no worktree.
  const checks = errors.filter((e) => edit.test(e) && /^wt\d+: /.test(e));
  const edits = checks.length ? checks : errors.filter((e) => edit.test(e));
  if (edits.length) reasons.push(`${edits.length} failed checks of edits; first: ${edits[0]}`);
  return reasons.map((e) => (e.length > 600 ? `${e.slice(0, 600)} ...` : e));
}

const s = (ms) => (Number.isFinite(ms) ? `${(ms / 1000).toFixed(ms < 9950 ? 2 : 0)} s` : NOT);
const count = (n) => (n === undefined || n === null ? "-" : n.toLocaleString("en-US"));
const size = (store) =>
  store?.bytes ? `${((store.bytes + (store.wal ?? 0)) / 1e9).toFixed(2)} GB` : NOT;
function first(f, i) {
  const m = f.firstMessage[i];
  if (!m) return NOT;
  const last = m.attempts.at(-1);
  if (m.ms !== null) return `${s(m.ms)} (ask ${m.attempts.length})`;
  return `**none** in ${m.attempts.length} asks; last: ${(last.text ?? last.stderr) || "no text"}`;
}
function listing(f, i) {
  const l = f.listed[i];
  if (!l) return NOT;
  return l.ms === null ? `**never**; last: ${l.last}` : s(l.ms);
}
/** A failed leg did other work than its pair, so its locks and times stand for themselves. */
const own = (f, text) => (f.errors.length ? `failed leg: ${text}` : text);
const timing = (t, of) =>
  `${t ? `p50 ${s(t.p50Ms)}, longest ${s(t.maxMs)}` : "**none**"}; ${of - (t?.n ?? 0)} of ${of} never`;

/** Each edit slower than 60 s by name: a middle value would hide them. */
function slow(f, compared) {
  const named = f.slow.map((e) => {
    const time =
      e.ms === null
        ? `no result in ${s(e.waitedMs)}`
        : `${s(e.ms)}${e.overLimit ? ", **past its limit**" : ""}`;
    return `wt${e.wt} ${e.type} ${e.step}: ${time}${e.lockMs ? ` (store lock ${s(e.lockMs)})` : ""}`;
  });
  const all = [`${f.slow.length} of ${f.sessions.edits}`, ...named].join("; ");
  return compared ? all : `${all}; not compared, only one leg ran`;
}
function limits(f) {
  return f.limits
    .map(({ wt, ms, shortFrom }) => {
      if (shortFrom !== null)
        return `wt${wt} ${s(ms)}, ${s(USUAL_MS)} from step ${shortFrom} on after 3 edits in a row without a result`;
      return `wt${wt} ${s(ms ?? USUAL_MS)}${ms === USUAL_MS ? " after a failed start" : ""}`;
    })
    .join("; ");
}

/** Beta.20 lost its daemon again and again, which no other row showed. */
function daemons(d) {
  if (!d) return NOT;
  return d.count ? `${d.count}; lived ${s(d.minMs)} to ${s(d.maxMs)}` : "**none**";
}

const lost = (f) => Object.values(f.lostCoverage ?? {}).reduce((a, b) => a + b, 0);

function table(legs) {
  const row = (label, cellOf) =>
    `| ${label} | ${legs.map((f) => cellOf(f).replace(/\s+/g, " ").replaceAll("|", "\\|")).join(" | ")} |`;
  const both = (f, key, show) => {
    const kernel = f.kernel?.error
      ? `${NOT}: ${f.kernel.error}`
      : f.kernel
        ? show(f.kernel[key])
        : NOT;
    const counted = f.own ? show(f.own[key]) : NOT;
    return own(f, `${counted}; ${kernel}`);
  };
  return [
    `| | ${legs.map((f) => (f.backend === "ts" ? "TS" : "Rust")).join(" | ")} |`,
    `|---|${legs.map(() => "---").join("|")}|`,
    row("Leg", (f) =>
      f.errors.length
        ? `**failed**${f.failedStep ? ` at ${f.failedStep}` : ""}`
        : lost(f)
          ? `**pass, with ${lost(f)} coverage records lost by stable**`
          : "correct",
    ),
    row("Harness samples each process's memory", (f) =>
      f.sampleMs ? `every ${f.sampleMs} ms` : NOT,
    ),
    ...Object.entries(TABLES).flatMap(([name, tables]) => [
      row(`${name}.sqlite before the start`, (f) => size(f.before?.[name])),
      ...tables.map((t) => row(`${name}.${t} rows`, (f) => count(f.before?.[name]?.rows?.[t]))),
    ]),
    row("First session message, wt0 (known)", (f) => first(f, 0)),
    row("First session message, wt1 (new)", (f) => first(f, 1)),
    row("Test files listed, wt0 / wt1", (f) => `${listing(f, 0)} / ${listing(f, 1)}`),
    row("Longest store lock (own count; seen in the kernel)", (f) => both(f, "maxMs", s)),
    row("Locks over 250 ms (own count; seen in the kernel)", (f) => both(f, "over250ms", count)),
    row("Writes behind the longest locks (own count)", (f) =>
      own(
        f,
        f.longest
          .slice(0, 3)
          .map((h) => `${s(h.ms)} ${h.store} ${h.by}, ${count(h.rows)} rows`)
          .join("; ") || "none named",
      ),
    ),
    row("Failures the daemon counts itself (owner; cleanup)", (f) =>
      f.failures ? `${count(f.failures.owner)}; ${count(f.failures.cleanup)}` : NOT,
    ),
    row("Daemons started (TS: one for each worktree)", (f) => daemons(f.daemons)),
    row("Hooks silent where text is expected", (f) =>
      f.sessions.expected ? `${f.sessions.silent} of ${f.sessions.expected}` : NOT,
    ),
    row("Hooks refused or failed", (f) =>
      f.sessions.hooks ? `${f.sessions.refusedHooks} of ${f.sessions.hooks}` : NOT,
    ),
    row("Edit to result", (f) =>
      f.sessions.edits ? own(f, timing(f.sessions.result, f.sessions.edits)) : NOT,
    ),
    row("Limit for one edit", (f) => limits(f) || NOT),
    row(`Edits slower than ${USUAL_MS / 1000} s`, (f) =>
      f.sessions.edits ? own(f, slow(f, legs.filter((l) => l.sessions.edits).length > 1)) : NOT,
    ),
    row("Edit to alert", (f) =>
      f.sessions.alerts ? own(f, timing(f.sessions.alert, f.sessions.alerts)) : NOT,
    ),
    row("Broad edit to the whole result", (f) =>
      f.sessions.broadEdits
        ? own(
            f,
            `longest ${s(f.sessions.broad?.maxMs)}; ${f.sessions.broadEdits - (f.sessions.broad?.n ?? 0)} of ${f.sessions.broadEdits} never`,
          )
        : NOT,
    ),
    row("Coverage records lost, wt0 / wt1", (f) =>
      f.coverageUnsettled
        ? "not settled"
        : f.lostCoverage
          ? Object.values(f.lostCoverage).map(count).join(" / ")
          : NOT,
    ),
    row("Test files run at the start, wt0 / wt1", (f) =>
      f.reruns ? f.reruns.map((r) => count(r.runs)).join(" / ") : NOT,
    ),
  ];
}

/** The section's lines and its numbers by leg name; no lines when the run has no used cell. */
export function usedReport(dir, meta, errors) {
  const plans = meta.cells.filter((c) => c.used);
  if (!plans.length) return { lines: [], legs: null };
  const legs = {};
  const lines = [];
  for (const key of new Set(plans.map((c) => `${c.base}, run ${c.rep}`))) {
    const own = plans.filter((c) => `${c.base}, run ${c.rep}` === key);
    for (const c of own) legs[c.name] = legFacts(dir, c, errors[c.name]);
    lines.push("", `## Used store: ${key}`, "", ...table(own.map((c) => legs[c.name])), "");
    if (meta.only) lines.push(`Only the ${meta.only} leg ran, as asked. This is never a pass.`, "");
    if (own.some((c) => legs[c.name].errors.length))
      lines.push(
        "A failed leg did less or other work than a correct one. Its locks, edits and alerts say what happened in it; do not compare them with the other leg's.",
        "",
      );
    for (const c of own)
      for (const error of briefErrors(legs[c.name].errors)) lines.push(`- ${c.name}: ${error}`);
  }
  return { lines, legs };
}
