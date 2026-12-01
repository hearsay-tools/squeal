// Throwaway: writes patched copies of the plugin bundle next to it, squeal-<variant>.mjs.
// "instr": logs one WCPU line per reconcile pass and per watch batch (counts and wall phases).
// Later variants (the options of question 3) add their own replacements on top of "instr".
// Usage: node patch.mjs <dist/cli/squeal.mjs> <variant>...
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
const [bundle, ...variants] = process.argv.slice(2);
const src = readFileSync(bundle, "utf8");
const rep = (text, from, to) => {
  const n = text.split(from).length - 1;
  if (n !== 1) throw new Error(`patch anchor found ${n} times: ${from.slice(0, 80)}`);
  return text.replace(from, to);
};
const W = (obj) => `process.stderr.write("WCPU " + JSON.stringify(${obj}) + "\\n");`;
function instr(t) {
  t = rep(t, "const pass2 = { number: this.passesStarted, startedAt: this.now() };",
    "const pass2 = { number: this.passesStarted, startedAt: this.now() }; const __t0 = performance.now();");
  t = rep(t, "const listed15 = [...status4.paths, ...committed];",
    "const listed15 = [...status4.paths, ...committed]; const __t1 = performance.now();");
  t = rep(t, "const { paths, linkedDirs, links } = await candidatesForReconcile(this.context(), listed15);",
    "const { paths, linkedDirs, links } = await candidatesForReconcile(this.context(), listed15); const __t2 = performance.now();");
  t = rep(t, "if (!await this.emit(batch, pass2.startedAt)) return;",
    `if (!await this.emit(batch, pass2.startedAt)) return; ${W(`{ k: "pass", at: Date.now(), trigger, status: status4.paths.length, committed: committed.length, candidates: paths.length, gitMs: +(__t1 - __t0).toFixed(1), candMs: +(__t2 - __t1).toFixed(1), emitMs: +(performance.now() - __t2).toFixed(1) }`)}`);
  t = rep(t, "const startedAt = this.now();\n            const specChanged = paths.some(",
    "const startedAt = this.now(); const __t0 = performance.now();\n            const specChanged = paths.some(");
  t = rep(t, "const hinted = await candidatesFromHints(this.context(), paths);",
    "const hinted = await candidatesFromHints(this.context(), paths); const __t1 = performance.now();");
  t = rep(t, `if (kept6.length > 0) await this.emit({ trigger: "watch", paths: kept6 }, startedAt);`,
    `if (kept6.length > 0) await this.emit({ trigger: "watch", paths: kept6 }, startedAt); ${W(`{ k: "batch", at: Date.now(), hints: paths.length, kept: kept6.length, specChanged, rewatched, hintMs: +(__t1 - __t0).toFixed(1), totalMs: +(performance.now() - __t0).toFixed(1) }`)}`);
  return t;
}

// The re-stat loop of candidatesForReconcile, as in 0.1.732.
const STAT_LOOP = `  const stats = await mapConcurrent(paths, async (rel2) => {
    const stats2 = await lstatOrNull2(toAbsolute(ctx.root, rel2));
    const probe2 = stats2?.isDirectory() ? rel2 : parentDir(rel2);
    if (probe2 !== null && await nested.isInside(probe2)) return void 0;
    if (stats2?.isSymbolicLink()) symlinks.add(rel2);
    return stats2 && !stats2.isDirectory() ? toFileStat(stats2) : null;
  });`;
// A synchronous lstat of each path and of each ancestor's ".git", the same answers as the loop
// above: undefined inside a nested repository, null when absent or a directory, else the stat.
const SYNC_FN = `
function __wcpuStatSync(root, rels, from, to, gitCache) {
  const fs = process.getBuiltinModule("node:fs");
  const out = new Array(to - from); const links = [];
  const gitAt = (dir) => { let hit = gitCache.get(dir); if (hit === undefined) { hit = fs.lstatSync(root + "/" + dir + "/.git", { throwIfNoEntry: false }) !== undefined; gitCache.set(dir, hit); } return hit; };
  const inside = (rel) => { let cur = rel; for (;;) { if (gitAt(cur)) return true; const k = cur.lastIndexOf("/"); if (k < 0) return false; cur = cur.slice(0, k); } };
  for (let i = from; i < to; i++) {
    const rel = rels[i]; let st;
    try { st = fs.lstatSync(root + "/" + rel, { throwIfNoEntry: false }) ?? null; } catch (e) { if (e.code === "ENOENT" || e.code === "ENOTDIR") st = null; else throw e; }
    const dir = st?.isDirectory() ? rel : (rel.lastIndexOf("/") < 0 ? null : rel.slice(0, rel.lastIndexOf("/")));
    if (dir !== null && inside(dir)) { out[i - from] = undefined; continue; }
    if (st?.isSymbolicLink()) links.push(rel);
    out[i - from] = st && !st.isDirectory() ? { mtimeMs: st.mtimeMs, ctimeMs: st.ctimeMs, size: st.size, inode: st.ino } : null;
  }
  return { out, links };
}
`;
const SYNC_LOOP = `  const stats = [];
  const __git = new Map();
  for (let i0 = 0; i0 < paths.length; i0 += 2048) {
    const r = __wcpuStatSync(ctx.root, paths, i0, Math.min(paths.length, i0 + 2048), __git);
    for (const v of r.out) stats.push(v);
    for (const l of r.links) symlinks.add(l);
    await new Promise((res) => setImmediate(res));
  }`;
