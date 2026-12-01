// Throwaway: writes squeal-wc<variant>.mjs beside a bundle that ../watcher-cpu/patch.mjs already
// made squeal-instr.mjs from (its WCPU pass and batch lines). Each variant adds:
//   - a WCPU "watch" line around the backend's first watch (wall ms, main-thread CPU ms),
//   - a WCPU "update" line around every watch update (the rescan when chokidar replaces its watcher),
//   - a WCPU "kept" line with a watch batch's paths (at most 150).
// Variants: rel (the released chokidar backend), chokdir (chokidar with no fs.watch per file: a file's
// listener is reached through its directory's watch, which chokidar already broadcasts), fsdir
// (fsdir.js), parcel (the existing @parcel/watcher backend on Linux).
// Usage: node patch.mjs <dir of squeal-instr.mjs> <variant>...
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
const [dir, ...variants] = process.argv.slice(2);
const src = readFileSync(join(dir, "squeal-instr.mjs"), "utf8");
const here = dirname(fileURLToPath(import.meta.url));
const rep = (text, from, to) => {
  const n = text.split(from).length - 1;
  if (n !== 1) throw new Error(`patch anchor found ${n} times: ${from.slice(0, 80)}`);
  return text.replace(from, to);
};
const CPU = `function __wcCpu() { if (process.threadCpuUsage) { const u = process.threadCpuUsage(); return (u.user + u.system) / 1000; }
  const f = process.getBuiltinModule("node:fs").readFileSync("/proc/self/task/" + process.pid + "/stat", "utf8");
  const v = f.slice(f.lastIndexOf(")") + 2).split(" "); return (Number(v[11]) + Number(v[12])) * 10; }
`;
const W = (obj) => `process.stderr.write("WCPU " + JSON.stringify(${obj}) + "\\n");`;
function logs(t) {
  t = rep(t, "function createWatcherBackend(platform) {", CPU + "function createWatcherBackend(platform) {");
  t = rep(t, "        this.sub = await this.backend.watch(this.spec, listener);",
    `        const __w0 = performance.now(), __c0 = __wcCpu();
        this.sub = await this.backend.watch(this.spec, listener);
        ${W(`{ k: "watch", at: Date.now(), backend: this.backend.name, ms: +(performance.now() - __w0).toFixed(1), cpuMs: +(__wcCpu() - __c0).toFixed(1), rss: process.memoryUsage.rss() }`)}`);
  t = rep(t, "        await this.sub.update(next);\n        this.spec = next;",
    `        const __u0 = performance.now(), __c0 = __wcCpu();
        await this.sub.update(next);
        ${W(`{ k: "update", at: Date.now(), excluded: next.excluded.length, was: current2.excluded.length, ms: +(performance.now() - __u0).toFixed(1), cpuMs: +(__wcCpu() - __c0).toFixed(1) }`)}
        this.spec = next;`);
  t = rep(t, `if (kept6.length > 0) await this.emit({ trigger: "watch", paths: kept6 }, startedAt);`,
    `${W(`{ k: "kept", at: Date.now(), n: kept6.length, paths: kept6.slice(0, 150) }`)} if (kept6.length > 0) await this.emit({ trigger: "watch", paths: kept6 }, startedAt);`);
  return t;
}
const BACKEND = 'return platform === "darwin" ? createParcelBackend(loadParcel) : chokidarBackend;';
function chokdir(t) {
  t = rep(t, "function createFsWatchInstance(path, options, listener, errHandler, emitRaw) {",
    "function createFsWatchInstance(path, options, listener, errHandler, emitRaw) {\n  if (options.__noWatch) return { on() { return this; }, close() {} };");
  t = rep(t, "      _watchWithNodeFs(path, listener) {", "      _watchWithNodeFs(path, listener, __noWatch) {");
  t = rep(t, "        const options = {\n          persistent: opts.persistent\n        };\n        if (!listener)",
    "        const options = {\n          persistent: opts.persistent, __noWatch\n        };\n        if (!listener)");
  t = rep(t, "const closer2 = this._watchWithNodeFs(file, listener);", "const closer2 = this._watchWithNodeFs(file, listener, true);");
  t = rep(t, "        const closer = this._watchWithNodeFs(file, listener);\n", "        const closer = this._watchWithNodeFs(file, listener, true);\n");
  return t;
}
const VARIANTS = {
  rel: (t) => t,
  chokdir,
  fsdir: (t) => rep(rep(t, "function createWatcherBackend(platform) {", readFileSync(join(here, "fsdir.js"), "utf8") + "\nfunction createWatcherBackend(platform) {"),
    BACKEND, "return __wcFsdirBackend;"),
  parcel: (t) => rep(t, BACKEND, "return createParcelBackend(loadParcel);"),
};
for (const v of variants) {
  writeFileSync(join(dir, `squeal-wc${v}.mjs`), VARIANTS[v](logs(src)));
  console.log(`wrote squeal-wc${v}.mjs`);
}
