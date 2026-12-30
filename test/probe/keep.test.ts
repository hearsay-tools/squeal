import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, extname, isAbsolute, join } from "node:path";
import { it } from "vitest";
import type { Vitest } from "vitest/node";
import { WorktreePaths } from "../../src/core/fs/worktree-paths.js";
import type { RunnerClosure } from "../../src/core/types/runner.js";
import { VitestAdapter } from "../../src/runners/vitest/adapter.js";
import { AskedImports } from "../../src/runners/vitest/asked-imports.js";
import { expandsFromDisk } from "../../src/runners/vitest/dynamic.js";
import { loadVitest, type VitestNode } from "../../src/runners/vitest/load.js";
import { moduleSpecifiers } from "../../src/runners/vitest/resolution-inputs.js";
import { sourceLoads } from "../../src/runners/vitest/loads.js";
import { cachedTransform, staleTransforms } from "../../src/runners/vitest/stale.js";

// How many lists a plain new source file would keep, and whether those are what a new reading gives.
const root = process.env.PROBE_ROOT ?? "";
const added = (process.env.PROBE_FILES ?? "").split(" ");
const exclude = JSON.parse(process.env.PROBE_EXCLUDE ?? "[]") as string[];
const say = (o: unknown) => console.log(`KEEP ${JSON.stringify(o)}`);