// Option C: the same synchronous loop on a worker thread; the main thread posts the paths.
const WORKER_FN = `
let __wcpuWorker = null; let __wcpuSeq = 0; const __wcpuWait = new Map();
function __wcpuOffThread(root, rels) {
  if (__wcpuWorker === null) {
    const { Worker } = process.getBuiltinModule("node:worker_threads");
    const code = ${"`"}const { parentPort } = require("node:worker_threads"); ${"${"}__wcpuStatSync.toString()${"}"};
      parentPort.on("message", ({ id, root, rels }) => { const r = __wcpuStatSync(root, rels, 0, rels.length, new Map()); parentPort.postMessage({ id, ...r }); });${"`"};
    __wcpuWorker = new Worker(code, { eval: true });
    __wcpuWorker.unref();
    __wcpuWorker.on("message", (m) => { const w = __wcpuWait.get(m.id); __wcpuWait.delete(m.id); w(m); });
  }
  const id = ++__wcpuSeq;
  return new Promise((res) => { __wcpuWait.set(id, res); __wcpuWorker.postMessage({ id, root, rels }); });
}
`;
const WORKER_LOOP = `  const __r = await __wcpuOffThread(ctx.root, paths);
  const stats = __r.out;
  for (const l of __r.links) symlinks.add(l);`;
// Option B: tracked paths git status does not list, whose clean index oid is the cached hash, are
// not re-stat'ed, except the symlinked directories the last pass saw (their walk and watch need
// them) and every path on the first pass (readCleanIndexHashes: spec 001 D3's rule, the one the start seed trusts).
const INDEX_FILTER = `  const __v = globalThis.__wcpuVouch ?? null;
  const __listed = new Set(statusPaths);
  const all2 = /* @__PURE__ */ new Set([...statusPaths, ...[...ctx.trackedPaths()].filter((p) => __v === null || __listed.has(p) || ctx.extraFiles.has(p) || __v.links.has(p) || __v.clean.get(p) === void 0 || __v.clean.get(p) !== __v.cachedHash(p)), ...ctx.extraFiles]);`;
const ALL_LINE = "  const all2 = /* @__PURE__ */ new Set([...statusPaths, ...ctx.trackedPaths(), ...ctx.extraFiles]);";
function vouch(t) {
  t = rep(t, "return this.#context?.keys.cache.paths() ?? [];",
    "return this.#context?.keys.cache.paths() ?? []; } cachedHash(p) { return this.#context?.keys.cache.hashOf(p);");
  t = rep(t, "trackedPaths: () => scheduler.trackedPaths(),",
    "trackedPaths: () => scheduler.trackedPaths(), cachedHash: (p) => scheduler.cachedHash(p),");
  t = rep(t, "const { paths, linkedDirs, links } = await candidatesForReconcile(this.context(), listed15);",
    "globalThis.__wcpuVouch = this.passHead === void 0 ? null : { clean: await readCleanIndexHashes(this.root), cachedHash: (p) => this.options.cachedHash?.(p), links: this.linkTargets }; const { paths, linkedDirs, links } = await candidatesForReconcile(this.context(), listed15).finally(() => { globalThis.__wcpuVouch = null; });");
  return rep(t, ALL_LINE, INDEX_FILTER);
}
// Option D (can miss an edit whose event was lost): no tracked path is re-stat'ed unless git lists it.
const TRUST_LINE = "  const all2 = /* @__PURE__ */ new Set([...statusPaths, ...ctx.extraFiles]);";
const VARIANTS = {
  instr: (t) => instr(t),
  sync: (t) => rep(rep(instr(t), STAT_LOOP, SYNC_LOOP), "async function candidatesForReconcile(", SYNC_FN + "async function candidatesForReconcile("),
  worker: (t) => rep(rep(instr(t), STAT_LOOP, WORKER_LOOP), "async function candidatesForReconcile(", SYNC_FN + WORKER_FN + "async function candidatesForReconcile("),
  index: (t) => vouch(instr(t)),
  indexsync: (t) => rep(rep(vouch(instr(t)), STAT_LOOP, SYNC_LOOP), "async function candidatesForReconcile(", SYNC_FN + "async function candidatesForReconcile("),
  trust: (t) => rep(instr(t), ALL_LINE, TRUST_LINE),
  nestcache: (t) => nestcache(instr(t)),
};
// Option E: chokidar's ignored predicate remembers "does this directory hold .git" per directory,
// forgotten whenever chokidar reports a path named .git (the entry stays watched, chokidar-backend.ts).
function nestcache(t) {
  t = rep(t, "function inNestedRepo(root, path) {", "const __wcpuNest = new Map();\nfunction inNestedRepo(root, path) {");
  t = rep(t, '    if (existsSync59(join160(dir2, ".git"))) return true;',
    '    let __h = __wcpuNest.get(dir2); if (__h === undefined) { __h = existsSync59(join160(dir2, ".git")); __wcpuNest.set(dir2, __h); } if (__h) return true;');
  return rep(t, "    if (kind) listener.onHints([{ path, kind }]);",
    '    if (path.endsWith("/.git") || path.includes("/.git/")) __wcpuNest.clear();\n    if (kind) listener.onHints([{ path, kind }]);');
}
for (const v of variants) {
  const fn = VARIANTS[v];
  if (!fn) throw new Error(`unknown variant ${v}`);
  const out = join(dirname(bundle), `squeal-${v}.mjs`);
  writeFileSync(out, fn(src));
  console.log(out);
}
export { rep, instr, VARIANTS };
