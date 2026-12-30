import { spawn } from "node:child_process";
import { appendFileSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, renameSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, posix } from "node:path";
import { createInterface } from "node:readline";
import { it } from "vitest";
import { WorktreePaths } from "../../src/core/fs/worktree-paths.js";
import type { RunnerClosure } from "../../src/core/types/runner.js";
import { VitestAdapter } from "../../src/runners/vitest/adapter.js";
import { loadVitest } from "../../src/runners/vitest/load.js";
import { chance, content, EXTS, make as project, NAMES, pick, somePath } from "./gen.js";

const say = (o: unknown) => appendFileSync(process.env.FUZZ_OUT as string, `FUZZ ${JSON.stringify(o)}\n`);

const child = spawn(process.env.JUDGE as string, ["judges", "--ignored", "--nocapture"], { stdio: ["pipe", "pipe", "inherit"] });
const answers: ((l: string) => void)[] = [];
createInterface({ input: child.stdout }).on("line", (l) => { const at = l.indexOf("JUDGED "); if (at >= 0) answers.shift()?.(l.slice(at + 7)); });
const judge = (q: object) => new Promise<string>((r) => { answers.push(r); child.stdin.write(`${JSON.stringify(q)}\n`); });

const text = (l: RunnerClosure) => JSON.stringify({ ...l, paths: [...l.paths].sort(),
  imports: [...(l.imports ?? [])].map((i) => JSON.stringify(i)).sort(),
  packages: l.packages && { imports: l.packages.imports.map((i) => JSON.stringify(i)).sort(), builtins: [...l.packages.builtins].sort() },
  globs: ((l as { globs?: unknown[] }).globs ?? []).map((g) => JSON.stringify(g)).sort() });

