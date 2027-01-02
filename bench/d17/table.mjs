// The table of D17: `node table.mjs <results folder> <run.json>`. Exit 1 when the beta has a wrong result that
// stable has not, 2 when runs or cells are missing. A cell above the limit is marked and changes no exit code.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { jobsOf } from "./jobs.mjs";

/** 1.1, and 1.5 in a container (the human, 2026-12-27). */
export const limitOf = (lane) => (lane.startsWith("docker-") ? 1.5 : 1.1);
const median = (list) => {
  const s = [...list].sort((a, b) => a - b);
  const mid = s.length >> 1;
  return s.length % 2 ? s[mid] : (s[mid - 1] + s[mid]) / 2;
};
const ninth = (list) => [...list].sort((a, b) => a - b)[Math.ceil(list.length * 0.9) - 1];
const shown = (n) => (n >= 100 ? n.toFixed(0) : n >= 10 ? n.toFixed(1) : n.toFixed(2));
const times = (n) => (Number.isFinite(n) ? `${n.toFixed(2)}x` : "-");

/** A run's number for each cell: the median of its samples, and for a hook also its slowest tenth. */
export function numbers(record) {
  const out = {};
  for (const [name, samples] of Object.entries(record?.cells ?? {})) {
    const known = samples.filter((n) => n !== null);
    if (known.length === 0) continue;
    out[name] = median(known);
    if (known.length >= 30) out[`${name}, slowest tenth`] = ninth(known);
  }
  return out;
}

/**
 * One cell from its runs by pair. `noise` is the furthest that stable is from itself in a pair. Above the limit
 * counts only outside of it: by the ratio, or because every run of the beta is slower than every run of stable.
 */
export function judge(pairs, limit = 1.1) {
  const whole = pairs.filter((p) => p.stable > 0 && p.beta !== undefined);
  const controls = pairs.filter((p) => p.stable > 0 && p.control > 0);
  if (whole.length === 0) return { runs: 0, mark: "not measured" };
  const stable = median(whole.map((p) => p.stable));
  const beta = median(whole.map((p) => p.beta));
  const ratio = beta / stable;
  const each = whole.map((p) => p.beta / p.stable);
  const noise = controls.length
    ? Math.max(...controls.map((p) => Math.max(p.control / p.stable, p.stable / p.control)))
    : null;
  const old = pairs.flatMap((p) => [p.stable, p.control]).filter((n) => n !== undefined);
  const apart = whole.length > 1 && Math.min(...whole.map((p) => p.beta)) > Math.max(...old);
  let mark = "";
  if (ratio > limit) {
    if (noise === null) mark = "over, no control";
    else if (ratio > noise || apart) mark = "**ABOVE**";
    else mark = "over, but stable differs from itself as much";
  }
  const low = Math.min(...each);
  const high = Math.max(...each);
  return { runs: whole.length, stable, beta, ratio, low, high, noise, mark };
}

/** The waits without a name by runner, arm and edit: how many answers held the result, and when both came. */
export function unnamed(records, jobs) {
  const rows = [];
  for (const { lane, pairs } of jobs)
    for (const what of ["break", "fix"])
      for (const arm of ["stable", "control", "beta"]) {
        const all = [];
        for (let pair = 1; pair <= pairs; pair++)
          all.push(...(records.get(`${lane}-${arm}-${pair}`)?.answers ?? []));
        const mine = all.filter((a) => a.way === "no name" && a.what === what);
        if (mine.length === 0) continue;
        const timed = mine.filter((a) => a.recorded !== null);
        const of = (list) => (list.length ? median(list) / 1000 : null);
        rows.push({
          lane,
          what,
          arm,
          answers: mine.length,
          holds: mine.filter((a) => a.holds).length,
          before: timed.filter((a) => a.answered < a.recorded).length,
          answered: of(mine.map((a) => a.answered)),
          recorded: of(timed.map((a) => a.recorded)),
          says: mine.find((a) => !a.holds)?.says,
        });
      }
  return rows;
}

