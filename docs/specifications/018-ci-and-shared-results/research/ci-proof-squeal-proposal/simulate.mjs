// Row 018-95 measurement: which main push CI runs `squeal ci proof` would have proven, as the
// proposed `proof` job picks its commits (see ../ci-proof-squeal-proposal.md, "Method").
// usage: [PROOF_IGNORE=<globs>] [PROOF_EXPORT=<file>] node simulate.mjs <runs.json> <git dir with the commits> <squeal.mjs> <cap> > out.json
// <runs.json>: `gh run list --workflow ci.yml --event push --json databaseId,headSha,headBranch,
// conclusion,status,createdAt,updatedAt,event`, both windows merged.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const [runsFile, gitDir, cli, depthArg] = process.argv.slice(2);
const CAP = Number(depthArg);
// Row 018-103: PROOF_IGNORE, comma-separated `--ignore` globs (default the proposal's
// `docs/**,!docs/**/probes/**`); PROOF_EXPORT, an export file every candidate is guarded with
// (`--export`), standing in for each candidate's own published export.
const IGNORE = (process.env.PROOF_IGNORE ?? "docs/**,!docs/**/probes/**").split(",");
const EXPORT = process.env.PROOF_EXPORT ?? "";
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

// main runs that ran in full; unused as candidates under the proposal (cand/** only)
const published = [];
const out = [];
for (const m of main) {
  const t = m.t;
  // option A: the newest 100 push runs created before t (what `gh run list --limit 100` returns
  // then), kept when on cand/**, passed and ended before t, and still its branch head at t
  // (a force-pushed-over commit cannot be fetched by sha); newest created first, at most CAP
  const recent = runs.filter((r) => r.t < t).sort((x, y) => y.t - x.t).slice(0, 100);
  const head = new Map();
  for (const c of cand) if (c.t < t) head.set(c.headBranch, c.headSha);
  const candHeads = [];
  for (const r of recent) {
    if (!r.headBranch.startsWith("cand/") || r.conclusion !== "success" || r.done >= t) continue;
    if (head.get(r.headBranch) !== r.headSha && r.headSha !== m.headSha) continue;
    if (candHeads.includes(r.headSha) || !has(r.headSha)) continue;
    candHeads.push(r.headSha);
    if (candHeads.length === CAP) break;
  }
  const against = candHeads;
  let report = null;
  if (against.length > 0 && has(m.headSha)) {
    const args = [cli, "ci", "proof", "--head", m.headSha, "--no-config-ignore"];
    for (const glob of IGNORE) args.push("--ignore", glob);
    if (EXPORT) args.push("--export", EXPORT);
    args.push("--json");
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
    guard: report?.guardCoverage ?? null,
    closestDiff: report?.diffCount ?? null,
    closestPaths: closest.slice(0, 5),
  });
  // a main run that ran (not proven) and passed publishes its ref
  if (!proven && m.conclusion === "success") published.push({ sha: m.headSha, at: m.done });
}
process.stdout.write(`${JSON.stringify(out, null, 1)}\n`);
