import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, extname, join } from "node:path";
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
  // The engine's own rule, in a release build.
  const child = spawn(process.env.JUDGE as string, ["judges_time", "--ignored", "--nocapture"], { stdio: ["pipe", "pipe", "inherit"] });
  const answers: ((l: string) => void)[] = [];
  createInterface({ input: child.stdout }).on("line", (l) => { const at = l.indexOf("JUDGED "); if (at >= 0) answers.shift()?.(l.slice(at + 7)); });
  const judge = (news: string[], since: string) => new Promise<{ ms: number[]; ended: string[] | null }>((r) => {
    answers.push((l) => r(JSON.parse(l)));
    child.stdin.write(`${JSON.stringify({ root, added: news, since, environments: envs, closures: lists })}\n`);
  });
  const text = (l: RunnerClosure) => JSON.stringify({ ...l, imports: [...(l.imports ?? [])].sort((a, b) => (a.path < b.path ? -1 : 1)),
    packages: l.packages && { ...l.packages, imports: l.packages.imports.map((i) => JSON.stringify(i)).sort() },
    globs: [...((l as { globs?: { path: string }[] }).globs ?? [])].map((g) => JSON.stringify(g)).sort() });
  say({ own: lists.filter((l) => (l as { ownWalk?: boolean }).ownWalk).length, manifestsWithPattern: "see below" });
  const some = () => new Promise((ok) => setTimeout(ok, 100));
  await some();
  const now = () => String(BigInt(Date.now()) * 1_000_000n);
  const nothing = await judge([], now());
  say({ nothingAnnounced: nothing.ms, ended: nothing.ended?.length ?? null });
  for (const path of added) {
    const [open, quiet] = path.split("!").map((p) => p.split("+").filter(Boolean)) as [string[], string[] | undefined];
    const since = now();
    await some();
    for (const p of [...open, ...(quiet ?? [])]) {
      const abs = join(root, p);
      if (existsSync(abs)) throw new Error(p);
      mkdirSync(dirname(abs), { recursive: true });
      writeFileSync(abs, extname(abs) === ".md" ? "# x\n" : "export const probe = 1;\n");
    }
    const said = await judge(open, since);
    const ended = said.ended === null ? null : new Set(said.ended);
    const before = lists.map(text);
    await adapter.invalidate(open.map((p) => ({ path: p as never, kind: "add" as const })));
    const had = lists;
    [lists, ms] = await read();
    const other = lists.flatMap((l, n) => (text(l) === before[n] ? [] : [n]));
    const wrong = other.filter((n) => ended !== null && !ended.has((had[n] as RunnerClosure).testFile.path));
    say({ path, lists: lists.length, kept: ended === null ? 0 : lists.length - ended.size, judgeMs: said.ms, againMs: ms, changed: other.length, WRONG: wrong.length,
      some: wrong.slice(0, 3).map((n) => files[n]?.path) });
    for (const p of [...open, ...(quiet ?? [])]) rmSync(join(root, p));
    await adapter.invalidate(open.map((p) => ({ path: p as never, kind: "delete" as const })));
    [lists] = await read();
    await some();
  }
  child.stdin.end();
  await adapter.close();
});
