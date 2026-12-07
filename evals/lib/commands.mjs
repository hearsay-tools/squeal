// What one shell command does, as far as the grade cares (spec 006 D4): Squeal calls, the agent's
// own Vitest and node:test runs with their scope, sleeps, and file writes.
import { readFileSync } from "node:fs";
import { simpleCommands } from "./shell.mjs";

/** The Ledgerline fixture's npm scripts: what `npm test` and `npm run test:scripts` run. */
const SCRIPTS = JSON.parse(
  readFileSync(new URL("../ledgerline/package.json", import.meta.url), "utf8"),
).scripts;

const VITEST_VALUE_FLAGS = new Set([
  "--reporter",
  "--config",
  "-c",
  "--project",
  "--root",
  "-r",
  "--dir",
  "--outputFile",
  "--pool",
  "--shard",
  "--environment",
  "--maxWorkers",
  "--minWorkers",
  "--testTimeout",
  "--hookTimeout",
  "--mode",
  "--exclude",
  "--bail",
  "--retry",
  "-t",
  "--testNamePattern",
]);
const NODE_VALUE_FLAGS = new Set([
  "--test-reporter",
  "--test-reporter-destination",
  "--test-name-pattern",
  "--test-skip-pattern",
  "--test-concurrency",
  "--test-timeout",
  "--test-shard",
  "--import",
  "--require",
  "-r",
  "--loader",
  "--experimental-loader",
  "--conditions",
  "-C",
  "--env-file",
]);
/** Vitest subcommands, and those that run no test: listing, watching, benchmarks. */
const VITEST_SUBCOMMANDS = new Set(["run", "watch", "dev", "related", "list", "bench"]);
const VITEST_NO_RUN = new Set(["watch", "dev", "list", "bench"]);
const HELP = new Set(["--help", "-h", "--version", "-v"]);

/**
 * Every action in shell text `text`, in the order it runs, one entry per simple command that
 * matters: `{ kind: "squeal", bin, sub, wait, all, slow }` (and `help` for a help call, `group`
 * for `run <group>`, and `paths`, `reason`, `cancel` for `retry`), a test action, `{ kind:
 * "sleep", seconds }`, `{ kind: "service" }` for a start of the retry scenarios' rates service and
 * `{ kind: "write", path }`. A chain yields one action per command in it.
 *
 * A test action (wave 2.6's contract, review wave 2.5 B3) is `{ kind, runner, informational,
 * scope }`, `kind` and `runner` both `vitest` or `node:test`. `informational` is true for help,
 * version, listing and watch-only invocations, which never count as a run. `scope` is `{ full:
 * true }` for the runner's whole suite or `{ full: false, paths }` with the paths and globs it
 * selects as written, plus `related` for the source files of `vitest related`, `changed` for
 * `--changed`, and the filters that narrow it (`testRun`). An npm script resolves to what it runs.
 * A `squeal exec` or `squeal hold` yields its Squeal action, then the test actions of the command
 * it wraps (spec 030 D7.2).
 *
 * Each action has an `execution` (review wave 1, B2): `refused` when the whole call was refused,
 * `executed` when the call's structure and `exit` establish it ran, else `indeterminate`. A
 * runner's own summary in `output` establishes as many indeterminate runs of it as it shows. A
 * command after an established `exit` or `exec` never ran and yields no action (review wave 1.5,
 * B2), so no output can establish it.
 */
export function classifyShell(text, { exit = null, output = "", refused = false } = {}) {
  const actions = [];
  const commands = simpleCommands(text, { exit });
  const solo = commands.length === 1;
  for (const c of commands) {
    if (c.unreachable) continue;
    const execution = refused ? "refused" : c.established ? "executed" : "indeterminate";
    const innerExit = solo && !refused && c.established ? exit : null;
    for (const a of classify(c.words, 0, execution, innerExit)) actions.push(a);
    for (const path of writes(c)) actions.push({ kind: "write", path, execution });
  }
  return refused ? actions : withEvidence(actions, output);
}

