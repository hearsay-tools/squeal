// What one scene says: `node rows.mjs <results folder> <run.json> <rows.json>` prints it and writes every raw row.
// Exit 3, "SAYS NOTHING", when the run could not have shown a difference. It is never green then.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { armsOf } from "./jobs.mjs";

const LEAST_GB = 3;
const HIGH_STEAL = 5;
const count = (list) => {
  const out = {};
  for (const name of list) out[name] = (out[name] ?? 0) + 1;
  return out;
};
const short = (text) => String(text).replace(/\s+/g, " ").replaceAll("|", "/").slice(0, 300);

/** Why these records prove nothing. Empty: they may be read. `records` are the files of scene.mjs. */
export function faults(records, arms, pairs) {
  const out = [];
  const first = count((records.find((r) => r.finished)?.rows ?? []).map((r) => r.name));
  for (let pair = 1; pair <= pairs; pair++)
    for (const { arm, tag } of arms) {
      const r = records.find((x) => x.arm === arm && x.pair === pair);
      const say = (text) => out.push(`${arm}, run ${pair}: ${text}`);
      if (!r) {
        say("no record");
        continue;
      }
      if (!r.finished) say(`ended early: ${short(r.error ?? "no reason given")}`);
      if (r.rows.length === 0) say("no rows: nothing was compared");
      const own = count(r.rows.map((x) => x.name));
      for (const name of new Set([...Object.keys(first), ...Object.keys(own)]))
        if (own[name] !== first[name])
          say(
            `"${name}" has ${own[name] ?? 0} rows, in the first finished run ${first[name] ?? 0}`,
          );
      if (r.planted.length === 0)
        say("no fault was planted, so nobody knows whether it would be seen");
      for (const p of r.planted) if (!p.seen) say(`not seen: ${p.what} (${short(p.more)})`);
      if (r.version?.tag !== tag)
        say(`measured ${r.version?.tag ?? "an unknown version"}, not ${tag}`);
      for (const fault of r.version?.faults ?? []) say(fault);
      if (!/^v\d/.test(r.peer ?? "")) say(`SQUEAL_PEER_NODE is no Node (${r.peer})`);
      if (!(r.least >= LEAST_GB)) say(`the disk had only ${r.least?.toFixed(1)} GB left`);
    }
  const names = new Set(records.flatMap((r) => r.rows.map((x) => x.name)));
  for (const name of names)
    if (records.every((r) => r.rows.filter((x) => x.name === name).every((x) => x.value === null)))
      out.push(`"${name}" never came in any version: the scene does not reach it`);
  return [...new Set(out)];
}

const shown = (row) => {
  const value =
    row.value === null
      ? "never"
      : row.value === true
        ? "yes"
        : row.value === false
          ? "no"
          : row.value;
  return `${value}${row.steal >= HIGH_STEAL ? ` (steal ${row.steal}%)` : ""}`;
};

/** One line for each name, with every value of each version in the order of the runs. */
export function render(records, arms, why) {
  const rows = records.flatMap((r) => r.rows);
  const of = (arm, name) => rows.filter((r) => r.arm === arm && r.name === name).map(shown);
  const machines = [...new Set(rows.map((r) => r.machine))].join("; ");
  const steal = rows.map((r) => r.steal).sort((a, b) => a - b);
  const heard = records
    .filter((r) => r.pair === 1)
    .flatMap((r) => [
      "",
      `**What the agent read, ${r.arm}, run 1** (seconds)`,
      "",
      ...r.messages.map((m) => `- ${(m.at / 1000).toFixed(1)} ${m.step}: ${short(m.text)}`),
      ...r.notes.map((n) => `- note: ${short(n)}`),
    ]);
  return [
    `# ${records[0]?.scene ?? "scene"}: ${arms.map((a) => `${a.arm} ${a.tag}`).join(", ")}`,
    "",
    why.length
      ? "**SAYS NOTHING.** Do not read the numbers before this is repaired:"
      : "Every version has the same rows, saw the planted faults and was the one that answered.",
    "",
    ...why.map((w) => `- ${w}`),
    "",
    `Machine: ${machines || "-"}. Steal: ${steal.length ? `${steal[steal.length >> 1]}% in the middle, ${steal.at(-1)}% at most` : "-"}. In the order of the runs, seconds where the name says nothing else.`,
    "",
    `| | ${arms.map((a) => a.arm).join(" | ")} |`,
    `| --- |${arms.map(() => " --- |").join("")}`,
    ...[...new Set(rows.map((r) => r.name))].map(
      (name) => `| ${name} | ${arms.map((a) => of(a.arm, name).join(", ") || "-").join(" | ")} |`,
    ),
    ...heard,
    "",
  ].join("\n");
}

if (process.argv[1] === import.meta.filename) {
  const [dir, config, out] = process.argv.slice(2);
  const run = JSON.parse(readFileSync(config, "utf8"));
  const records = readdirSync(dir, { recursive: true })
    .filter((path) => path.endsWith(".json"))
    .map((path) => JSON.parse(readFileSync(join(dir, path), "utf8")))
    .sort((a, b) => a.pair - b.pair);
  const why = faults(records, armsOf(run), run.pairs);
  writeFileSync(
    out,
    `${JSON.stringify(
      records.flatMap((r) => r.rows),
      null,
      1,
    )}\n`,
  );
  console.log(render(records, armsOf(run), why));
  process.exitCode = why.length ? 3 : 0;
}
