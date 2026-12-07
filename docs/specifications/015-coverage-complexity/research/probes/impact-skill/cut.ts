/*
 * Throwaway probe (row 015-133): single-path gateway attribution of
 * `squeal impact` against multi-path counterfactual cuts, on a COPIED store.
 *
 *   tsx cut.ts <copy common dir> <worktree root> <out.json> [top N gateways]
 *
 * Reach of a test file = its closure (keyed: import walk, declared inputs,
 * observed reads, listings) plus its project's environment files, exactly the
 * path set `pairsOf` reads. A cut removes import edges (in test walks and
 * environment walks) or a declared pattern, and keeps every other path: other
 * import routes, setup, declared inputs, runtime reads and child loads. Saved
 * seconds = over the window's kept edits, the seconds of test files that an
 * edit re-ran before the cut and no longer does. Coverage refinement: a lost
 * (test, edited file) pair whose newest stored coverage record (any key; both
 * repos switched coverage off on 2026-11-20/21) says the test called the file
 * is kept, since a split keeps what a test calls.
 */
import { writeFileSync } from "node:fs";
import { loadavg } from "node:os";
import { DatabaseSync } from "node:sqlite";
import { decodeRecord, COVERAGE_RECORD_VERSION } from "../../../../../../src/core/code/coverage/record.js";
import { sourceCalls } from "../../../../../../src/core/reach/called.js";
import { analyze } from "../../../../../../src/core/reach/analyze.js";
import { lexerReady } from "../../../../../../src/core/reach/modules.js";
import { PairContext, pairsOf, type Pair } from "../../../../../../src/core/reach/pairs.js";
import { readSnapshot } from "../../../../../../src/core/reach/read.js";
import { gatewayEntries } from "../../../../../../src/core/reach/entries.js";
import type { ImportMap } from "../../../../../../src/core/store/import-graph.js";
import { withCopy } from "./open-copy.js";

type P = string;
const [common, root, out, topArg] = process.argv.slice(2) as [string, string, string, string?];
const TOP = Number(topArg ?? 15);
await lexerReady;
const load = loadavg();
const clock = () => performance.now();

/** Newest coverage record per test file at any key: test path -> called / loaded sets. */
function staleCoverage(code: { coverage: { get(k: { resultKey: string; providerVersion: number }): Uint8Array | null } } | null) {
  const out = new Map<P, { called: Set<P>; loaded: Set<P>; at: number }>();
  if (code === null) return out;
  const cdb = new DatabaseSync(`${common}/squeal/code.sqlite`, { readOnly: true });
  const sdb = new DatabaseSync(`${common}/squeal/store.sqlite`, { readOnly: true });
  const byKey = sdb.prepare(
    "SELECT c.test_path AS path, r.recorded_at AS at FROM results r JOIN checks c ON c.id = r.check_id WHERE r.key = ? AND c.kind = 'file' LIMIT 1",
  );
  for (const row of cdb.prepare("SELECT result_key, recorded_at FROM coverage WHERE provider_version = ?").all(COVERAGE_RECORD_VERSION)) {
    const key = row.result_key as string;
    const hit = byKey.get(key) as { path: P; at: number } | undefined;
    if (hit === undefined) continue;
    const at = Number(row.recorded_at);
    if ((out.get(hit.path)?.at ?? -1) >= at) continue;
    const bytes = code.coverage.get({ resultKey: key, providerVersion: COVERAGE_RECORD_VERSION });
    if (bytes === null) continue;
    try {
      const record = decodeRecord(bytes);
      const called = new Set<P>();
      const loaded = new Set<P>();
      for (const s of record.sources) {
        const calls = sourceCalls(s, null);
        if (calls !== "uncertain") loaded.add(s.path);
        if (calls === "called") called.add(s.path);
      }
      out.set(hit.path, { called, loaded, at });
    } catch {}
  }
  cdb.close();
  sdb.close();
  return out;
}

