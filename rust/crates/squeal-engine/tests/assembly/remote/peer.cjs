// A deterministic SSH peer for assembly tests. One log per scratch HOME.
const fs = require("node:fs");
const marker = "\x01squeal-runner-host ";
const config = JSON.parse(fs.readFileSync("peer.json"));
const core = {
  nodeVersion: process.version,
  platform: process.platform,
  arch: process.arch,
  installedDependencies: "none",
  env: {},
  ...config.core,
};
let runner, project, installedDependencies;
// The runs that wait for a cancel or a gate, by call id.
const pending = new Map();
require("node:readline")
  .createInterface({ input: process.stdin })
  .on("line", (line) => {
    const call = JSON.parse(line.slice(marker.length));
    if (call.id && !gated(call)) handle(call);
  });
// 032-386: once `hold-here` exists the local launch holds its next call
// (not `start`) unanswered until the file goes, at most 3 s, so a test can
// write `widths-next` first. The test owns when it arms the gate.
function gated(call) {
  if (side === "there" && fs.existsSync(`hold-${call.m}`)) return hold(call);
  if (side !== "here" || call.m === "start" || !fs.existsSync("hold-here")) return false;
  fs.appendFileSync("calls", `${process.pid} gated ${call.m}\n`);
  const end = Date.now() + 3000;
  const poll = setInterval(() => {
    const expired = Date.now() > end;
    if (fs.existsSync("hold-here") && !expired) return;
    if (expired) fs.appendFileSync("calls", `${process.pid} gate expired\n`);
    fs.rmSync("hold-here", { force: true });
    clearInterval(poll);
    handle(call);
  }, 5);
  return true;
}
// 032-525: `hold-<call>` holds this lane's answer until the file goes.
function hold(call) {
  fs.appendFileSync("calls", `held ${call.m}\n`);
  const poll = setInterval(() => {
    if (fs.existsSync(`hold-${call.m}`)) return;
    clearInterval(poll);
    handle(call);
  }, 5);
  return true;
}
function handle({ id, m, a }) {
  const reply = (r) => process.stdout.write(`${marker}${JSON.stringify({ id, r })}\n`);
  const log = (s) => fs.appendFileSync("calls", `${process.pid} ${s}\n`);
  before(m, log, a);
  if (m === "tree") return reply({ missing: [] });
  if (m === "install") return reply({ ran: false, command: null });
  if (m === "start") {
    runner = a[0].runner;
    project = a[0].options.process?.project.name ?? "";
    installedDependencies = pythonHash();
    log(`start ${runner}`);
    return reply({
      protocol: 1,
      version: a[0].version,
      host: { pid: process.pid, ...core },
      adapter: { name: runner, adapterVersion: "1", focuses: false, members: [] },
      values: { omittedTestFiles: 0, widths: widths() },
    });
  }
  if (m === "close") {
    log("close");
    return reply(null);
  }
  if (m === "admit") return admit(a[0], reply, log);
  if (m === "coreEnvironment") return reply(core);
  if (m === "environment" || m === "recheck") return environment(m, reply);
  if (m === "blobs") return reply(blobs(a[0]));
  if (m === "closure")
    return closure(a[0], (r) => (fs.existsSync("fail-walk") ? fail(id) : reply(r)));
  if (m === "invalidate") return reply({ recreatedProjects: [], relist: config.relist });
  if (m === "affected") return reply(affected(a[0]));
  if (m === "testFiles") return testFiles(id, reply, log);
  if (m === "cancel") return cancel(a, reply, log);
  if (m === "run") return run(a, reply, log, id);
  reply(null);
}
function testFiles(id, reply, log) {
  if (runner === "pytest" && fs.existsSync("lose-py-list")) {
    log("lost pytest listing");
    process.exit(1);
  }
  if (runner === "pytest" && fs.existsSync("fail-py-list")) {
    log("failed pytest listing");
    return fail(id, "pytest listing denied");
  }
  return reply(listed().map((path) => ({ project, path })));
}
// 032-551: with `split`, Vitest has the spec files and another runner the rest.
function listed() {
  if (config.mixedPython)
    return config.files.filter((p) => p.endsWith(".py") === (runner === "pytest"));
  // 032-715: `unlisted` names test files that this lane does not have.
  const gone = steer("unlisted", "").split("\n");
  if (!config.split) return config.files.filter((path) => !gone.includes(path));
  return config.files.filter((path) => path.includes(".spec.") === (runner === "vitest"));
}
// 003-52: the walk ends in an error, while its readers already wait for it.
function fail(id, message = "forced walk error") {
  const e = { message };
  process.stdout.write(`${marker}${JSON.stringify({ id, e })}\n`);
}
// 032-525: a static walk names its imports. `slowMs` holds each walk.
function closure(testFile, reply) {
  const direct = importsOf(config.graph, testFile.path);
  const reached = [...direct, ...importsOf(config.through, testFile.path)];
  const walk = { testFile, paths: [testFile.path, ...(config.closure ?? []), ...reached] };
  if (config.imports) walk.imports = [];
  // 032-1211: as every real runner says which installed packages it uses.
  if (config.packages) walk.packages = { imports: [], builtins: [] };
  // 032-559: these test files expand a glob over the folder `parts`.
  if (config.globs?.includes(testFile.path))
    walk.globs = [{ path: testFile.path, directories: ["parts"], recursive: ["parts"] }];
  if (config.imports && direct.length) {
    const bytes = fs.readFileSync(`repo/${testFile.path}`);
    const sha1 = require("node:crypto").createHash("sha1").update(bytes).digest("hex");
    walk.imports.push({ path: testFile.path, sha1, static: direct, dynamic: [] });
  }
  // 032-548: `hold-<path>` holds this file's walk until it goes.
  if (fs.existsSync(`hold-${testFile.path}`)) return setTimeout(closure, 5, testFile, reply);
  if (config.slowMs) setTimeout(reply, config.slowMs, walk);
  else reply(walk);
}
// 032-525: this lane holds the configuration files the worktree has.
function blobs(paths) {
  const held = paths.filter((path) => (config.configFiles ?? []).includes(path));
  return Object.fromEntries(held.map((path) => [path, blob(fs.readFileSync(`repo/${path}`))]));
}
function blob(bytes) {
  const { createHash } = require("node:crypto");
  return createHash("sha1").update(`blob ${bytes.length}\0`).update(bytes).digest("hex");
}
// 032-553: `graph` maps a source to the test files that import it, `through`
// to those that reach it by another module.
function importsOf(graph, testPath) {
  return Object.keys(graph ?? {}).filter((source) => graph[source].includes(testPath));
}
// 032-525: null is no answer, as from a lane that cannot place an edit.
// 032-553: with a `graph` this lane gives `answers` answers and then no more.
let answered = 0;
function affected(paths) {
  if (config.graph) {
    // A lane that connects asks about no path, to read its files.
    if (paths.length && answered++ >= (config.answers ?? Infinity)) return null;
    const within = (graph) => (path) => paths.some((p) => p === path || graph?.[p]?.includes(path));
    const direct = config.files.filter(within(config.graph));
    const rest = config.files.filter((path) => !direct.includes(path));
    const named = (files) => files.map((path) => ({ project, path }));
    return { direct: named(direct), transitive: named(rest.filter(within(config.through))) };
  }
  const transitive = config.affected?.map((path) => ({ project, path }));
  return transitive ? { direct: [], transitive } : null;
}
function admit(ask, reply, log) {
  log(`admit ${ask.kind ?? "background"} want=${ask.want} least=${ask.least}`);
  // A connection lost after the run gave its local permits back.
  if (fs.existsSync("lose-admit")) process.exit(1);
  // `most`: the destination's permanent maximum (032-371 s4).
  if (!fs.existsSync("wait-admission"))
    return reply({ grant: Math.min(ask.want, config.most ?? ask.want) });
  log("waiting");
  return reply({ grant: 0 });
}
function cancel(args, reply, log) {
  const held = pending.get(args[0]);
  if (!held) return reply(false);
  if (!held.stopped && args.length === 2 && args[1] === "stop") {
    held.stopped = true;
    return reply(config.delivered ?? true);
  }
  if (!held.stopped || args.length !== 3 || args[1] !== "signal" || args[2] !== "stop")
    throw new Error(`unexpected cancel: ${JSON.stringify(args)}`);
  log("cancel");
  reply(config.delivered ?? true);
  pending.delete(args[0]);
  return held.finish({
    end: "completed",
    durationMs: 1,
    completedFiles: [],
    fileErrors: [],
    results: [],
    failure: null,
  });
}
// 032-551: `hold-run-<path>` holds the run of this file until it goes or the
// run is cancelled. Other runs and calls go on.
function gatedRun(files, id, finish, log) {
  const held = files.some(({ path }) => fs.existsSync(`hold-run-${path}`));
  if (!held) pending.delete(id);
  else if (!pending.has(id)) {
    log(`open ${files.map((f) => f.path).join(",")}`);
    pending.set(id, { stopped: false, finish });
  }
  return held;
}
function resume(a, reply, log, id) {
  if (pending.has(id)) run(a, reply, log, id);
}
// `holdHere`: the local launch holds its run until cancelled (032-386).
function holds(opts) {
  return config.cancel ? opts.admitted : config.holdHere && side === "here";
}
function run(a, reply, log, id) {
  const [files, opts] = a;
  // 032-523: a listing run has read its directories, and ends without the gate.
  if (config.list) fs.writeFileSync("entered", "");
  if (config.list && fs.existsSync("gate")) return setTimeout(run, 5, a, reply, log, id);
  const finish = (r) => reply({ ...r, proof: opts.expected });
  if (gatedRun(files, id, finish, log)) return setTimeout(resume, 5, a, reply, log, id);
  log(`run ${opts.lane ?? "fast"} workers=${opts.workers ?? "-"}`);
  // 032-1297: this many events right before the answer.
  const ended = JSON.stringify({ ev: "fileEnded", run: id, testFile: files[0] });
  process.stdout.write(`${marker}${ended}\n`.repeat(config.flood ?? 0));
  // 032-386: which side ran which files at which `workers` option.
  if (config.trace) {
    const paths = files.map((f) => f.path).sort();
    log(`ran ${side} ${opts.lane ?? "fast"} workers=${opts.workers ?? "-"} ${paths.join(",")}`);
  }
  // 032-625: a process that ends while it runs one of `crashes`.
  const crashes = steer("crashes", "").split("\n");
  if (files.some(({ path }) => crashes.includes(path)))
    return finish({
      end: "crashed",
      durationMs: 1,
      completedFiles: [],
      fileErrors: [],
      results: [],
      failure: "scripted crash",
    });
  if (config.error)
    return process.stdout.write(
      `${marker}${JSON.stringify({ id, e: { message: "forced pass error" } })}\n`,
    );
  if (holds(opts) && !fs.existsSync("cancelled")) {
    fs.writeFileSync("cancelled", "");
    log("held");
    pending.set(id, { stopped: false, finish });
    return;
  }
  // `notRepo`: these files fail on the destination as outside Git (032-386).
  const notGit = "fatal: not a git repository (or any of the parent directories): .git";
  const outside = (path) => side === "there" && (config.notRepo ?? []).includes(path);
  const fails = failing();
  const results = files.map(({ path }) => ({
    check: { kind: "test", project, testPath: path, fullName: "works" },
    outcome:
      fails(path) || outside(path) || (runner === "pytest" && installedDependencies === "different")
        ? "fail"
        : "pass",
    durationMs: 1,
    errors: outside(path)
      ? [{ message: notGit }]
      : fails(path)
        ? [{ name: "Error", message: "scripted failure", location: null }]
        : [],
    location: null,
  }));
  const proof = { ...opts.expected };
  const observed = [],
    unsynced = [];
  if (config.read) {
    const testFile = files.find((f) => f.path === config.files.at(-1));
    if (testFile) {
      observed.push({
        testFile,
        paths: [config.read],
        directories: [],
        written: config.written,
        ...config.observation,
      });
      proof[config.read] = "remote";
      unsynced.push(config.read);
    }
  }
  // 032-523: every file lists these directories.
  for (const testFile of config.list ? files : [])
    observed.push({ testFile, paths: [], ...config.list });
  observed.push(...reads(files));
  Object.assign(proof, guest(proof));
  const record = require("node:zlib")
    .deflateRawSync(
      JSON.stringify({
        v: 1,
        sources: [{ path: "repo.mjs", blob: "a", lines: "1", covered: "1", functions: [] }],
        unread: [],
      }),
    )
    .toString("base64");
  const coverage = files.map((testFile) => ({ testFile, record }));
  return reply({
    end: "completed",
    durationMs: 17,
    completedFiles: files,
    fileErrors: [],
    results,
    failure: null,
    proof,
    observed,
    environmentObserved: startup(files),
    unsynced,
    coverage,
    // 032-663: every input that a run makes is there after it.
    unmadeRuntime: config.made ? [] : undefined,
  });
}

