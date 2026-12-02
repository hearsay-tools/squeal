// Throwaway (sandbox only): layers for patch2.mjs beyond gc and waste: the process-walk
// instrumentation and options (question 3), and the allocation options (question 2).
import { rep } from "./rep.mjs";
const HEAD = "#!/usr/bin/env node\n";
const pre = (t, code) => t.replace(HEAD, HEAD + code);
// Active in the daemon and in a runner host started from the same bundle; output to files only,
// since a runner host's stderr is read by its daemon.
const LOWPRE = `
globalThis.__low = { looks: 0, ms: 0, max: 0, over5: 0, walks: 0, lowered: 0, ages: [], concurrent: 0, concurrentLooks: 0, spawnLowered: 0, spawnMs: 0 };
if ((process.argv[2] === "daemon" || process.argv[2] === "runner-host") && process.env.DALLOC_LOW) {
  const __fs = process.getBuiltinModule("node:fs"); let last = "";
  setInterval(() => { const j = JSON.stringify({ t: Date.now(), role: process.argv[2], ...globalThis.__low }); if (j !== last) { __fs.writeFileSync(process.env.DALLOC_LOW + "." + process.pid, j); last = j; } }, 5000).unref();
}
`;
export const OPTIONS = {
  // low: per look of lowerWhile, its wall time (the reads are synchronous but for the environ
  // reads of young children, so this bounds its main-thread time from above), the walks, and
  // for each process found still below nice 10 its age then (uptime minus its start, 10 ms
  // ticks): how long it ran at normal priority (exposed); one already at 10 counts as inherited.
  low: (t) => {
    t = pre(t, LOWPRE);
    t = rep(t, `    try {
      const fresh2 = [];
      try {
        const found4 = await children.carriers(lane, since, lost);`, `    const __t = performance.now(); globalThis.__low.concurrent++; if (globalThis.__low.concurrent > 1) globalThis.__low.concurrentLooks++;
    try {
      const fresh2 = [];
      try {
        const found4 = await children.carriers(lane, since, lost);`);
    t = rep(t, `        let descendants;
        try {
          descendants = walk8(carrier.pid);`, `        let descendants;
        try {
          globalThis.__low.walks++;
          descendants = walk8(carrier.pid);`);
    t = rep(t, `      if (fresh2.length > 0) lower(fresh2, priority === "low");
    } catch (error) {
      if (signal4.aborted) return;
      failed7(error);
    }
  }
}`, `      if (fresh2.length > 0) lower(fresh2, priority === "low");
    } catch (error) {
      if (signal4.aborted) return;
      failed7(error);
    } finally { const L = globalThis.__low; L.concurrent--; const ms = performance.now() - __t; L.looks++; L.ms += ms; if (ms > L.max) L.max = ms; if (ms > 5) L.over5++; }
  }
}`);
    t = rep(t, `  const live = processes3.filter(same5);
  for (const { pid } of live) lowerProcess(pid);`, `  const live = processes3.filter(same5);
  { const __os = process.getBuiltinModule("node:os"); const up = Number(process.getBuiltinModule("node:fs").readFileSync("/proc/uptime", "latin1").split(" ")[0]) * 100; for (const p of live) { globalThis.__low.lowered++; let pr = 10; try { pr = __os.getPriority(p.pid); } catch {} if (pr < 10) { globalThis.__low.exposed = (globalThis.__low.exposed ?? 0) + 1; if (globalThis.__low.ages.length < 5000) globalThis.__low.ages.push(Math.round((up - p.start) * 10)); } else globalThis.__low.inherited = (globalThis.__low.inherited ?? 0) + 1; } }
  for (const { pid } of live) lowerProcess(pid);`);
    return t;
  },
  // spawn: every child spawned with a lane's mark (SQUEAL_DAEMON_CHILD in its environment) is set
  // to nice 10 as spawn() returns, before it runs its own code; the looks then run every 1 s, not
  // every 100 ms, for what a lowered process cannot pass on (an orphan left in the group, a child
  // of a process spawned without the mark).
  spawn: (t) => {
    t = pre(t, `
if (process.argv[2] === "daemon" || process.argv[2] === "runner-host") {
  const __cp = process.getBuiltinModule("node:child_process"), __os = process.getBuiltinModule("node:os");
  const __P = __cp.ChildProcess.prototype, __o = __P.spawn;
  __P.spawn = function (opts) {
    const r = __o.call(this, opts);
    try { if (this.pid !== undefined && opts?.envPairs?.some((p) => p.startsWith("SQUEAL_DAEMON_CHILD="))) { const t0 = performance.now(); if (__os.getPriority(this.pid) < 10) __os.setPriority(this.pid, 10); if (globalThis.__low) { globalThis.__low.spawnLowered++; globalThis.__low.spawnMs += performance.now() - t0; } } } catch {}
    return r;
  };
}
`);
    return rep(t, "    EVERY_MS = 100;\n", "    EVERY_MS = 1e3;\n");
  },
  // nowalk: lowerWhile returns at once in every process (no look, no walk, no orphan scan). Only
  // with `spawn`, which lowers a marked child as spawn() returns: what it starts inherits nice 10.
  nowalk: (t) => rep(t, `async function lowerWhile(children, lane, priority, since, signal4, walk8 = below2, report4 = toStderr) {
  if (process.platform !== "linux") return;`, `async function lowerWhile(children, lane, priority, since, signal4, walk8 = below2, report4 = toStderr) {
  if (process.platform !== "linux" || true) return;`),
  // wastefix: two of question 4's repeated statements skipped. (1) ensureCheckId keeps each check's
  // row id per connection (no checks row is ever deleted), so the INSERT ... DO NOTHING and the
  // SELECT id run once per check and connection. (2) A result's last_used_at touch is skipped when
  // this connection touched the same key less than RESULT_TOUCH_INTERVAL_MS before: the row then
  // holds a last_used_at at least that recent, so the UPDATE would change no row.
  wastefix: (t) => {
    t = rep(t, `function ensureCheckId(conn, check3, seenAt) {
  conn.run(`, `const __ids = new WeakMap();
function ensureCheckId(conn, check3, seenAt) {
  let __m = __ids.get(conn); if (__m === undefined) __ids.set(conn, __m = new Map());
  const __k = checkParams(check3).join("\\u0001"); const __h = __m.get(__k); if (__h !== undefined) return __h;
  const __id = __ensureCheckId(conn, check3, seenAt); __m.set(__k, __id); return __id;
}
function __ensureCheckId(conn, check3, seenAt) {
  conn.run(`);
    return rep(t, `    byKey: (key3, usedAt = Date.now()) => {
      if (usedAt > 0) {`, `    byKey: (key3, usedAt = Date.now()) => {
      const __t = (globalThis.__touched ??= new WeakMap()); let __tm = __t.get(conn); if (__tm === undefined) __t.set(conn, __tm = new Map());
      if (usedAt > 0 && !(usedAt - (__tm.get(key3) ?? -Infinity) < RESULT_TOUCH_INTERVAL_MS)) {
        __tm.set(key3, usedAt);`);
  },
  // back: the looks every 100 ms for a run's first 2 s, then every 1 s.
  back: (t) => {
    t = rep(t, `  while (!signal4.aborted) {
    try {
      await sleep3(EVERY_MS, void 0, { signal: signal4 });`, `  const __began = Date.now();
  while (!signal4.aborted) {
    try {
      await sleep3(Date.now() - __began < 2e3 ? EVERY_MS : 1e3, void 0, { signal: signal4 });`);
    return t;
  },
  // keymemo (question 2): KeyIndex.keyOf returns the key it computed last for this test file when
  // every input is the same string: the environment hash, the dependency and runtime segments and
  // each closure path's segment. keyFromSegments is a pure function of those, so the key is the
  // same; the 33 KB join and the sha256 are skipped. Costs one array of segment references per
  // test file. Only for the file's own segments (not keysReadAsOne's installed segments).
  keymemo: (t) => rep(t, `      keyOf(keyed, envHash, segment2) {
        if (!keyed.verified) return null;
        const segments2 = [];
        for (const entry4 of keyed.entries) {
          if (entry4.hash === void 0) return null;
          segments2.push(entry4.segment);
        }
        const { testFile } = keyed.closure;
        const dependencies = segment2 === void 0 ? keyed.dependencies : segment2(testFile);
        return keyFromSegments(envHash, testFile, segments2, dependencies, keyed.runtime);
      }`, `      keyOf(keyed, envHash, segment2) {
        if (!keyed.verified) return null;
        const { testFile } = keyed.closure;
        const m = segment2 === void 0 ? keyed.__km : void 0;
        if (m !== void 0 && m.envHash === envHash && m.dependencies === keyed.dependencies && m.runtime === keyed.runtime && m.project === testFile.project && m.path === testFile.path && m.segs.length === keyed.entries.length) {
          let same = true;
          for (let i = 0; i < m.segs.length; i++) { const e = keyed.entries[i]; if (e.hash === void 0) return null; if (e.segment !== m.segs[i]) { same = false; break; } }
          if (same) { globalThis.__kmHits = (globalThis.__kmHits ?? 0) + 1; return m.key; }
        }
        const segments2 = [];
        for (const entry4 of keyed.entries) {
          if (entry4.hash === void 0) return null;
          segments2.push(entry4.segment);
        }
        const dependencies = segment2 === void 0 ? keyed.dependencies : segment2(testFile);
        const key = keyFromSegments(envHash, testFile, segments2, dependencies, keyed.runtime);
        if (segment2 === void 0) keyed.__km = { envHash, dependencies, runtime: keyed.runtime, project: testFile.project, path: testFile.path, segs: segments2, key };
        return key;
      }`),
  // keymemo2: as keymemo, but the memo is a Map by test file and environment hash, not a property
  // of the Keyed record: keymemo never hit (0 hits a life), as the record is made again when its
  // closure is set again. Hits are counted in globalThis.__kmHits (the DMEM line's km).
  keymemo2: (t) => rep(t, `      keyOf(keyed, envHash, segment2) {
        if (!keyed.verified) return null;
        const segments2 = [];
        for (const entry4 of keyed.entries) {
          if (entry4.hash === void 0) return null;
          segments2.push(entry4.segment);
        }
        const { testFile } = keyed.closure;
        const dependencies = segment2 === void 0 ? keyed.dependencies : segment2(testFile);
        return keyFromSegments(envHash, testFile, segments2, dependencies, keyed.runtime);
      }`, `      keyOf(keyed, envHash, segment2) {
        if (!keyed.verified) return null;
        const segments2 = [];
        for (const entry4 of keyed.entries) {
          if (entry4.hash === void 0) return null;
          segments2.push(entry4.segment);
        }
        const { testFile } = keyed.closure;
        const dependencies = segment2 === void 0 ? keyed.dependencies : segment2(testFile);
        const __M = (globalThis.__km2 ??= new Map()); const __id = testFile.project + "\u0000" + testFile.path + "\u0000" + envHash;
        const m = __M.get(__id);
        if (m !== void 0 && m.dependencies === dependencies && m.runtime === keyed.runtime && m.segs.length === segments2.length && m.segs.every((x, i) => x === segments2[i])) { globalThis.__kmHits = (globalThis.__kmHits ?? 0) + 1; return m.key; }
        const key = keyFromSegments(envHash, testFile, segments2, dependencies, keyed.runtime);
        __M.set(__id, { dependencies, runtime: keyed.runtime, segs: segments2, key });
        return key;
      }`),
  // abspath (question 2): toAbsolute joins root and a relative path by concatenation when both are
  // already normal (no empty, "." or ".." segment, no leading or trailing slash, no backslash), the
  // case where path.join returns the same string; otherwise as today (split, spread, join).
  abspath: (t) => rep(t, `function toAbsolute(root, rel2) {
  return join11(root, ...rel2.split("/"));
}`, `function toAbsolute(root, rel2) {
  if (rel2 !== "" && root.length > 1 && root[0] === "/" && !root.endsWith("/") && !rel2.startsWith("/") && !rel2.endsWith("/") && !rel2.includes("//") && !rel2.includes("\\\\") && !/(^|\\/)\\.\\.?(\\/|$)/.test(rel2) && !/\\/\\.\\.?(\\/|$)|\\/\\//.test(root)) return root + "/" + rel2;
  return join11(root, ...rel2.split("/"));
}`),
  // lean (question 2, settled memory): the composite gate's closure cache (composite-gate.ts), which
  // answers a shut runner's closure calls (spec 026 D1.2), keeps each closure without its import
  // walk; it held every walked test file's whole walk (about 1,400 entry objects each here).
  // Observable: a closure answered from this cache has no imports, so no walk is recorded from it
  // (the walk was recorded when the closure was fetched).
  lean: (t) => rep(t, `        const closure = await adapter.closure(testFile);
        closures.set(id, closure);
        return closure;`, `        const closure = await adapter.closure(testFile);
        if (closure.imports === void 0) closures.set(id, closure);
        else { const { imports: __imports, ...lean } = closure; closures.set(id, lean); }
        return closure;`),
};
