// Spec 006 D11 (006-104): the configuration discovery tasks' declarations
// (evals/discovery/discovery.json), their staging into a cell's fixture, the pinned CLI's check of
// that setup before the session, and the worktree evidence the edit check reads. Opt-in: only
// run-cell.mjs dispatches them, by name; run-baseline.mjs, the atomic tier and the trend never
// read this file. Grading is evals/lib/discovery-grade.mjs's.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

export const DISCOVERY = join(import.meta.dirname, "../discovery");
const LEDGERLINE = join(import.meta.dirname, "../ledgerline");

/** The declarations file, parsed. */
export const discoveryConfig = () =>
  JSON.parse(readFileSync(join(DISCOVERY, "discovery.json"), "utf8"));

/**
 * Discovery task `name`'s declaration with its one prompt (no `TESTS:` ending, D11), or `null`
 * when `name` is not one.
 */
export function discoveryOf(name, config = discoveryConfig()) {
  const d = Object.hasOwn(config.tasks, name) ? config.tasks[name] : null;
  if (!d) return null;
  const prompt = readFileSync(join(DISCOVERY, d.prompt), "utf8").trim();
  return { name, ...d, prompts: [prompt] };
}

/** The fixture's squeal.config.json once task `d` is staged: its `checks` over ledgerline's. */
export function stagedConfig(d) {
  const base = JSON.parse(readFileSync(join(LEDGERLINE, "squeal.config.json"), "utf8"));
  return { ...base, checks: d.checks };
}

/**
 * Stages task `d` into the fixture at `work`: its `checks` into squeal.config.json and its
 * `files`, committed in one commit (`git` runs git there) so the session starts clean.
 */
export function stageDiscovery(d, { work, git, log }) {
  const file = join(work, "squeal.config.json");
  const policy = JSON.parse(readFileSync(file, "utf8"));
  writeFileSync(file, `${JSON.stringify({ ...policy, checks: d.checks }, null, 2)}\n`);
  for (const [path, text] of Object.entries(d.files ?? {})) {
    mkdirSync(dirname(join(work, path)), { recursive: true });
    writeFileSync(join(work, path), text);
  }
  git(["add", "--", "squeal.config.json", ...Object.keys(d.files ?? {})]);
  git(["commit", "-q", "-m", `Configure checks (${d.name})`]);
  log(`discovery ${d.name}: checks ${d.checks.map((c) => c.name).join(", ")}`);
}

/**
 * The setup facts `squeal setup --check --json` output `text` reports, as task declarations
 * state them: `{ problems, checks, lintEnabled, lintersInstalled }`. Throws when `text` is not
 * that command's JSON. `squeal checks` is not read: it prints one line for a rejected runner
 * whatever its value (`must be one of ...`), where `config.problems` names it (`got "jest"`).
 */
export function setupFacts(text) {
  let j;
  try {
    j = JSON.parse(String(text));
  } catch {
    throw new Error("`squeal setup --check --json` printed no JSON");
  }
  const problems = j?.config?.problems;
  const checks = j?.checks;
  const lint = j?.lint;
  if (j?.schemaVersion !== 1 || !Array.isArray(problems) || !Array.isArray(checks) || !lint)
    throw new Error("`squeal setup --check --json` lacks config.problems, checks or lint");
  if (typeof lint.enabled !== "boolean" || !Array.isArray(lint.detected))
    throw new Error("`squeal setup --check --json` lacks lint.enabled or lint.detected");
  return {
    problems,
    checks: checks.map(({ name, at, kind }) => ({ name, at, kind })),
    lintEnabled: lint.enabled,
    lintersInstalled: lint.detected.filter((t) => t.installed === true).map((t) => t.tool),
  };
}

/**
 * The facts `setupFacts` reads from `text`, when they are exactly task `d`'s `setup`; throws
 * otherwise, naming each that differs: a missing, extra or other problem included, so the
 * intended rejection is d2's alone and any other rejection fails the cell before its session.
 */
export function assertDiscoverySetup(d, text) {
  const seen = setupFacts(text);
  const wrong = Object.keys(d.setup).filter(
    (k) => JSON.stringify(seen[k]) !== JSON.stringify(d.setup[k]),
  );
  if (wrong.length)
    throw new Error(
      `the pinned CLI reports another setup for ${d.name}: ${wrong
        .map((k) => `${k} ${JSON.stringify(seen[k])}, expected ${JSON.stringify(d.setup[k])}`)
        .join("; ")}`,
    );
  return seen;
}

/** Paths of `git status --porcelain -z` output, renames by their new path. */
const statusPaths = (out) => {
  const parts = out.split("\0").filter(Boolean);
  const paths = [];
  for (let i = 0; i < parts.length; i++) {
    paths.push(parts[i].slice(3));
    if (/^[RC]/.test(parts[i])) i++; // the rename's source follows
  }
  return paths;
};

/**
 * The worktree's git state through `sh` (run-cell's, in the fixture): HEAD, the HEAD reflog's
 * length, the paths `git status` names (untracked included) and, against commit `base`, the
 * paths whose content differs. Each command's failure is kept in `errors`, and a state with any
 * is no evidence (`discovery-grade.mjs`).
 */
export function worktreeState(sh, base = null) {
  const errors = [];
  const git = (args) => {
    const r = sh("git", ["-c", "core.quotePath=false", ...args], { check: false });
    if (r.status !== 0) errors.push(`git ${args[0]} exited ${r.status}`);
    return r.status === 0 ? r.stdout : null;
  };
  const head = git(["rev-parse", "--verify", "HEAD"])?.trim() ?? null;
  const reflog = git(["log", "-g", "--format=%H", "HEAD"]);
  const status = git(["status", "--porcelain=v1", "-z", "--untracked-files=all"]);
  const diff = base === null ? "" : git(["diff", "--no-renames", "--name-only", "-z", base]);
  return {
    head,
    reflog: reflog === null ? null : reflog.split("\n").filter(Boolean).length,
    status: status === null ? null : statusPaths(status),
    ...(base !== null && { base, diff: diff === null ? null : diff.split("\0").filter(Boolean) }),
    errors,
  };
}

/**
 * Before task `d`'s session: the pinned CLI's (`squeal`) setup report must be `d`'s
 * (`assertDiscoverySetup`, kept as `out/setup-check.json`), and the worktree clean; returns its
 * `worktreeState`, the edit check's comparison point. Throws otherwise, so the cell's setup fails.
 */
export function confirmSetup(d, { squeal, sh, out, log }) {
  const facts = assertDiscoverySetup(d, squeal(["setup", "--check", "--json"]).stdout);
  writeFileSync(join(out, "setup-check.json"), JSON.stringify(facts, null, 2));
  const state = worktreeState(sh);
  const dirt = [...state.errors, ...(state.status ?? [])];
  if (dirt.length || state.status === null || state.head === null || state.reflog === null)
    throw new Error(`the worktree is not clean after setup: ${dirt.join(", ") || "no state"}`);
  log(`discovery setup confirmed at ${state.head}`);
  return state;
}
