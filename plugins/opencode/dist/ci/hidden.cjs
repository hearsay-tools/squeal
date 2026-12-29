// The recording hidden from what a recorded process sees (spec 018 D8; row
// 018-107 (b)). `squeal ci record` puts its hooks into `NODE_OPTIONS` and its
// settings into `SQUEAL_CI_RECORD`, `SQUEAL_CI_*` and `SQUEAL_OBSERVE`, in
// the command and, through the spawn wrappers (`children.cjs`,
// `observe/spawn.cjs`), in every child and Worker. A test that compares a
// child's `NODE_OPTIONS` or env names, or Squeal's own code that reads its
// preloads from `NODE_OPTIONS`, would see them and fail where it passes
// unrecorded.
//
// So whoever adds them says, in `SQUEAL_CI_GIVEN`, what the process was
// given: for each name it set, the value the spawner passed, `null` when it
// passed none (unset and `""` stay apart). Every other such variable the
// process holds then is the recording's (`node-test-ci.cjs` sets the test
// file's), and goes. `ci record` writes it for the
// command (the project's own `NODE_OPTIONS` without Squeal's recorders, and
// none of Squeal's variables), `children.cjs` for each child and Worker.
// Once every CI hook entry the settings name (`hooks`) has loaded in this
// process or thread (`loaded`), the last one restores those values in
// `process.env` and removes `SQUEAL_CI_GIVEN`; the values the recording set
// stay readable to the hooks (`recordingValue`), and the spawn wrappers keep
// what they read at load, so every child still gets the hooks and the
// settings. A process without `SQUEAL_CI_GIVEN` (one whose spawner passed
// the hooks itself, a `SHARE_ENV` Worker) keeps what it sees.
//
// A `SHARE_ENV` Worker shares the env its process already hid, which
// nothing writes back (review 0.1.803 B4): `children.cjs` puts the
// recording's values into the thread's environment data (`shareRecording`),
// which this module takes up in that thread at load, so its hooks read the
// settings as their process does. The observed-read recorder reads its own
// settings from there (`squeal.observe.settings`, `observe/recorder.cjs`)
// when its env holds none. Such a Worker with an `execArgv` of its own gets
// the hooks ahead of it as `--require`; they leave its `process.execArgv`
// here, with the recorder's, so the thread sees the `execArgv` it was given.
//
// Only Node processes run the hooks: a program outside Node (a shell) still
// sees the hooks in `NODE_OPTIONS`, as under the daemon's recorder.
"use strict";
const { parse, stringify } = JSON;
const path = require("node:path");
const { pathToFileURL } = require("node:url");
const workerThreads = require("node:worker_threads");
const { ownMap, ownValue } = require("./own-map.cjs");

const GIVEN = "SQUEAL_CI_GIVEN";
const SETTINGS = "SQUEAL_CI_RECORD";
const OBSERVE = "SQUEAL_OBSERVE";
/** Per thread: the recording's values of the names it hid, once hidden. */
const HIDDEN = Symbol.for("squeal.ci.hidden");
/** The environment-data key carrying the recording's values into a `SHARE_ENV` Worker. */
const SHARED = "squeal.ci.recording";
/** The same for the observed-read recorder's settings (`observe/recorder.cjs` reads it). */
const OBSERVED = "squeal.observe.settings";
/** The CI hook entries; the last of them to load hides the recording. */
const ENTRIES = new Set(["vitest-ci.cjs", "node-test-ci.cjs"]);

/** Whether the recording may set `name`: `NODE_OPTIONS`, `SQUEAL_OBSERVE`, each `SQUEAL_CI_` variable. */
const recordingName = (name) =>
  name === "NODE_OPTIONS" || name === OBSERVE || (name.startsWith("SQUEAL_CI_") && name !== GIVEN);

/** The recording's values, once hidden; `undefined` before. */
const hidden = () => globalThis[HIDDEN];

/** `name`'s value as the recording set it: hidden or not, as the hooks read it at load. */
function recordingValue(name) {
  const values = hidden();
  return values !== undefined && recordingName(name) ? ownValue(values, name) : process.env[name];
}

/** The `SQUEAL_CI_` variables the recording set in this process, but `except`. */
function recordingVariables(except) {
  const source = hidden() ?? process.env;
  return Object.keys(source).filter(
    (name) => name.startsWith("SQUEAL_CI_") && name !== GIVEN && name !== except,
  );
}