/** All rows, worst ratio first, and what is missing or wrong. `records` maps `lane-arm-pair` to a run's record. */
export function build(records, jobs) {
  const rows = [];
  const missing = [];
  const waits = unnamed(records, jobs);
  const wrong = { stable: [], beta: [], control: [] };
  const commits = [...new Set([...records.values()].map((r) => r.commit).filter(Boolean))];
  for (const { lane, pairs } of jobs) {
    const runs = [];
    for (let pair = 1; pair <= pairs; pair++) {
      const run = {};
      for (const arm of ["stable", "beta", "control"]) {
        const record = records.get(`${lane}-${arm}-${pair}`);
        if (!record?.finished)
          missing.push(`${lane}, ${arm}, run ${pair}${record ? " (ended early)" : ""}`);
        for (const text of record?.wrong ?? []) wrong[arm].push(`${lane}, run ${pair}: ${text}`);
        run[arm] = numbers(record);
      }
      runs.push(run);
    }
    const names = new Set(runs.flatMap((r) => Object.values(r).flatMap((n) => Object.keys(n))));
    for (const cell of names) {
      const row = judge(
        runs.map((r) => ({ stable: r.stable[cell], beta: r.beta[cell], control: r.control[cell] })),
        limitOf(lane),
      );
      const early = /^(break|fix) until its result, wait for no name$/.exec(cell)
        ? waits.filter((w) => w.lane === lane && cell.startsWith(w.what) && w.holds < w.answers)
        : [];
      if (early.length > 0) {
        const arms = [...new Set(early.map((w) => w.arm))].join(" and ");
        row.mark = `not comparable: ${arms} can answer before the result`;
      } else if (row.runs < pairs) missing.push(`${lane}, ${cell}: ${row.runs} of ${pairs} pairs`);
      rows.push({ lane, cell, pairs, ...row });
    }
  }
  rows.sort(
    (a, b) => (b.ratio ?? Number.POSITIVE_INFINITY) - (a.ratio ?? Number.POSITIVE_INFINITY),
  );
  return { rows, missing, wrong, waits, commits };
}

function line(r) {
  if (r.runs === 0) return `| ${r.lane} | ${r.cell} | - | - | - | - | - | - | ${r.mark} |`;
  const few = r.runs === 1 ? "one run" : r.runs < 3 ? `${r.runs} pairs` : "";
  const sign = r.beta >= r.stable ? "+" : "-";
  return `| ${[
    r.lane,
    r.cell,
    shown(r.stable),
    shown(r.beta),
    `${sign}${shown(Math.abs(r.beta - r.stable))}`,
    times(r.ratio),
    `${times(r.low)} to ${times(r.high)}`,
    r.noise === null ? "-" : times(r.noise),
    [r.mark, few].filter(Boolean).join("; "),
  ].join(" | ")} |`;
}

const WAITS_HEAD = [
  "",
  "**`status --wait` without a name: does the answer hold the result of the edited file?** Seconds after the edit, medians. Stored is when Squeal wrote that test's result.",
  "",
  "| Runner | Edit | Version | Answers with the result | Answered before it was stored | Answer | Stored | One answer without it |",
  "| --- | --- | --- | ---: | ---: | ---: | ---: | --- |",
];

export function render({ rows, missing, wrong, waits = [], commits = [] }, run) {
  const list = (title, items) =>
    items.length ? ["", `**${title}**`, "", ...items.map((i) => `- ${i}`)] : [];
  const above = rows.filter((r) => r.mark === "**ABOVE**").length;
  const unsure = rows.filter((r) => r.mark?.startsWith("over")).length;
  return [
    `# ${run.beta} beside ${run.stable}`,
    "",
    `${rows.length} cells: ${above} above 1.1 times stable (containers 1.5), ${unsure} over it without proof. Wrong results: beta ${wrong.beta.length}, stable ${wrong.stable.length + wrong.control.length}.${missing.length ? ` INCOMPLETE: ${missing.length} runs or cells are missing.` : ""}`,
    ...list("Wrong, missing or untold in the beta", wrong.beta),
    ...list("The same in stable", [...wrong.stable, ...wrong.control]),
    "",
    ...(commits.length
      ? [
          `\`used\` is Squeal's own repository at ${commits.join(" and ")}, with its CI results.`,
          "",
        ]
      : []),
    "Seconds where the cell names no other unit. The last but one column is how far stable is from itself in a pair.",
    "",
    "| Runner | Cell | Stable | Beta | Difference | Ratio | In the pairs | Stable against stable | |",
    "| --- | --- | ---: | ---: | ---: | ---: | --- | ---: | --- |",
    ...rows.map(line),
    ...(waits.length ? WAITS_HEAD : []),
    ...waits.map(
      (w) =>
        `| ${w.lane} | ${w.what} | ${w.arm} | ${w.holds} of ${w.answers} | ${w.before} | ${shown(w.answered)} | ${w.recorded === null ? "-" : shown(w.recorded)} | ${(w.says ?? "").replaceAll("|", "/").slice(0, 160)} |`,
    ),
    ...list("Not there", missing),
    "",
  ].join("\n");
}

function read(dir) {
  const records = new Map();
  for (const path of readdirSync(dir, { recursive: true })) {
    const name = /([^/]+)\.json$/.exec(path)?.[1];
    if (name) records.set(name, JSON.parse(readFileSync(join(dir, path), "utf8")));
  }
  return records;
}

if (process.argv[1] === import.meta.filename) {
  const run = JSON.parse(readFileSync(process.argv[3], "utf8"));
  const table = build(read(process.argv[2]), jobsOf(run));
  console.log(render(table, run));
  const worse = table.wrong.beta.length > table.wrong.stable.length;
  process.exitCode = worse ? 1 : table.missing.length ? 2 : 0;
}