it("counts", { timeout: 1_500_000 }, async () => {
  const paths = new WorktreePaths(root as never);
  const node = await loadVitest(root as never);
  let instance: Vitest | null = null;
  const asked = new AskedImports(paths);
  const createVitest = async (...args: unknown[]) => {
    instance = await (node.createVitest as (...a: unknown[]) => Promise<Vitest>)(...args);
    asked.attach(instance);
    return instance;
  };
  const adapter = new VitestAdapter(
    paths,
    { ...node, createVitest } as unknown as VitestNode,
    (t) => say({ note: t }),
    undefined, undefined, undefined, undefined, undefined,
    () => exclude,
  );
  const files = await adapter.testFiles();
  const read = async (): Promise<[RunnerClosure[], number]> => {
    const at = Date.now();
    const out: RunnerClosure[] = [];
    let n = 0;
    await Promise.all(Array.from({ length: 32 }, async () => {
      while (n < files.length) {
        const i = n++;
        out[i] = await adapter.closure(files[i] as never);
      }
    }));
    return [out, Date.now() - at];
  };
  let [lists, ms] = await read();
  const vitest = instance as unknown as Vitest;
  say({ files: files.length, ms, projects: vitest.projects.map((p) => p.name),
    modules: Math.round(lists.reduce((n, l) => n + (l.imports?.length ?? 0), 0) / lists.length) });
  const graphs = vitest.projects.flatMap((p) => Object.values(p.vite.environments).map((e) => e.moduleGraph));
  const rel = (f: string) => (isAbsolute(f) && paths.isProjectFile(f as never) ? paths.toRelative(f as never) : null);
  /** The nearest project files that import a module no list names. */
  const importers = (file: string): Set<string> => {
    const seen = new Set<object>();
    const out = new Set<string>();
    const go = (m: { file: string | null; id: string | null; importers: Set<never> }) => {
      if (seen.has(m)) return;
      seen.add(m);
      const own = m.file === null ? null : rel(m.file);
      if (own !== null && m.file !== file && existsSync(m.file as string)) out.add(own);
      else for (const i of m.importers) go(i);
    };
    for (const g of graphs) for (const m of g.getModulesByFile(file) ?? []) go(m as never);
    return out;
  };
  const required = new Set<string>();
  const unread = new Set<string>();
  const scan = () => {
    required.clear();
    unread.clear();
    const known = new Set<string>();
    for (const l of lists) for (const i of l.imports ?? []) known.add(i.path);
    const all = new Set(lists.flatMap((l) => l.paths as string[]));
    for (const p of all) {
      const abs = join(root, p);
      if (!existsSync(abs) || !/\.[cm]?[jt]sx?$/.test(p)) continue;
      if (!known.has(p)) unread.add(p);
      else if (sourceLoads(readFileSync(abs, "utf8")).requires.some((r) => r.startsWith("."))) required.add(p);
    }
  };
  scan();
  say({ required: required.size, unread: unread.size, unreadSome: [...unread].slice(0, 8), requiredSome: [...required].slice(0, 8) });
  /** Which fields of a list differ, how often, and one sample of each. */
  const differs = (a: RunnerClosure[], b: RunnerClosure[], only: number[]) => {
    const fields: Record<string, [number, unknown]> = {};
    for (const n of only) {
      const [x, y] = [a[n], b[n]] as unknown as Record<string, unknown>[];
      for (const k of new Set([...Object.keys(x as object), ...Object.keys(y as object)])) {
        const [u, v] = [x?.[k], y?.[k]];
        if (JSON.stringify(u) === JSON.stringify(v)) continue;
        const list = (w: unknown) => new Set((Array.isArray(w) ? w : [w]).map((i) => JSON.stringify(i)));
        const [us, vs] = [list(u), list(v)];
        const gone = [...us].filter((i) => !vs.has(i));
        const came = [...vs].filter((i) => !us.has(i));
        const name = `${k}${gone.length + came.length === 0 ? " (order only)" : ""}`;
        const had = fields[name];
        fields[name] = [(had?.[0] ?? 0) + 1, had?.[1] ?? { file: files[n]?.path, gone: gone.slice(0, 2), came: came.slice(0, 2) }];
      }
    }
    return fields;
  };
  // In any order: the runner walks files side by side (032-926).
  const text = (l: RunnerClosure) => JSON.stringify({ ...l, imports: [...(l.imports ?? [])].sort((a, b) => (a.path < b.path ? -1 : 1)) });
  for (let control = 0; control < 2; control++) {
    const was = lists;
    [lists, ms] = await read();
    const other = lists.flatMap((l, n) => (text(l) === text(was[n] as RunnerClosure) ? [] : [n]));
    say({ control, ms, changed: other.length, differs: differs(was, lists, other) });
  }
  for (const path of added) {
    const abs = join(root, path);
    mkdirSync(dirname(abs), { recursive: true });
    writeFileSync(abs, extname(abs) === ".md" ? "# x\n" : "export const probe = 1;\n");
    const t0 = Date.now();
    const stale = staleTransforms(vitest, [abs as never], []);
    const t1 = Date.now();
    const moved = await asked.moved(vitest);
    const t2 = Date.now();
    const why = new Map<string, Set<string>>();
    const put = (k: string, p: string) => why.set(k, (why.get(k) ?? new Set()).add(p));
    const hidden = new Map<string, string>();
    for (const [f, by] of [...[...(stale ?? [])].map((f) => [f, "stale"]), ...[...moved].map((f) => [f, "moved"])] as [string, string][]) {
      const own = rel(f);
      const code = graphs.flatMap((g) => [...(g.getModulesByFile(f) ?? [])]).map((m) => cachedTransform(m as never)).find((c) => c !== null);
      const glob = by === "stale" && code !== undefined && expandsFromDisk(f as never, code as object);
      if (own !== null && existsSync(f)) put(glob ? "glob" : by, own);
      else {
        hidden.set(f, glob ? "expands" : by);
        for (const i of importers(f)) put("hidden", i);
      }
    }
    // A glob or a template import in the code itself, not in a comment or a string.
    for (const p of why.get("glob") ?? []) {
      const read = await moduleSpecifiers(join(root, p), readFileSync(join(root, p), "utf8"), node.parseAst);
      if (read === null || read.open) put("real glob", p);
    }
    for (const p of required) put("require", p);
    for (const p of unread) put("unread", p);
    const drop = new Map<number, string[]>();
    lists.forEach((l, n) => {
      const reasons = [...why].filter(([, set]) => (l.paths as string[]).some((p) => set.has(p))).map(([k]) => k);
      if (reasons.length > 0 || (l.paths as string[]).includes(path)) drop.set(n, reasons);
    });
    // With exact globs, and hidden modules at their importers: all, and without what Vite's own helpers reach.
    const reach = (names: string[]) => lists.filter((l) => !(l.paths as string[]).includes(path) &&
      !names.some((k) => (l.paths as string[]).some((p) => why.get(k)?.has(p)))).length;
    const others = [...why.keys()].filter((k) => k !== "glob");
    say({ path, keptWithRealGlobs: reach(others), alsoWithoutHelpers: reach(others.filter((k) => k !== "hidden")),
      realGlobs: [...(why.get("real glob") ?? [])].slice(0, 20) });
    const by: Record<string, number> = {};
    for (const r of drop.values()) for (const k of r) by[k] = (by[k] ?? 0) + 1;
    const only: Record<string, number> = {};
    for (const r of drop.values()) if (r.length === 1) only[r[0] as string] = (only[r[0] as string] ?? 0) + 1;
    const old = lists;
    const before = lists.map(text);
    const t3 = Date.now();
    const reply = await adapter.invalidate([{ path: path as never, kind: "add" }]);
    const t4 = Date.now();
    let again: number;
    [lists, again] = await read();
    const other = lists.flatMap((l, n) => (text(l) === before[n] ? [] : [n]));
    const wrong = other.filter((n) => !drop.has(n));
    say({ path, lists: lists.length, kept: lists.length - drop.size, keptIfHiddenDropsAll: hidden.size > 0 ? 0 : lists.length - drop.size,
      by, only, modules: Object.fromEntries([...why].map(([k, s]) => [k, [s.size, [...s].slice(0, 6)]])),
      hidden: [hidden.size, [...hidden].slice(0, 10).map(([f, k]) => [f.replace(root, "."), k])],
      changed: other.length, keptButChanged: wrong.length, wrong: differs(old, lists, wrong), droppedAndChanged: differs(old, lists, other.filter((n) => drop.has(n))),
      ms: { stale: t1 - t0, moved: t2 - t1, invalidate: t4 - t3, again }, reply });
    rmSync(abs);
    await adapter.invalidate([{ path: path as never, kind: "delete" }]);
    [lists] = await read();
    scan();
  }
  await adapter.close();
});