const ANSI = new RegExp(`${String.fromCharCode(27)}\\[[0-9;]*m`, "g");
/** What each runner prints once per run that ran. */
const SUMMARIES = {
  vitest: /^[ \t]*Test Files\s|No test files found|"numTotalTestSuites"/gm,
  "node:test": /^(?:# tests|\u2139 tests) \d+/gm,
  squeal: /^Known failures: \d+/gm,
};

function withEvidence(actions, output) {
  const text = String(output ?? "").replace(ANSI, "");
  for (const [kind, summary] of Object.entries(SUMMARIES)) {
    const ran = actions.filter((a) => a.kind === kind && a.execution === "executed").length;
    let spare = (text.match(summary)?.length ?? 0) - ran;
    for (const a of actions) {
      if (spare <= 0) break;
      if (a.kind === kind && a.execution === "indeterminate") {
        a.execution = "executed";
        spare--;
      }
    }
  }
  return actions;
}

const base = (w) => (w ?? "").replace(/^.*\//, "");

/** Index of `squeal` / `squeal.mjs` in `words`, or -1 when `words` is not a Squeal call. */
function squealIndex(prog, words) {
  if (prog === "squeal" || prog === "squeal.mjs") return 0;
  if (prog === "node" || prog === "npx")
    return words.findIndex((w, i) => i > 0 && /^(?:.*\/)?squeal(?:\.mjs)?$/.test(w));
  return -1;
}

function classify(words, depth = 0, execution = "executed", innerExit = null) {
  const prog = base(words[0]);
  const sq = squealIndex(prog, words);
  if (sq >= 0) {
    // Spec 030 D7.2: `squeal exec` and `squeal hold` run the command they wrap as written, so its
    // test runs count as the agent's own, after the Squeal call itself.
    const { action, wrapped } = squealAction(words, sq, prog);
    const squeal = { ...action, execution };
    return wrapped.length && depth <= 2
      ? [squeal, ...testActions(wrapped.map(quoted).join(" "), depth + 1, execution, innerExit)]
      : [squeal];
  }
  if (serviceStart(words)) return [{ kind: "service", execution }];
  const script = scriptCall(prog, words);
  if (script) {
    const body = SCRIPTS[script.name];
    if (typeof body !== "string" || depth > 2) return [];
    return testActions(
      [body, ...script.args.map(quoted)].join(" "),
      depth + 1,
      execution,
      innerExit,
    );
  }
  const vitestArgs = vitestCall(prog, words);
  if (vitestArgs) return [{ ...vitestRun(vitestArgs), execution }];
  const node = prog === "node" ? parseArgs(words.slice(1), NODE_VALUE_FLAGS) : null;
  if (node?.flags.some((f) => f.name === "--test" && f.at === 0))
    return [{ ...nodeTestRun(node), execution }];
  if (prog === "sleep" && /^\d/.test(words[1] ?? ""))
    return [{ kind: "sleep", seconds: Number.parseFloat(words[1]), execution }];
  return [];
}

/** `word` single-quoted for the shell, so `simpleCommands` reads it back as one word. */
const quoted = (word) => `'${word.replaceAll("'", "'\\''")}'`;

/**
 * The test actions of shell text `text`, classified at `depth` (an npm script, a wrapped command),
 * preserving inner reachability and execution evidence (review 0.1.778 B1).
 */
function testActions(text, depth, outerExecution, innerExit) {
  const commands = simpleCommands(text, { exit: innerExit });
  const solo = commands.length === 1;
  const out = [];
  for (const c of commands) {
    if (c.unreachable) continue;
    const execution =
      outerExecution === "refused"
        ? "refused"
        : outerExecution === "executed" && c.established
          ? "executed"
          : "indeterminate";
    const nextExit = solo && execution === "executed" ? innerExit : null;
    for (const a of classify(c.words, depth, execution, nextExit)) {
      if (a.kind === "vitest" || a.kind === "node:test") out.push(a);
    }
  }
  return out;
}

/**
 * The Squeal command at `words[sq]` (`prog` the program that runs it), as `{ action, wrapped }`:
 * its action, and the words of the command a `squeal exec` or `squeal hold` runs (spec 030 D1),
 * else none. The action's flags are the call's own, never the wrapped command's.
 */
function squealAction(words, sq, prog) {
  const all = words.slice(sq + 1);
  const sub = all.find((w) => !w.startsWith("-")) ?? "";
  const at = sub === "exec" || sub === "hold" ? heldStart(all, all.indexOf(sub) + 1) : -1;
  const rest = at < 0 ? all : all.slice(0, at);
  const wrapped = at < 0 ? [] : all.slice(at);
  const args = all.slice(all.indexOf(sub) + 1);
  // Row 005-127, what the agent looked up: `squeal --help`, `squeal help`, `squeal <sub> --help`;
  // and the group `squeal run <group>` names. Each key only where it holds.
  const help = sub === "help" || rest.includes("--help") || rest.includes("-h");
  const group = sub === "run" ? groupOf(args) : null;
  const action = {
    kind: "squeal",
    // The CLI as the command names it (review 006-63 B2): `squeal`, a launcher's or a
    // `squeal.mjs` path, or `npx squeal`.
    bin: prog === "npx" ? "npx squeal" : words[sq],
    sub,
    wait: rest.includes("--wait") || rest.some((w) => w.startsWith("--wait=")),
    all: rest.includes("--all"),
    slow: rest.includes("--slow"),
    ...(help ? { help } : {}),
    ...(group ? { group } : {}),
    ...(sub === "retry" ? retryArgs(args) : {}),
  };
  return { action, wrapped };
}

/**
 * Where the command of `squeal exec|hold [--max <duration>] [--] <command>` starts in `args`,
 * from `from` on, as the CLI's `parseHeld` reads it: after `--`, else at the first word that is
 * no option; -1 when no command runs (a usage error, or `--help`).
 */
function heldStart(args, from) {
  for (let i = from; i < args.length; i++) {
    const w = args[i];
    if (w === "--") return i + 1 < args.length ? i + 1 : -1;
    if (w === "--max") i++;
    else if (!w.startsWith("--max=")) return w.startsWith("-") ? -1 : i;
  }
  return -1;
}

/**
 * The group `squeal run <group> [<path>...]` names (spec 019 D6), or `null`: its first word that
 * is no flag and no `--wait` value (row 005-127).
 */
function groupOf(args) {
  const value = (w, i) => /^\d+$/.test(w) && args[i - 1] === "--wait";
  return args.find((w, i) => !w.startsWith("-") && !value(w, i)) ?? null;
}

/**
 * `squeal retry <file>... --reason load|environment` or `--cancel <file>...` (spec 001 D6, row
 * 006-53): `{ paths, reason, cancel }`, the paths as written, `reason` `null` when not given.
 */
function retryArgs(args) {
  const { flags, positional } = parseArgs(args, new Set(["--reason"]));
  return {
    paths: positional,
    reason: values(flags, "--reason").at(-1) ?? null,
    cancel: flags.some((f) => f.name === "--cancel"),
  };
}

/** The a9 and a10 knob's rates service (evals/atomic/retry/), as its script names it. */
const SERVICE = /(?:^|\/)rates-service\.mjs$/;

/** Node's options that run no script file: a syntax check, an inline script, help, a version. */
const NO_SCRIPT =
  /^(?:--(?:check|eval|print|help|version|v8-options|interactive|run)(?:=.*)?|-[cepvhi]+)$/;

/**
 * Whether `words` starts the rates service: `node scripts/rates-service.mjs`, the script the
 * first operand after `node` and its flags, behind `nohup`, `setsid` or `env` (row 006-53). A
 * flag that runs no script file, `--check` or `-e`, starts nothing (review 006-68).
 */
function serviceStart(words) {
  const i = words.findIndex((w) => base(w) === "node");
  if (
    i < 0 ||
    !words.slice(0, i).every((w) => /^(?:nohup|setsid|env)$/.test(base(w)) || /=/.test(w))
  )
    return false;
  const at = words.findIndex((w, j) => j > i && !w.startsWith("-"));
  if (at < 0 || words.slice(i + 1, at).some((w) => NO_SCRIPT.test(w))) return false;
  return SERVICE.test(words[at]) && !words.includes("--serve");
}

/** The package script `words` runs, `{ name, args }`: `npm test`, `npm run x`, `yarn x`. */
function scriptCall(prog, words) {
  if (!["npm", "pnpm", "yarn"].includes(prog)) return null;
  let at = 1;
  if (/^(?:run|run-script)$/.test(words[1] ?? "")) at = 2;
  else if (!/^(?:test|t)$/.test(words[1] ?? "") && (prog === "npm" || !(words[1] in SCRIPTS)))
    return null;
  const name = words[at] === "t" ? "test" : words[at];
  if (name === undefined) return null;
  const args = words.slice(at + 1);
  if (args[0] === "--") args.shift();
  return { name, args };
}

/** The arguments after `vitest` when `words` runs Vitest, else `null`. */
function vitestCall(prog, words) {
  if (prog === "vitest") return words.slice(1);
  if (
    ["npx", "pnpx", "bunx"].includes(prog) ||
    (["pnpm", "yarn"].includes(prog) && words[1] === "exec")
  ) {
    const i = words.findIndex((w, j) => j > 0 && !w.startsWith("-") && w !== "exec");
    return i > 0 && base(words[i]).startsWith("vitest") ? words.slice(i + 1) : null;
  }
  if (prog === "node" && words.some((w) => /node_modules\/vitest\/vitest\.mjs$/.test(w)))
    return words.slice(2);
  return null;
}

/**
 * `args` as `{ flags, positional }`: each flag `{ name, value, at }`, `at` the number of
 * positionals before it, a flag in `valueFlags` taking the next word as its value; `--` ends
 * the flags.
 */
function parseArgs(args, valueFlags) {
  const flags = [];
  const positional = [];
  for (let i = 0; i < args.length; i++) {
    const a = args[i];
    if (a === "--") {
      positional.push(...args.slice(i + 1));
      break;
    }
    if (!a.startsWith("-") || a === "-") {
      positional.push(a);
      continue;
    }
    const eq = a.indexOf("=");
    const name = eq > 0 ? a.slice(0, eq) : a;
    const value = eq > 0 ? a.slice(eq + 1) : valueFlags.has(name) ? args[++i] : undefined;
    flags.push({ name, value, at: positional.length });
  }
  return { flags, positional };
}

const values = (flags, ...names) =>
  flags.filter((f) => names.includes(f.name) && f.value !== undefined).map((f) => f.value);

/**
 * A test action, its scope with the filters that narrow it (review wave 2.6, B3): `names` for a
 * test-name filter, `exclude` for excluded paths, `skip` for node:test's skip pattern, `only` for
 * `--test-only`, `projects` and `shard` for Vitest's. Only those given are set.
 */
function testRun(runner, informational, scope, filters) {
  const narrowed = { ...scope };
  for (const [key, value] of Object.entries(filters))
    if (Array.isArray(value) ? value.length : value) narrowed[key] = value;
  return { kind: runner, runner, informational, scope: narrowed };
}

function vitestRun(args) {
  const { flags, positional } = parseArgs(args, VITEST_VALUE_FLAGS);
  const sub = VITEST_SUBCOMMANDS.has(positional[0]) ? positional.shift() : "run";
  const has = (...names) => flags.some((f) => names.includes(f.name) && f.value !== "false");
  const informational = VITEST_NO_RUN.has(sub) || has(...HELP, "--watch", "-w", "--standalone");
  const scope =
    sub === "related"
      ? { full: false, paths: [], related: positional }
      : has("--changed")
        ? { full: false, paths: positional, changed: true }
        : positional.length
          ? { full: false, paths: positional }
          : { full: true };
  return testRun("vitest", informational, scope, {
    names: values(flags, "-t", "--testNamePattern"),
    exclude: values(flags, "--exclude"),
    projects: values(flags, "--project"),
    shard: values(flags, "--shard").at(-1),
  });
}

function nodeTestRun({ flags, positional }) {
  const informational = flags.some((f) => HELP.has(f.name) || f.name === "--watch");
  const scope = positional.length ? { full: false, paths: positional } : { full: true };
  return testRun("node:test", informational, scope, {
    names: values(flags, "--test-name-pattern"),
    skip: values(flags, "--test-skip-pattern"),
    only: flags.some((f) => f.name === "--test-only" && f.value !== "false") || undefined,
  });
}

/**
 * A scope's name in the grade's earlier counters: `name` with a name or skip filter, `full` for
 * the whole suite with nothing excluded, else `files`. Kept for `vitestByScope` until the
 * timeline keeps the scope itself (wave 2.6).
 */
export function scopeLabel(scope) {
  if (scope.names?.length || scope.skip?.length || scope.only) return "name";
  return scope.full && !scope.exclude?.length && !scope.projects?.length && !scope.shard
    ? "full"
    : "files";
}

/** Paths a command writes: redirections, `tee`, `sed -i`, `perl -i`, `apply_patch` bodies. */
function writes(c) {
  const paths = c.redirects.filter((r) => /^>/.test(r.op)).map((r) => r.target);
  const prog = base(c.words[0]);
  const args = c.words.slice(1);
  if (prog === "tee") paths.push(...args.filter((a) => !a.startsWith("-")));
  if (
    (prog === "sed" || prog === "perl") &&
    args.some((a) => /^-[a-zA-Z]*i/.test(a) || a.startsWith("--in-place"))
  ) {
    const operands = [];
    let script = args.some((a) => a === "-e" || a === "--expression");
    for (let i = 0; i < args.length; i++) {
      if (args[i] === "-e" || args[i] === "--expression") i++;
      else if (!args[i].startsWith("-")) {
        if (script) operands.push(args[i]);
        else script = true;
      }
    }
    paths.push(...operands);
  }
  if (prog === "apply_patch" || c.words.includes("apply_patch")) {
    for (const body of [...c.heredocs, ...args]) {
      for (const m of body.matchAll(/^\*\*\* (?:Update|Add|Delete) File: (.+)$/gm))
        paths.push(m[1].trim());
    }
  }
  return paths.filter((p) => p && !/^\/dev\//.test(p) && !/^\d+$/.test(p));
}