/** BFS over `imports` from `starts`, skipping `cut(from, to)` edges. */
function reach(imports: ImportMap, starts: readonly P[], cut: (from: P, to: P) => boolean): Set<P> {
  const seen = new Set<P>(starts);
  let frontier = [...starts];
  while (frontier.length > 0) {
    const next: P[] = [];
    for (const from of frontier) {
      const e = imports.get(from);
      if (e === undefined) continue;
      for (const to of [...e.static, ...e.dynamic]) {
        if (seen.has(to) || cut(from, to)) continue;
        seen.add(to);
        next.push(to);
      }
    }
    frontier = next;
  }
  return seen;
}

const result = withCopy(common, root, (store, code) => {
  const t0 = clock();
  const { snapshot } = readSnapshot({ store, root, code });
  const t1 = clock();
  const analysis = analyze(snapshot);
  const t2 = clock();
  const gateways = gatewayEntries(analysis);
  const t3 = clock();
  const cov = staleCoverage(code as never);
  const t4 = clock();
  const suite = snapshot.testFiles.filter((t) => t.inSuite);
  const context = new PairContext(snapshot);
  const kept = analysis.kept;
  const edited = new Set(kept.flatMap((e) => e.paths));

  // Per test: base reach, import reach, env reach, protected paths, pairs of edited files.
  interface T {
    path: P; seconds: number; closure: Set<P>; imports?: ImportMap; env?: { roots: P[]; imports: ImportMap; files: P[] };
    importReach: Set<P>; envReach: Set<P>; reach: Set<P>; protect: Set<P>; pairs: Map<P, Pair>; declared: Map<P, string>;
  }
  const tests: T[] = [];
  for (const test of suite) {
    const closure = new Set<P>(test.closure ?? []);
    const walked = snapshot.graph?.walk(test.ref);
    const imports = walked?.imports;
    const env = walked?.environment;
    const importReach = imports === undefined ? new Set<P>() : reach(imports, [test.ref.path], () => false);
    const envReach = env === undefined ? new Set<P>() : reach(env.imports, env.roots, () => false);
    const all = new Set<P>([...closure, ...(env?.files ?? [])]);
    const declared = new Map<P, string>();
    for (const p of all) {
      const d = snapshot.declared(test.ref.path, p);
      if (d !== null) declared.set(p, `${d.tests ?? ""}\0${d.input}`);
    }
    const protect = new Set<P>([...test.runtimeRead, ...test.childProcess].filter((p) => all.has(p)));
    const pairs = new Map<P, Pair>();
    if (test.closure !== null) for (const pair of pairsOf(test, context)) if (edited.has(pair.path)) pairs.set(pair.path, pair);
    tests.push({ path: test.ref.path, seconds: test.seconds ?? 0, closure, imports, env: env as T["env"], importReach, envReach, reach: all, protect, pairs, declared });
  }
  const t5 = clock();

  // Base re-run per edit, as `rerunSeconds`; must match the product's window total.
  const rerun = (t: T, paths: readonly P[], r: Set<P>) => paths.some((p) => p === t.path || (r.has(p) && p !== t.path && !p.endsWith("/")));
  let base = 0;
  const editsOf = new Map<number, number[]>(); // test index -> kept edit indexes it re-ran on
  for (const [ti, t] of tests.entries()) {
    if (t.closure.size === 0 && t.reach.size === 0) continue;
    for (const [ei, e] of kept.entries()) {
      if (rerun(t, e.paths, t.reach)) {
        base += t.seconds;
        (editsOf.get(ti) ?? editsOf.set(ti, []).get(ti)!).push(ei);
      }
    }
  }
  const t6 = clock();

  /** A cut's saved seconds: raw, and with the coverage refinement split into kept-as-called and unknown. */
  function evaluate(cut: { edge?: (from: P, to: P) => boolean; envEdge?: (from: P, to: P) => boolean; declared?: string; touches: (t: T) => boolean }) {
    let saved = 0, savedUncalled = 0, savedNoRecord = 0, tests_ = 0;
    for (const [ti, t] of tests.entries()) {
      const edits = editsOf.get(ti);
      if (edits === undefined || !cut.touches(t)) continue;
      const ir = cut.edge && t.imports ? reach(t.imports, [t.path], cut.edge) : t.importReach;
      const er = cut.envEdge && t.env ? reach(t.env.imports, t.env.roots, cut.envEdge) : t.envReach;
      const lost = new Set<P>();
      for (const p of t.reach) {
        if (t.protect.has(p)) continue;
        const dec = t.declared.get(p);
        if (dec !== undefined && dec !== cut.declared) continue;
        const viaImport = t.importReach.has(p), viaEnv = t.envReach.has(p);
        const inClosureOther = t.closure.has(p) && !viaImport && dec === undefined; // listings, unwalked, observed-only
        const inEnvOther = (t.env?.files ?? []).includes(p) && !viaEnv;
        if (inClosureOther || inEnvOther) continue;
        const still = (viaImport && ir.has(p)) || (viaEnv && er.has(p)) || (dec !== undefined && dec !== cut.declared);
        if (!still) lost.add(p);
      }
      if (lost.size === 0) continue;
      const reach2 = new Set([...t.reach].filter((p) => !lost.has(p)));
      let touched = false;
      for (const ei of edits) {
        const e = kept[ei]!;
        if (rerun(t, e.paths, reach2)) continue;
        touched = true;
        saved += t.seconds;
        const c = cov.get(t.path);
        const lostHere = e.paths.filter((p) => lost.has(p));
        if (c === undefined) savedNoRecord += t.seconds;
        else if (!lostHere.some((p) => c.called.has(p))) savedUncalled += t.seconds;
      }
      if (touched) tests_++;
    }
    return { saved: Math.round(saved), savedUncalled: Math.round(savedUncalled), savedNoRecord: Math.round(savedNoRecord), testFiles: tests_ };
  }

  // Next hops of each gateway on the chains of the pairs it groups (as `groupOf` groups them).
  const hops = new Map<string, Set<string>>();
  const addHop = (key: string, edge: string) => (hops.get(key) ?? hops.set(key, new Set()).get(key)!).add(edge);
  for (const t of tests) for (const pair of t.pairs.values()) {
    if (pair.kind === "setup") { const [r, n] = pair.chain; if (r && n) addHop(`setup\0${r}`, `${r}\0${n}`); }
    else if ((pair.kind === "test helper" || pair.kind === "barrel" || pair.kind === "transitive") && pair.gateway) {
      const at = pair.chain.indexOf(pair.gateway);
      const n = pair.chain[at + 1];
      if (n) addHop(`${pair.kind}\0${pair.gateway}`, `${pair.gateway}\0${n}`);
    }
  }
  const t7 = clock();
  const rows = [];
  const cutTimes: number[] = [];
  for (const g of gateways.filter((g) => !["runtime read", "child process"].includes(g.kind)).slice(0, TOP)) {
    const key = `${g.kind}\0${g.gateway}`;
    const c0 = clock();
    let edge, node;
    if (g.kind === "declared input") {
      const decl = `${g.declared?.tests ?? ""}\0${g.declared?.input}`;
      edge = evaluate({ declared: decl, touches: (t) => [...t.declared.values()].includes(decl) });
    } else if (g.kind === "setup") {
      const es = hops.get(key) ?? new Set();
      edge = evaluate({ envEdge: (f, to) => es.has(`${f}\0${to}`), touches: (t) => t.envReach.has(g.gateway) });
      node = evaluate({ envEdge: (f) => f === g.gateway, touches: (t) => t.envReach.has(g.gateway) });
    } else {
      const es = hops.get(key) ?? new Set();
      edge = evaluate({ edge: (f, to) => es.has(`${f}\0${to}`), touches: (t) => t.importReach.has(g.gateway) });
      node = evaluate({ edge: (f) => f === g.gateway, touches: (t) => t.importReach.has(g.gateway) });
    }
    cutTimes.push(clock() - c0);
    rows.push({ kind: g.kind, gateway: g.gateway, claimed: Math.round(g.editSeconds), claimedShare: g.editShare, hops: (hops.get(key) ?? new Set()).size, edges: [...(hops.get(key) ?? [])].slice(0, 8).map((e) => e.replace("\0", " -> ")), edgeCut: edge, nodeCut: node ?? null });
  }
  // The three gateways whose edge cut saves most, alone and together (savings are not additive).
  const best = rows.filter((r) => r.kind !== "declared input").sort((a, b) => b.edgeCut.saved - a.edgeCut.saved).slice(0, 3);
  const edgeSets = best.map((r) => hops.get(`${r.kind}\0${r.gateway}`) ?? new Set<string>());
  const setupRoots = best.filter((r) => r.kind === "setup").map((r) => r.gateway);
  const combined = evaluate({
    edge: (f, to) => edgeSets.some((es) => es.has(`${f}\0${to}`)),
    envEdge: (f, to) => edgeSets.some((es) => es.has(`${f}\0${to}`)),
    touches: (t) => best.some((r) => t.importReach.has(r.gateway) || t.envReach.has(r.gateway)) || setupRoots.length > 0,
  });
  // Rank agreement: Spearman's rho between claimed seconds and edge-cut savings over the rows.
  const rank = (xs: number[]) => { const o = xs.map((x, i) => [x, i] as const).sort((a, b) => b[0] - a[0]); const r = new Array(xs.length); o.forEach(([, i], k) => (r[i] = k)); return r as number[]; };
  const rc = rank(rows.map((r) => r.claimed)), rs = rank(rows.map((r) => r.edgeCut.saved));
  const n = rows.length;
  const rho = 1 - (6 * rc.reduce((s, x, i) => s + (x - rs[i]!) ** 2, 0)) / (n * (n * n - 1));
  const sum = (f: (r: (typeof rows)[number]) => number) => Math.round(rows.reduce((s, r) => s + f(r), 0));
  // Per path kind: every gateway of that kind cut at once (edge cut), against the sum of their claims.
  const byKind: Record<string, { gateways: number; claimed: number; cut: ReturnType<typeof evaluate> }> = {};
  for (const kind of ["barrel", "test helper", "transitive", "setup"] as const) {
    const all = gateways.filter((g) => g.kind === kind);
    const es = new Set<string>(all.flatMap((g) => [...(hops.get(`${kind}\0${g.gateway}`) ?? [])]));
    const nodes = new Set(all.map((g) => g.gateway));
    byKind[kind] = {
      gateways: all.length,
      claimed: Math.round(all.reduce((a, g) => a + g.editSeconds, 0)),
      cut: evaluate({
        edge: kind === "setup" ? undefined : (f, to) => es.has(`${f}\0${to}`),
        envEdge: kind === "setup" ? (f, to) => es.has(`${f}\0${to}`) : undefined,
        touches: (t) => [...nodes].some((n) => t.importReach.has(n) || t.envReach.has(n)),
      }),
    };
  }
  return {
    byKind,
    best: best.map((r) => r.gateway), combined, rho,
    totals: { claimed: sum((r) => r.claimed), edgeSaved: sum((r) => r.edgeCut.saved), edgeUncalled: sum((r) => r.edgeCut.savedUncalled) },
    load1: load[0], load5: load[1], suite: suite.length, kept: kept.length, rerunSeconds: Math.round(analysis.rerunSeconds), baseCheck: Math.round(base),
    coverageRecords: cov.size,
    ms: { readSnapshot: Math.round(t1 - t0), analyze: Math.round(t2 - t1), gateways: Math.round(t3 - t2), staleCoverage: Math.round(t4 - t3), perTestReach: Math.round(t5 - t4), baseRerun: Math.round(t6 - t5), hops: Math.round(t7 - t6), cutMedian: Math.round(cutTimes.sort((a, b) => a - b)[Math.floor(cutTimes.length / 2)] ?? 0) },
    rows,
  };
});
writeFileSync(out, `${JSON.stringify(result, null, 1)}\n`);
console.log(JSON.stringify({ ...result, rows: result.rows.length }));
