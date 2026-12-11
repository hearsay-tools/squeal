// Row 018-95 measurement, first design: candidates are passing cand/** runs within 24 h (their
// refs/squeal ref's life) and main runs that ran in full on the first-parent line, uncapped.
// usage: node simulate-refs.mjs <runs.json> <git dir> <squeal.mjs> <first-parent depth> > out.json
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const [runsFile, gitDir, cli, depthArg] = process.argv.slice(2);
const depth = Number(depthArg);
const runs = JSON.parse(readFileSync(runsFile, "utf8"))
  .filter((r) => r.status === "completed")
  .map((r) => ({ ...r, t: Date.parse(r.createdAt), done: Date.parse(r.updatedAt) }));
const main = runs.filter((r) => r.headBranch === "main").sort((a, b) => a.t - b.t);
const cand = runs.filter((r) => r.headBranch.startsWith("cand/")).sort((a, b) => a.t - b.t);
const DAY = 24 * 3600 * 1000;
const git = (args) => execFileSync("git", args, { cwd: gitDir, encoding: "utf8" });
const has = (sha) => {
  try {
    git(["cat-file", "-e", `${sha}^{commit}`]);
    return true;
  } catch {
    return false;
  }
};

const published = []; // { sha, at } simulated refs/squeal of main full runs
const out = [];
for (const m of main) {
  const t = m.t;
  // cand/** heads at t: the latest push per branch created before t; a ref only if it passed and ended before t
  const latest = new Map();
  for (const c of cand) if (c.t < t) latest.set(c.headBranch, c);
  const candHeads = [...latest.values()]
    .filter((c) => c.conclusion === "success" && c.done < t && t - c.done < DAY)
    .map((c) => c.headSha);
  // any passed cand run on this exact sha (a fast-forward landing)
  const self =
    cand.some((c) => c.headSha === m.headSha && c.conclusion === "success" && c.done < t) ||
    published.some((p) => p.sha === m.headSha);
  let line = [];
  if (has(m.headSha)) {
    line = git(["rev-list", "--first-parent", `--max-count=${depth}`, `${m.headSha}^`])
      .trim()
      .split("\n");
  }
  const pubSet = new Set(published.map((p) => p.sha));
  const mainAnc = line.filter((s) => pubSet.has(s));
  const against = [...new Set([...(self ? [m.headSha] : []), ...candHeads, ...mainAnc])];
  let report = null;
  if (against.length > 0 && has(m.headSha)) {
    const args = [cli, "ci", "proof", "--head", m.headSha, "--no-config-ignore"];
    args.push("--ignore", "docs/**", "--ignore", "!docs/**/probes/**", "--json");
    for (const a of against) args.push("--against", a);
    report = JSON.parse(
      execFileSync("node", args, { cwd: gitDir, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }),
    );
  }
  const proven = report?.proven === true;
  const matched = report?.matchedCommit ?? null;
  const kind = !proven
    ? null
    : matched === m.headSha
      ? "same-commit"
      : candHeads.includes(matched)
        ? "candidate"
        : "main";
  const unavailable = report?.candidates.filter((c) => c.status === "unavailable").length ?? 0;
  const matchedIndex = proven ? against.indexOf(matched) : null;
  // the guard: board paths that kept a docs-only difference from being proven
  const closest = report && !proven ? report.treeDiffPaths : [];
  const onlyGuarded =
    !proven && report !== null && report.diffCount > 0 && closest.every((p) => p.startsWith("docs/"));
  out.push({
    id: m.databaseId,
    sha: m.headSha,
    createdAt: m.createdAt,
    conclusion: m.conclusion,
    against: against.length,
    unavailable,
    proven,
    kind,
    matchedIndex,
    boardOnly: onlyGuarded,
    closestDiff: report?.diffCount ?? null,
    closestPaths: closest.slice(0, 5),
  });
  // a main run that ran (not proven) and passed publishes its ref
  if (!proven && m.conclusion === "success") published.push({ sha: m.headSha, at: m.done });
}
process.stdout.write(`${JSON.stringify(out, null, 1)}\n`);