/** `SQUEAL_CI_GIVEN`'s value for a child: each of `names` as `env` holds it, `null` for none. */
function givenOf(env, names) {
  const value = (name) => (typeof env[name] === "string" ? env[name] : null);
  return stringify(ownMap(names.map((name) => [name, value(name)])));
}

/** Restores what `SQUEAL_CI_GIVEN` says this process was given; once. */
function hide() {
  const marker = process.env[GIVEN];
  if (marker === undefined || hidden() !== undefined) return;
  let restore;
  try {
    restore = parse(marker);
  } catch {
    return;
  }
  if (restore === null || typeof restore !== "object" || Array.isArray(restore)) return;
  const values = ownMap(
    Object.keys(process.env)
      .filter(recordingName)
      .map((name) => [name, process.env[name]]),
  );
  Object.defineProperty(globalThis, HIDDEN, { value: Object.freeze(values), configurable: true });
  // What the spawner passed comes back; every other recording variable here is the recording's.
  const given = Object.entries(restore).filter(
    ([name, value]) => recordingName(name) && typeof value === "string",
  );
  for (const name of Object.keys(values)) delete process.env[name];
  Object.assign(process.env, ownMap(given));
  delete process.env[GIVEN];
}

/** Gives the recording's values, once hidden, to the Workers this thread starts next; whether it did. */
function shareRecording() {
  const values = hidden();
  if (values === undefined) return false;
  workerThreads.setEnvironmentData(SHARED, stringify(values));
  const observed = ownValue(values, OBSERVE);
  if (typeof observed === "string") workerThreads.setEnvironmentData(OBSERVED, observed);
  return true;
}

/** In a thread that shares a hidden env (`SHARE_ENV`): its process's values, from the environment data. */
function adopt() {
  if (workerThreads.isMainThread || hidden() !== undefined) return;
  if (process.env[GIVEN] !== undefined || process.env[SETTINGS] !== undefined) return;
  const shared = workerThreads.getEnvironmentData(SHARED);
  if (typeof shared !== "string") return;
  const values = parse(shared);
  if (values === null || typeof values !== "object" || Array.isArray(values)) return;
  const kept = ownMap(
    Object.entries(values).filter(([name, v]) => recordingName(name) && typeof v === "string"),
  );
  Object.defineProperty(globalThis, HIDDEN, { value: Object.freeze(kept), configurable: true });
  // The hooks `children.cjs` put ahead of the thread's own `execArgv`, and the recorder's ahead of those.
  const { hook, preload } = preloadsOf(kept);
  const argv = process.execArgv;
  let end = 0;
  for (let at = 0; argv[at] === "--require" && preload(argv[at + 1]); at += 2) {
    if (hook(argv[at + 1])) end = at + 2;
  }
  if (end > 0) process.execArgv = argv.slice(end);
}

/** For the recording `values`: whether a file is a hook its settings name, or a preload its `NODE_OPTIONS` names. */
function preloadsOf(values) {
  let hooks = [];
  try {
    hooks = parse(ownValue(values, SETTINGS) ?? "")?.hooks;
  } catch {}
  const options = ownValue(values, "NODE_OPTIONS") ?? "";
  const hook = (file) => Array.isArray(hooks) && hooks.includes(file);
  const preload = (file) =>
    typeof file === "string" &&
    path.isAbsolute(file) &&
    (hook(file) || options.includes(file) || options.includes(pathToFileURL(file).href));
  return { hook, preload };
}

try {
  adopt();
} catch {}

const seen = new Set();

/** Entry `file` has loaded: hides once every entry the settings name has. */
function loaded(file) {
  try {
    seen.add(path.basename(file));
    const hooks = parse(recordingValue(SETTINGS) ?? "")?.hooks;
    if (!Array.isArray(hooks)) return;
    const entries = hooks
      .filter((hook) => typeof hook === "string")
      .map((hook) => path.basename(hook))
      .filter((name) => ENTRIES.has(name));
    if (entries.length > 0 && entries.every((name) => seen.has(name))) hide();
  } catch {}
}

module.exports = {
  GIVEN,
  givenOf,
  loaded,
  recordingValue,
  recordingVariables,
  shareRecording,
};
