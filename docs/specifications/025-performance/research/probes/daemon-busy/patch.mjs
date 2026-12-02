// Throwaway: writes patched copies of the 0.1.733 plugin bundle next to it, squeal-<variant>.mjs.
// "instr": one `DBUSY {json}` line on stderr per applyRunnerPart, storeClosures and tier record,
// with wall-time sections (synchronous code, so main-thread time) and counts; also counts, per
// test file, whether the closure paths and the encoded import walk equal the last ones this
// daemon saw for it. The options of question 5 add their replacements on top of "instr".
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
const W = (obj) => `process.stderr.write("DBUSY " + JSON.stringify(Object.assign(${obj}, { cum: __dbSnap() })) + "\\n");`;
const PRE = `
globalThis.__db = { enc: { n: 0, ms: 0, bytes: 0, entries: 0, same: 0 }, sc: { n: 0, ms: 0, same: 0 }, ins: { n: 0, rows: 0, ms: 0 }, del: { ms: 0 }, lastBlob: new Map(), lastPaths: new Map() };
const __dbSnap = () => JSON.parse(JSON.stringify({ enc: globalThis.__db.enc, sc: globalThis.__db.sc, ins: globalThis.__db.ins, del: globalThis.__db.del }));
const __dbDelta = (a) => { const b = __dbSnap(); const d = {}; for (const k of Object.keys(b)) { d[k] = {}; for (const f of Object.keys(b[k])) d[k][f] = +(b[k][f] - a[k][f]).toFixed(2); } return d; };
const __dbCaller = () => { const s = new Error().stack.split("\\n").slice(3, 5).map((l) => (/at (?:async )?([^ ]+)/.exec(l) ?? [])[1]).join("<"); return s; };
`;
function instr(t) {
  t = rep(t, "function encodeImports(imports2) {\n  const entries3 = new Map(imports2.map((f) => [f.path, [f.path, f.static, f.dynamic]]));\n  return deflateRawSync(JSON.stringify([...entries3.values()]));\n}",
    `function encodeImports(imports2) {
  const __t = performance.now();
  const entries3 = new Map(imports2.map((f) => [f.path, [f.path, f.static, f.dynamic]]));
  const __out = deflateRawSync(JSON.stringify([...entries3.values()]));
  const d = globalThis.__db.enc; d.n++; d.ms += performance.now() - __t; d.bytes += __out.length; d.entries += entries3.size;
  return __out;
}`);
  // Whether a walk's bytes equal the last walk this daemon encoded for that test file (outside the timed part).
  t = rep(t, `      walk8.environment,
      encodeImports(walk8.imports),
      write5.now
    );`, `      walk8.environment,
      (() => { const b = encodeImports(walk8.imports); const id = project + "\\0" + path; const last = globalThis.__db.lastBlob.get(id); if (last !== undefined && Buffer.compare(last, b) === 0) globalThis.__db.enc.same++; globalThis.__db.lastBlob.set(id, b); globalThis.__db.ins.n++; return b; })(),
      write5.now
    ) > 0 ? globalThis.__db.ins.rows++ : 0;
    const __td = performance.now();`);
  t = rep(t, `      walk8.key,
      project,
      path
    );
  }`, `      walk8.key,
      project,
      path
    );
    globalThis.__db.del.ms += performance.now() - __td;
  }`);
  t = rep(t, "      setClosure(runner, saved = false) {\n        this.#rejudge(",
    `      setClosure(runner, saved = false) { const __t = performance.now(); try { const id = runner.testFile.project + "\\0" + runner.testFile.path; const p = JSON.stringify(runner.paths); if (globalThis.__db.lastPaths.get(id) === p) globalThis.__db.sc.same++; globalThis.__db.lastPaths.set(id, p); return this.__setClosure(runner, saved); } finally { globalThis.__db.sc.n++; globalThis.__db.sc.ms += performance.now() - __t; } }
      __setClosure(runner, saved = false) {
        this.#rejudge(`);
  t = rep(t, "function storeClosures(context2, refs2, fetched = {}) {\n  const { store, keys } = context2;\n  store.transaction(() => {",
    `function storeClosures(context2, refs2, fetched = {}) {
  const { store, keys } = context2;
  const __t0 = performance.now(); const __s = __dbSnap(); let __t1 = 0;
  try { return __storeClosures(context2, refs2, fetched, () => { __t1 = performance.now(); }); } finally {
    ${W(`{ k: "store", at: Date.now(), by: __dbCaller(), refs: refs2.length, closures: (fetched.closures ?? []).length, envs: (fetched.environments ?? []).length, putMs: +((__t1 || performance.now()) - __t0).toFixed(2), ms: +(performance.now() - __t0).toFixed(2), d: __dbDelta(__s) }`)}
  }
}
function __storeClosures(context2, refs2, fetched, __mark) {
  const { store, keys } = context2;
  store.transaction(() => {`);
  t = rep(t, "        updatedBy: context2.worktreeId\n      });\n    }\n    recordImportGraph(context2, fetched);",
    "        updatedBy: context2.worktreeId\n      });\n    }\n    __mark();\n    recordImportGraph(context2, fetched);");
  // applyRunnerPart sections.
  t = rep(t, "async function applyRunnerPart(context2, ledger, part2, changedMeanwhile, keyedAt) {\n  const { keys } = context2;",
    "async function applyRunnerPart(context2, ledger, part2, changedMeanwhile, keyedAt) {\n  const { keys } = context2; const __m = [performance.now()]; const __s = __dbSnap();");
  t = rep(t, "  if (part2.listed !== void 0) applyListing(context2, ledger, part2.listed);\n  const resolved2 = [];",
    "  if (part2.listed !== void 0) applyListing(context2, ledger, part2.listed);\n  __m.push(performance.now());\n  const resolved2 = [];");
  t = rep(t, "  if (part2.failures.size > 0) touchKeys(keys.unverifyRuntime([...part2.failures.keys()]));\n  if (part2.listed === null) touchKeys(keys.unverifyRuntime([null]));\n  touchKeys(await keys.trackUntracked());\n  const { stale: stale3, walks } = bindWalks(part2, resolved2, changedMeanwhile);\n  storeClosures(context2, resolved2, walks);",
    "  __m.push(performance.now());\n  if (part2.failures.size > 0) touchKeys(keys.unverifyRuntime([...part2.failures.keys()]));\n  if (part2.listed === null) touchKeys(keys.unverifyRuntime([null]));\n  touchKeys(await keys.trackUntracked());\n  __m.push(performance.now());\n  const { stale: stale3, walks } = bindWalks(part2, resolved2, changedMeanwhile);\n  storeClosures(context2, resolved2, walks);\n  __m.push(performance.now());");
  t = rep(t, "  const misses = ledger.settle(touched2.values(), changed2, options);\n  quietQueued(context2, ledger, misses, part2.revision.changes);\n  settleFailures(ledger, part2.failures, part2.retrying, changed2, options);",
    "  __m.push(performance.now());\n  const misses = ledger.settle(touched2.values(), changed2, options);\n  quietQueued(context2, ledger, misses, part2.revision.changes);\n  settleFailures(ledger, part2.failures, part2.retrying, changed2, options);\n  __m.push(performance.now());");
  t = rep(t, "    demote(ledger, ids, kept6, keyedAt);\n    quietCaughtUp(context2, ledger, ids);\n  }\n  return stale3;\n}",
    `    demote(ledger, ids, kept6, keyedAt);
    quietCaughtUp(context2, ledger, ids);
  }
  __m.push(performance.now());
  { const s = __m.slice(1).map((x, i) => +(x - __m[i]).toFixed(2)); ${W(`{ k: "apply", at: Date.now(), rev: part2.revision.number, changes: part2.revision.changes.length, closures: part2.closures.length, resolved: resolved2.length, touched: touched2.size, envs: part2.environments === null ? 0 : part2.environments.length, catchUp, envMs: s[0], setClosureMs: s[1], untrackedMs: s[2], storeMs: s[3], directMs: s[4], settleMs: s[5], editMs: s[6], ms: +(performance.now() - __m[0]).toFixed(2), d: __dbDelta(__s) }`)} }
  return stale3;
}`);
  // A tier's record: its one transaction.
  t = rep(t, "  const record2 = tierRecord(context2, ledger, tier, report4, end2, setups);\n  ledger.queue.settlingOnce(\n    () => store.transaction(() => {",
    "  const __t0 = performance.now(); const __s = __dbSnap();\n  const record2 = tierRecord(context2, ledger, tier, report4, end2, setups);\n  ledger.queue.settlingOnce(\n    () => store.transaction(() => {");
  t = rep(t, "      endRecord(record2, observed3.environment);\n      if (commit) ledger.commit();\n    })\n  );",
    `      endRecord(record2, observed3.environment);
      if (commit) ledger.commit();
    })
  );
  ${W(`{ k: "record", at: Date.now(), files: tier.files.length, checks: (report4.results ?? []).length, ms: +(performance.now() - __t0).toFixed(2), d: __dbDelta(__s) }`)}`);
  return t.replace("#!/usr/bin/env node\n", "#!/usr/bin/env node\n" + PRE);
}