it("compares", { timeout: 1_500_000 }, async () => {
  const end = Date.now() + Number(process.env.FUZZ_SECONDS ?? 200) * 1000;
  const sum = { projects: 0, steps: 0, compared: 0, kept: 0, keptAll: 0, changed: 0, undecided: 0, WRONG: 0, quiet: 0, hostStale: 0, vain: 0, vainAsked: 0, VAINWRONG: 0, noSettings: 0, ownWalk: 0, HEARD: 0, MORE: 0, threw: 0 };
  let shown = 0;
  while (Date.now() < end) {
    const root = realpathSync(mkdtempSync(join(tmpdir(), "fz-")));
    try {
      const put = project(root);
      const paths = new WorktreePaths(root as never);
      const make = async () => new VitestAdapter(paths, await loadVitest(root as never), () => {});
      const adapter = await make();
      const read = async (a: VitestAdapter) => {
        const files = (await a.testFiles()).toSorted((x, y) => (x.path < y.path ? -1 : 1));
        return Promise.all(files.map((f) => a.closure(f)));
      };
      const some = () => new Promise((ok) => setTimeout(ok, 70));
      await some();
      let since = BigInt(Date.now()) * 1_000_000n - 50_000_000n;
      let lists = await read(adapter);
      await some();
      const environments = await adapter.environment();
      if (!(environments[0] as { walks?: unknown }).walks) sum.noSettings++;
      sum.projects++;
      for (let step = 0; step < 14 && Date.now() < end; step++) {
        const added: string[] = [];
        const isFile = (p: string) => { try { return lstatSync(join(root, p)).isFile(); } catch { return false; } };
        const inputs = [...new Set(lists.flatMap((l) => l.paths as string[]))].filter(isFile);
        // Of these nobody hears: Git ignores them.
        const quiet: string[] = [];
        for (let n = pick([1, 1, 1, 2, 3]); n > 0; n--) {
          // Often one that a list asked for, or beside one of it.
          let p = somePath();
          if (chance(0.5)) {
            const near = pick((pick(lists).paths as string[]).filter((x) => !/^(t|__snap)/.test(x) && !x.endsWith("package.json")).concat(p));
            p = chance(0.35) ? near : chance(0.2) ? near.replace(/(\.[cm]?jsx?)?(\.[a-z]+)?$/, pick(EXTS)) : chance(0.6) ? near.replace(/(\.[a-z]+)?$/, pick(EXTS)) : chance(0.5) ? `${near.replace(/\.[a-z]+$/, "")}/${pick(NAMES)}.ts` : posix.dirname(near) === "." ? p : `${posix.dirname(near)}${pick([".ts", ".js"])}`;
          }
          const at = join(root, p);
          try { if (lstatSync(at, { throwIfNoEntry: false }) === undefined) { put(p, content(p)); (added.length > 0 && chance(0.5) ? quiet : added).push(paths.toRelative(realpathSync(at) as never) as string); } } catch {}
        }
        if (added.length === 0) continue;
        for (let n = pick([0, 0, 1, 2]); n > 0; n--) {
          const near = pick((pick(lists).paths as string[]).filter((x) => !/^(t|__snap)/.test(x) && !x.endsWith("package.json")).concat(somePath()));
          const p = chance(0.4) ? near.replace(/(\.[a-z]+)?$/, pick(EXTS)) : chance(0.3) ? `${near.replace(/\.[a-z]+$/, "")}/${pick(NAMES)}.ts` : somePath();
          const [at, to] = [join(root, near), join(root, p)];
          try {
            if (lstatSync(to, { throwIfNoEntry: false }) === undefined) {
              if (chance(0.35) && lstatSync(at, { throwIfNoEntry: false })) { mkdirSync(dirname(to), { recursive: true }); renameSync(at, to); quiet.push(`${near} -> ${p}`); }
              else { put(p, content(p)); quiet.push(p); }
            } else if (chance(0.5) && lstatSync(to).isFile() && !added.includes(p)) { rmSync(to); quiet.push(`-${p}`); }
          } catch {}
        }
        if (quiet.length > 0) sum.quiet++;
        sum.steps++;
        const said = await judge({ root, added, since: String(since), environments, closures: lists });
        const ended = said === "null" ? null : new Set(said.split("|"));
        const before = lists;
        await adapter.invalidate(added.map((path) => ({ path: path as never, kind: "add" as const })));
        await some();
        const next = BigInt(Date.now()) * 1_000_000n - 50_000_000n;
        lists = await read(adapter);
        await some();
        since = next;
        if (ended === null) sum.undecided += lists.length;
        else {
          if (ended.size === 0 || said === "") sum.keptAll++;
          const vain: [RunnerClosure, string[]][] = [];
          lists.forEach((l, n) => {
            const was = before[n] as RunnerClosure;
            sum.compared++;
            if ((was as { ownWalk?: boolean }).ownWalk) sum.ownWalk++;
            const other = text(l) !== text(was);
            if (other) sum.changed++;
            if (ended.has(l.testFile.path)) return;
            sum.kept++;
            if (!other) return;
            // Only names that were looked for in vain differ: the same modules, and
            // the same files that are there. A file at a new one has to end it.
            const there = (p: string) => existsSync(join(root, p)) && lstatSync(join(root, p)).isFile();
            const real = (c: RunnerClosure) => text({ ...c, paths: (c.paths as string[]).filter(there), imports: (c.imports ?? []).map((i) => {
              const v = i as unknown as { static: string[]; dynamic: string[] }; return { ...i, static: v.static.filter(there), dynamic: v.dynamic.filter(there) }; }) } as never);
            // A `require` of a folder with no entry says "module" as well: it can load
            // anything. The older list said more, so it is asked like the others.
            const [older, newer] = [was.packages?.builtins ?? [], l.packages?.builtins ?? []];
            const more = older.length > newer.length && newer.every((b) => older.includes(b));
            const alike = more ? ({ ...was, packages: { ...was.packages, builtins: newer } } as RunnerClosure) : was;
            if (more && real(l) === real(alike)) { sum.MORE++; if (shown++ < 12) say({ MORE: l.testFile.path, added, quiet, came: (l.paths as string[]).filter((p) => !(was.paths as string[]).includes(p)).slice(0, 8) }); }
            if (real(l) === real(alike)) {
              sum.vain++; vain.push([was, (l.paths as string[]).filter((p) => !(was.paths as string[]).includes(p) && !there(p))]); return;
            }
            // The engine hears itself of an input that goes, and ends all lists then.
            const went = inputs.filter((p) => !isFile(p));
            if (went.length > 0) sum.HEARD++; else sum.WRONG++;
            if (shown++ < 12) {
              const diff = (a: readonly string[], b: readonly string[]) => a.filter((x) => !b.includes(x)).slice(0, 6);
              say({ [went.length > 0 ? "HEARD" : "WRONG"]: l.testFile.path, went: went.slice(0, 6), added, quiet, gone: diff(was.paths, l.paths), came: diff(l.paths, was.paths),
                packages: [was.packages, l.packages], own: (l as { ownWalk?: boolean }).ownWalk,
                imports: (l.imports ?? []).filter((i) => !(was.imports ?? []).some((j) => JSON.stringify(i) === JSON.stringify(j))),
                sources: Object.fromEntries((was.paths as string[]).filter((p) => existsSync(join(root, p)) && lstatSync(join(root, p)).isFile()).slice(0, 12).map((p) => [p, readFileSync(join(root, p), "utf8").slice(0, 400)])),
                manifest: existsSync(join(root, "packages/p/package.json")) ? readFileSync(join(root, "packages/p/package.json"), "utf8") : null, src: (existsSync(join(root, "src")) ? readdirSync(join(root, "src"), { withFileTypes: true }) : []).map((e) => e.name + (e.isSymbolicLink() ? "@" : e.isDirectory() ? "/" : "")) });
            }
          });
          for (const [was, names] of vain.slice(0, 4)) for (const name of names.slice(0, 4)) {
            await some();
            const at = join(root, name); const then = BigInt(Date.now()) * 1_000_000n;
            await some();
            let made: string | undefined;
            try { if (lstatSync(at, { throwIfNoEntry: false }) !== undefined) continue; made = mkdirSync(dirname(at), { recursive: true }); writeFileSync(at, "export default 1;"); } catch { continue; }
            const said = await judge({ root, added: [name], since: String(then), environments, closures: [was] });
            sum.vainAsked++;
            if (said !== "null" && !said.split("|").includes(was.testFile.path as string)) { sum.VAINWRONG++; say({ VAINWRONG: was.testFile.path, name, paths: was.paths }); }
            rmSync(made ?? at, { recursive: true });
          }
          if (vain.length > 0) { await some(); since = BigInt(Date.now()) * 1_000_000n - 50_000_000n; }
        }
      }
      const fresh = await make();
      const again = await read(fresh);
      sum.hostStale += again.filter((l, n) => text(l) !== text(lists[n] as RunnerClosure)).length;
      await fresh.close();
      await adapter.close();
    } catch (e) {
      if (sum.threw++ < 3) say({ threw: String((e as Error).stack).slice(0, 700) });
    }
    rmSync(root, { recursive: true, force: true });
  }
  say(sum);
  child.stdin.end();
});
