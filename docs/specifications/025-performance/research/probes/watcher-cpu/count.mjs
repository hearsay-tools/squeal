// Throwaway probe, loaded into a Squeal daemon with `node --import`: counts the main thread's
// file-system calls and child processes, and samples the calling bundle line of every 25th call.
// Writes cumulative counts to $COUNT_DIR/counts-<pid>.json every second. No-op outside a daemon.
import { createRequire, syncBuiltinESMExports } from "node:module";
import { isMainThread } from "node:worker_threads";
const require = createRequire(import.meta.url);
const fs = require("node:fs");
const fsp = require("node:fs/promises");
const cp = require("node:child_process");
const dir = process.env.COUNT_DIR;
if (isMainThread && dir && process.argv.includes("daemon")) {
  const counts = {}; const sites = {}; const git = {};
  let n = 0;
  const site = (name) => {
    if (++n % 25 !== 0) return;
    const lines = (new Error().stack ?? "").split("\n").slice(3);
    const hit = lines.find((l) => /squeal[-a-z0-9]*\.mjs:/.test(l));
    const m = hit && /squeal[-a-z0-9]*\.mjs:(\d+)/.exec(hit);
    const k = `${name} ${m ? m[1] : "?"}`;
    sites[k] = (sites[k] ?? 0) + 25;
  };
  const wrap = (obj, name, label) => {
    const orig = obj[name];
    if (typeof orig !== "function") return;
    obj[name] = function (...args) { counts[label] = (counts[label] ?? 0) + 1; site(label); return orig.apply(this, args); };
  };
  for (const f of ["lstat", "stat", "readdir", "realpath", "readFile", "opendir", "access", "copyFile", "mkdir", "rm"]) wrap(fsp, f, `p.${f}`);
  for (const f of ["lstat", "stat", "readdir", "realpath", "readFile", "open"]) wrap(fs, f, `cb.${f}`);
  for (const f of ["lstatSync", "statSync", "existsSync", "readdirSync", "opendirSync", "readFileSync", "realpathSync"]) wrap(fs, f, `s.${f}`);
  wrap(fs, "watch", "watch");
  const spawn = cp.spawn;
  cp.spawn = function (cmd, args, ...rest) {
    const a = Array.isArray(args) ? args : [];
    let k = String(cmd).split("/").pop();
    if (k === "git") k = `git ${a.find((x) => !x.startsWith("-")) ?? "?"}`;
    git[k] = (git[k] ?? 0) + 1; site(`spawn ${k}`);
    return spawn.call(this, cmd, args, ...rest);
  };
  syncBuiltinESMExports();
  const out = `${dir}/counts-${process.pid}.json`;
  setInterval(() => {
    try { fs.writeFileSync(out, JSON.stringify({ t: Date.now(), counts, spawns: git, sites })); } catch {}
  }, 1000).unref();
}
