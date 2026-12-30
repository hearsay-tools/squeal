import { existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { dirname, extname, join, posix } from "node:path";
import { it } from "vitest";
import type { Vitest } from "vitest/node";
import { WorktreePaths } from "../../src/core/fs/worktree-paths.js";
import type { RunnerClosure } from "../../src/core/types/runner.js";
import { VitestAdapter } from "../../src/runners/vitest/adapter.js";
import { loadVitest, type VitestNode } from "../../src/runners/vitest/load.js";

// How many lists a plain new source file would keep, and whether those are what a new reading gives.
const root = process.env.PROBE_ROOT ?? "";
const added = (process.env.PROBE_FILES ?? "").split(" ");
const exclude = JSON.parse(process.env.PROBE_EXCLUDE ?? "[]") as string[];
const say = (o: unknown) => console.log(`KEEP ${JSON.stringify(o)}`);

it("counts", { timeout: 1_500_000 }, async () => {
  const paths = new WorktreePaths(root as never);
  const node = await loadVitest(root as never);
  let instance: Vitest | null = null;
  const createVitest = async (...args: unknown[]) => {
    instance = await (node.createVitest as (...a: unknown[]) => Promise<Vitest>)(...args);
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

  // What each project says of its walks, and which plugins it has.
  const envs = await adapter.environment();
  const walks = new Map(envs.map((e) => [e.project, (e as { walks?: { targets: string[]; folders: string[] } }).walks]));
  for (const p of vitest.projects) say({ project: p.name, walks: walks.get(p.name) !== undefined,
    plugins: walks.get(p.name) ? undefined : p.vite.config.plugins.map((x) => x.name).filter((n) => !/^(vite|vitest|builtin):/.test(n)),
    tsconfigPaths: p.vite.config.resolve.tsconfigPaths, symlinks: p.vite.config.resolve.preserveSymlinks });
  const parent = (p: string) => (p.includes("/") ? posix.dirname(p) : "");
  const stem = (n: string) => (n.lastIndexOf(".") > 0 ? n.slice(0, n.lastIndexOf(".")) : n);
  const installed = new Map<string, boolean>();
  const isInstalled = (from: string, name: string): boolean => {
    for (let d = from; ; d = parent(d)) {
      const key = `${d} ${name}`;
      const at = join(root, d, "node_modules", name);
      let is = installed.get(key);
      if (is === undefined && existsSync(at)) installed.set(key, (is = realpathSync(at).includes("/node_modules/")));
      if (is !== undefined) return is;
      if (d === "") return false;
    }
  };
  const targetsOf = new Map<string, string[] | null>();
  const leaves = (v: unknown, star: boolean, out: string[]): boolean => {
    if (typeof v === "string") { if (!star && !v.includes("*") && !v.startsWith("#")) out.push(v); return true; }
    if (v === null || typeof v !== "object") return true;
    if (star) return false;
    return Object.entries(v).every(([k, x]) => leaves(x, !Array.isArray(v) && k.includes("*"), out));
  };
  const targets = (dir: string): string[] | null => {
    let known = targetsOf.get(dir);
    if (known === undefined) {
      known = [];
      try {
        const json = JSON.parse(readFileSync(join(root, dir, "package.json"), "utf8"));
        const found: string[] = [];
        const ok = ["main", "module", "exports", "imports", "browser", "source"].every((f) => leaves(json[f], false, found));
        known = ok ? found.map((t) => posix.join(dir, t)) : null;
      } catch {}
      targetsOf.set(dir, known);
    }
    return known;
  };
  /** Why a list goes for these new paths, or null. */
  const judge = (news: string[]) => {
    const near = new Map<string, Set<string>>();
    const put = (p: string) => {
      const l = posix.basename(p).toLowerCase();
      const set = near.get(parent(p)) ?? new Set();
      near.set(parent(p), set.add(l).add(stem(l)));
    };
    for (const p of news) {
      put(p);
      for (let d = parent(p); d !== "" && readdirSync(join(root, d)).length === 1; d = parent(d)) put(d);
    }
    const inside = new Set(news.filter((p) => stem(posix.basename(p).toLowerCase()) === "index").map(parent));
    const isNear = (p: string) => {
      const set = near.get(parent(p));
      const l = posix.basename(p).toLowerCase();
      return set !== undefined && (set.has(l) || set.has(stem(l)));
    };
    const dirs = new Map<string, string | null>();
    const dirWhy = (d: string): string | null => {
      if (dirs.has(d)) return dirs.get(d) as string | null;
      let why: string | null = d === "" ? null : dirWhy(parent(d));
      if (why === null && d !== "" && isNear(d)) why = "folder";
      if (why === null && d !== "" && existsSync(join(root, d)) && lstatSync(join(root, d)).isSymbolicLink()) why = "link";
      const t = targets(d);
      if (why === null && t === null) why = "pattern of a manifest";
      if (why === null && t?.some(isNear)) why = "manifest";
      dirs.set(d, why);
      return why;
    };
    const insideNear = (p: string) => [...inside].some((d) => {
      const [a, b] = [posix.basename(p).toLowerCase(), posix.basename(d).toLowerCase()];
      return parent(p) === parent(d) && (a === b || stem(a) === b || stem(a) === stem(b));
    });
    return (l: RunnerClosure): string | null => {
      const w = walks.get(l.testFile.project);
      if (w === undefined) return "no settings";
      if ((l as { ownWalk?: boolean }).ownWalk) return (l as { globs?: unknown[] }).globs ? "globs" : "lost";
      if (w.folders.some((f) => news.some((p) => p.startsWith(`${f}/`)))) return "served";
      if (w.targets.some(isNear)) return "alias";
      const bad = (l.packages?.imports ?? []).find((i) => !isInstalled(i.from, (i as { name: string }).name));
      if (bad) return `package ${(bad as { name: string }).name}`;
      for (const p of l.paths as string[]) {
        if (isNear(p)) return "near";
        if (insideNear(p)) return "index";
        const why = dirWhy(parent(p));
        if (why) return why;
      }
      return null;
    };
  };
  const text = (l: RunnerClosure) => JSON.stringify({ ...l, imports: [...(l.imports ?? [])].sort((a, b) => (a.path < b.path ? -1 : 1)),
    packages: l.packages && { ...l.packages, imports: l.packages.imports.map((i) => JSON.stringify(i)).sort() },
    globs: [...((l as { globs?: { path: string }[] }).globs ?? [])].map((g) => JSON.stringify(g)).sort() });
  say({ own: lists.filter((l) => (l as { ownWalk?: boolean }).ownWalk).length, manifestsWithPattern: "see below" });
  for (const path of added) {
    const news = path.split("+");
    for (const p of news) {
      const abs = join(root, p);
      if (existsSync(abs)) throw new Error(p);
      mkdirSync(dirname(abs), { recursive: true });
      writeFileSync(abs, extname(abs) === ".md" ? "# x\n" : "export const probe = 1;\n");
    }
    const t0 = Date.now();
    const why = lists.map(judge(news));
    const t1 = Date.now();
    const by: Record<string, number> = {};
    for (const w of why) by[w ?? "KEPT"] = (by[w ?? "KEPT"] ?? 0) + 1;
    const before = lists.map(text);
    const reply = await adapter.invalidate(news.map((p) => ({ path: p as never, kind: "add" as const })));
    [lists, ms] = await read();
    const other = lists.flatMap((l, n) => (text(l) === before[n] ? [] : [n]));
    const wrong = other.filter((n) => why[n] === null);
    say({ path, lists: lists.length, by, judgeMs: t1 - t0, againMs: ms, changed: other.length, WRONG: wrong.length,
      some: wrong.slice(0, 3).map((n) => files[n]?.path), patterns: [...targetsOf].filter(([, t]) => t === null).map(([d]) => d), reply });
    for (const p of news) rmSync(join(root, p));
    await adapter.invalidate(news.map((p) => ({ path: p as never, kind: "delete" as const })));
    [lists] = await read();
  }
  await adapter.close();
});