const VARIANTS = { instr: (t) => instr(t) };
// Options (question 5); each applies on top of instr. Joined with "+": "instr+exists+reuse".
export const OPTIONS = {
  // exists: no encoding and no INSERT for a (project, path, key) row the store already holds.
  // The INSERT's ON CONFLICT DO NOTHING already wrote nothing then: the same rows, the same bytes.
  exists: (t) => rep(t, "    conn.run(\n      `INSERT INTO test_file_imports (project, path, key, environment, imports, recorded_at)",
    "    if (conn.get(\"SELECT 1 AS found FROM test_file_imports WHERE project = ? AND path = ? AND key = ?\", project, path, walk8.key) === null) conn.run(\n      `INSERT INTO test_file_imports (project, path, key, environment, imports, recorded_at)"),
  // reuse: the deflated bytes of the last walk this daemon encoded for the test file when the
  // walk's JSON is the same string; deflate is deterministic, so the bytes are the same.
  reuse: (t) => {
    t = rep(t, "function recordImportGraph(source2, fetched) {",
      `const __lastJson = new Map();
function __reuseEncode(id, imports2) {
  const __t = performance.now();
  const entries3 = new Map(imports2.map((f) => [f.path, [f.path, f.static, f.dynamic]]));
  const json = JSON.stringify([...entries3.values()]);
  const last = __lastJson.get(id);
  const out = last !== undefined && last.json === json ? last.bytes : deflateRawSync(json);
  __lastJson.set(id, { json, bytes: out });
  const d = globalThis.__db.enc; d.n++; d.ms += performance.now() - __t; d.bytes += out.length; d.entries += entries3.size; if (last !== undefined && last.json === json) d.reused = (d.reused ?? 0) + 1;
  return out;
}
function recordImportGraph(source2, fetched) {`);
    return rep(t, "const b = encodeImports(walk8.imports); const id = project",
      "const b = __reuseEncode(project + \"\\0\" + path, walk8.imports); const id = project");
  },
  // pre: each fetched closure's walk deflated before the lock, on libuv's thread pool
  // (zlib's asynchronous deflateRaw); JSON.stringify stays on the main thread.
  pre: (t) => {
    t = rep(t, "  const closures = await fetchClosures(\n    context2,\n    bound,\n    [...reresolve.values()],\n    failures,\n    onProgress\n  );",
      `  const closures = await fetchClosures(
    context2,
    bound,
    [...reresolve.values()],
    failures,
    onProgress
  );
  { const { deflateRaw } = await import("node:zlib"); const { promisify } = await import("node:util"); const z = promisify(deflateRaw);
    await Promise.all(closures.map(async (c) => { if (c.imports === undefined) return; const entries3 = new Map(c.imports.map((f) => [f.path, [f.path, f.static, f.dynamic]])); Object.defineProperty(c.imports, "__enc", { value: await z(JSON.stringify([...entries3.values()])) }); })); }`);
    return rep(t, "function encodeImports(imports2) {\n  const __t = performance.now();",
      "function encodeImports(imports2) {\n  if (imports2.__enc !== undefined) { globalThis.__db.enc.pre = (globalThis.__db.enc.pre ?? 0) + 1; return imports2.__enc; }\n  const __t = performance.now();");
  },
};
for (const v of variants) {
  let t = instr(src);
  for (const part of v.split("+").filter((p) => p !== "instr")) {
    const f = OPTIONS[part];
    if (!f) throw new Error(`unknown variant ${part}`);
    t = f(t);
  }
  writeFileSync(join(dirname(bundle), `squeal-${v}.mjs`), t);
  console.log(`wrote squeal-${v}.mjs`);
}
void VARIANTS;