// 032-525: files that steer one lane's later runs. `fails` names the paths that
// fail, `crashes` those whose run crashes, `reads` maps a test file to the row its run reports, and `startup` is
// what the runner read before any test file.
const steer = (name, missing) => (fs.existsSync(name) ? fs.readFileSync(name, "utf8") : missing);
function failing() {
  const paths = steer("fails", "").split("\n");
  return (path) => side === "there" && paths.includes(path);
}
function reads(files) {
  const rows = JSON.parse(steer("reads", "{}"));
  return files
    .filter((testFile) => rows[testFile.path])
    .map((testFile) => ({ testFile, paths: [], directories: [], ...rows[testFile.path] }));
}
// 032-671: `guest` names paths the proof holds beside those it was asked for:
// true as they are in the worktree now, false with other contents.
function guest(proof) {
  const paths = Object.entries(JSON.parse(steer("guest", "{}")));
  const held = ([path, same]) => [path, same ? blob(fs.readFileSync(`repo/${path}`)) : "remote"];
  return Object.fromEntries(paths.filter(([path]) => !proof[path]).map(held));
}
function startup(files) {
  const path = steer("startup", "");
  return path ? [{ project: files[0].project, paths: [path] }] : undefined;
}

// 032-371: the local launch starts with `start`; a destination is set up
// (`tree`, `install`) first. The start table is `config.widths` on both
// sides unless `no-widths` exists. `widths-next` is the next local values
// event.
let side;
function widths() {
  return fs.existsSync("no-widths") ? null : (config.widths ?? null);
}
function before(m, log, args) {
  // 032-1108: list only the Python files this attempt was actually sent.
  if (m === "tree" && config.listPythonTree) {
    const files = config.files.filter((p) => !p.endsWith(".py"));
    config.files = files.concat(args[0].map((e) => e.path).filter((p) => p.endsWith(".py")));
  }
  side ??= m === "start" ? "here" : "there";
  if (config.trace) log(`${side} ${m}`);
  if (m === "start" || side !== "here" || !fs.existsSync("widths-next")) return;
  const widths = JSON.parse(fs.readFileSync("widths-next", "utf8"));
  fs.rmSync("widths-next");
  log("values");
  const event = { ev: "values", values: { omittedTestFiles: 0, widths } };
  process.stdout.write(`${marker}${JSON.stringify(event)}\n`);
}

function environment(m, reply) {
  // Like the pytest adapter, environment reports the last settled install.
  if (m === "recheck") {
    const next = pythonHash();
    const changed = next !== installedDependencies;
    installedDependencies = next;
    return reply({ recreatedProjects: changed ? [project] : [] });
  }

  return reply([
    {
      project,
      runnerName: runner,
      runnerVersion: "1",
      adapterVersion: "1",
      resolvedConfig:
        runner === "pytest" ? JSON.stringify({ hash: installedDependencies }) : resolved(),
      files: config.configFiles ?? [],
      optionalFiles: config.envFiles,
      packages: config.packages ? { imports: [], builtins: [] } : undefined,
    },
  ]);
}

function pythonHash() {
  return fs.existsSync("py-hash") ? fs.readFileSync("py-hash", "utf8") : "py-install";
}

// 032-525: another runner configuration on the lane, without an edit here.
function resolved() {
  return fs.existsSync("resolved") ? fs.readFileSync("resolved", "utf8") : "{}";
}
