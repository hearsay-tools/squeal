import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { StatementSync } from "node:sqlite";
import { describe, expect, it } from "vitest";
import { main } from "../../src/cli/main.js";
import { startCommand } from "../../src/cli/start.js";
import { statusSnapshotJson } from "../../src/cli/status-json.js";
import { socketPathFor } from "../../src/core/daemon/paths.js";
import { squealVersion } from "../../src/core/daemon/version.js";
import { formatStatus } from "../../src/core/status/format-status.js";
import { buildSnapshot, importsDetail } from "../../src/core/status/snapshot.js";
import { recordWorktreeEnvironments } from "../../src/core/store/environments.js";
import type { ImportsDetail, StatusSnapshot } from "../../src/core/types/status.js";
import type { Store } from "../../src/core/types/store.js";
import { closeFakeDaemons, fakeDaemon } from "../cli/fake-daemon.js";
import { type FakeRepo, fakeRepo, seedStore } from "./helpers.js";
import { descriptor, environments, type Row, writeImports } from "./import-batch-store.js";

/*
 * Row 018-84 (spec 018 D5 as amended 2026-12-07): how much of the imports a
 * status read reads. A read that names paths reads no import table; the
 * pathless default reads the newest import with a file here, for its one
 * line and D19's, and its `--json` carries no import; `--full` reads every
 * import, as before.
 */

const NOW = 10;

/** Import tables and the read that finds them, by the SQL a statement runs. */
const IMPORT_SQL = /\bimports\b|\bimport_(files|exported_files|identities|rekeys)\b|sqlite_master/;

/** `fn`, and how many of the statements it runs read an import table, by their SQL. */
function importStatements<T>(fn: () => T): { value: T; statements: number } {
  let statements = 0;
  const methods = ["all", "get", "run", "iterate"] as const;
  const originals = methods.map((m) => StatementSync.prototype[m]);
  const put = (m: (typeof methods)[number], value: unknown) =>
    Object.defineProperty(StatementSync.prototype, m, {
      configurable: true,
      writable: true,
      value,
    });
  methods.forEach((m, i) => {
    const original = originals[i] as (...args: unknown[]) => unknown;
    put(m, function (this: StatementSync, ...args: unknown[]) {
      if (IMPORT_SQL.test(this.sourceSQL)) statements++;
      return original.apply(this, args);
    });
  });
  try {
    const value = fn();
    return { value, statements };
  } finally {
    for (const [i, m] of methods.entries()) put(m, originals[i]);
  }
}

/** This worktree: `t/1` to `t/3` keyed here, on Node v24.22.1; CI's environment on Node v26. */
function worktree(): { repo: FakeRepo; store: Store } {
  const repo = fakeRepo();
  const store = seedStore(repo);
  recordWorktreeEnvironments(
    store,
    repo.mainId,
    [{ hash: "env-here", descriptor: descriptor("v24.22.1") }],
    1,
  );
  store.testFileKeys.upsertMany(
    ["t/1", "t/2", "t/3"].map((path) => ({
      worktreeId: repo.mainId,
      testFile: { project: "", path },
      key: `k-${path}`,
      revision: 1,
      pending: null,
    })),
  );
  environments(store, [["env-ci", "v26.13.0"]]);
  return { repo, store };
}

/** Import `n`: `t/1` at this worktree's key, `t/2` and `t/3` at CI's keys in CI's environment. */
function importOf(n: number, listed = true) {
  const stored: Row[] = listed
    ? [
        ["t/1", "k-t/1", "env-here"],
        ["t/2", `k2-${n}`, "env-ci"],
        ["t/3", `k3-${n}`, "env-ci"],
      ]
    : [["u/1", `ku-${n}`, "env-ci"]];
  return { id: `imp-${String(n).padStart(4, "0")}`, importedAt: 1000 + n, stored };
}

function read(store: Store, repo: FakeRepo, imports: ImportsDetail) {
  return importStatements(() => buildSnapshot(store, repo.main, NOW, { imports }));
}

const text = (s: StatusSnapshot) => formatStatus(s, NOW, "squeal");

describe("a status read reads only the imports its output needs (row 018-84)", () => {
  it("picks every import with --full, the newest without paths, none with paths", () => {
    expect(importsDetail(true, false)).toBe("all");
    expect(importsDetail(true, true)).toBe("all");
    expect(importsDetail(false, false)).toBe("newest");
    expect(importsDetail(false, true)).toBe("none");
  });

  it("a read that names paths runs no import statement and carries no import", () => {
    const { repo, store } = worktree();
    writeImports(
      store,
      [0, 1, 2].map((n) => importOf(n)),
    );

    const { value, statements } = read(store, repo, "none");

    expect(statements).toBe(0);
    expect(value.imports).toBeUndefined();
    expect(value.newestImport).toBeUndefined();
    expect(read(store, repo, "all").statements).toBeGreaterThan(0);
  });

  it("the default read takes the newest import alone, says what --full's first says, and its JSON has none", () => {
    const { repo, store } = worktree();
    writeImports(
      store,
      Array.from({ length: 300 }, (_, n) => importOf(n)),
    );
    const one = worktree();
    writeImports(one.store, [importOf(299)]);

    const newest = read(store, repo, "newest");
    const all = read(store, repo, "all").value;

    expect(newest.value.imports).toBeUndefined();
    expect(newest.value.newestImport).toEqual(all.imports?.[0]);
    expect(all.imports).toHaveLength(300);
    expect(all.newestImport).toBeUndefined();
    // The newest import is read alone: as many statements as a store with that import only.
    expect(newest.statements).toBe(read(one.store, one.repo, "newest").statements);
    // The default text's line is the same, and names the Node difference.
    expect(text(newest.value)).toBe(text(all));
    expect(text(newest.value)).toContain(
      "Imported results from CI run imp-0299 on o/r at cccccccc: 1 of 3 test files matches this worktree; the environment differs for 2 (Node v26.13.0 in the export, v24.22.1 here)",
    );
    const json = statusSnapshotJson(newest.value);
    expect(json).not.toHaveProperty("imports");
    expect(json).not.toHaveProperty("newestImport");
    expect(JSON.stringify(statusSnapshotJson(all))).toContain('"imports":[');
  });

  it("the default read finds an older import when the newest has no file here", () => {
    const { repo, store } = worktree();
    writeImports(store, [importOf(1), importOf(2), importOf(3, false), importOf(4, false)]);

    const newest = read(store, repo, "newest").value;
    const all = read(store, repo, "all").value;

    expect(newest.newestImport?.importId).toBe("imp-0002");
    expect(newest.newestImport).toEqual(all.imports?.[0]);
    expect(text(newest)).toBe(text(all));
  });

  it("with shared.ref and the newest import on another Node, D19 counts every import, as --full does", () => {
    const { repo, store } = worktree();
    writeFileSync(
      join(repo.main, "squeal.config.json"),
      JSON.stringify({ shared: { ref: "refs/squeal" } }),
    );
    writeImports(
      store,
      [0, 1, 2].map((n) => importOf(n)),
    );

    const newest = read(store, repo, "newest").value;
    const all = read(store, repo, "all").value;
    const named = read(store, repo, "none").value;

    expect(all.shared?.node?.imports).toBe(3);
    expect(newest.shared).toEqual(all.shared);
    expect(newest.imports).toBeUndefined();
    expect(text(newest)).toBe(text(all));
    expect(text(newest)).toContain("(3 imports differ only in Node)");
    // A read that names paths keeps the ref, but reads no import for its Node.
    expect(named.shared).toEqual({ ref: "refs/squeal" });
  });

  it("with shared.ref and the newest import on this Node, the default read takes it alone", () => {
    const { repo, store } = worktree();
    writeFileSync(
      join(repo.main, "squeal.config.json"),
      JSON.stringify({ shared: { ref: "refs/squeal" } }),
    );
    writeImports(store, [importOf(1)]);
    const same: Row[] = [
      ["t/1", "k-t/1", "env-here"],
      ["t/2", "k2-9", "env-here"],
    ];
    writeImports(store, [{ id: "imp-0009", importedAt: 2000, stored: same }]);
    const alone = worktree();
    writeFileSync(
      join(alone.repo.main, "squeal.config.json"),
      JSON.stringify({ shared: { ref: "refs/squeal" } }),
    );
    writeImports(alone.store, [{ id: "imp-0009", importedAt: 2000, stored: same }]);

    const newest = read(store, repo, "newest");

    expect(newest.value.shared).toEqual({ ref: "refs/squeal" });
    expect(newest.value.newestImport?.importId).toBe("imp-0009");
    expect(newest.statements).toBe(read(alone.store, alone.repo, "newest").statements);
  });

  it("squeal status --json carries no import, --full --json every one, and the text keeps its line", async () => {
    const { repo, store } = worktree();
    writeImports(
      store,
      [0, 1, 2].map((n) => importOf(n)),
    );
    store.close();
    const run = async (...args: string[]) => {
      const out: string[] = [];
      const io = {
        stdout: (t: string) => {
          out.push(t);
        },
        stderr: () => {},
        cwd: repo.main,
        env: {},
      };
      await main(["status", ...args], io);
      return out.join("");
    };

    const bare = JSON.parse(await run("--json")) as Record<string, unknown>;
    const full = JSON.parse(await run("--full", "--json")) as StatusSnapshot;

    expect(bare).not.toHaveProperty("imports");
    expect(bare).not.toHaveProperty("newestImport");
    expect(full.imports?.map((i) => i.importId)).toEqual(["imp-0002", "imp-0001", "imp-0000"]);
    expect(full).not.toHaveProperty("newestImport");
    expect(await run()).toContain("Imported results from CI run imp-0002");
    expect((await run("--full")).match(/^Imported: /gm)).toHaveLength(3);
  });

  it("an unrelated newest import loads only the newest matching older import, not all older rows (review 0.1.774 S1)", () => {
    const { repo, store } = worktree();
    const older = Array.from({ length: 50 }, (_, n) => importOf(n));
    const unrelated = {
      id: "imp-unrelated",
      importedAt: 5000,
      stored: [["other/file.test.ts", "k-other", "env-ci"]] as Row[],
    };
    writeImports(store, [...older, unrelated]);

    let importFilesRows = 0;
    const origAll = StatementSync.prototype.all as (...args: unknown[]) => unknown[];
    Object.defineProperty(StatementSync.prototype, "all", {
      configurable: true,
      writable: true,
      value: function (this: StatementSync, ...args: unknown[]) {
        const res = origAll.apply(this, args);
        if (/\bFROM import_files\b/.test(this.sourceSQL)) importFilesRows += res.length;
        return res;
      },
    });
    let snap: StatusSnapshot;
    try {
      snap = buildSnapshot(store, repo.main, NOW, { imports: "newest" });
    } finally {
      Object.defineProperty(StatementSync.prototype, "all", {
        configurable: true,
        writable: true,
        value: origAll,
      });
    }
    expect(snap.newestImport?.importId).toBe("imp-0049");
    // Only the 3 listed rows of `imp-0049` (plus 0 for `imp-unrelated`), not 150 rows from all 50 older imports.
    expect(importFilesRows).toBe(3);
  });

  it("squeal start executes zero import SQL on ordinary success and successful handoff (review 0.1.774 B1)", async () => {
    const { repo, store } = worktree();
    writeImports(store, [importOf(0), importOf(1)]);
    store.close();
    const runtime = realpathSync(mkdtempSync("/tmp/sq-start-"));
    const prevRuntime = process.env.XDG_RUNTIME_DIR;
    process.env.XDG_RUNTIME_DIR = runtime;
    const sock = socketPathFor(repo.mainId);
    mkdirSync(join(sock, ".."), { recursive: true });
    const countAsync = async <T>(
      fn: () => Promise<T>,
    ): Promise<{ value: T; statements: number }> => {
      let statements = 0;
      const methods = ["all", "get", "run", "iterate"] as const;
      const originals = methods.map((m) => StatementSync.prototype[m]);
      const put = (m: (typeof methods)[number], value: unknown) =>
        Object.defineProperty(StatementSync.prototype, m, {
          configurable: true,
          writable: true,
          value,
        });
      methods.forEach((m, i) => {
        const original = originals[i] as (...args: unknown[]) => unknown;
        put(m, function (this: StatementSync, ...args: unknown[]) {
          if (IMPORT_SQL.test(this.sourceSQL)) statements++;
          return original.apply(this, args);
        });
      });
      try {
        const value = await fn();
        return { value, statements };
      } finally {
        for (const [i, m] of methods.entries()) put(m, originals[i]);
      }
    };
    try {
      const basePing = {
        ok: true,
        type: "ping",
        pid: process.pid,
        worktreeId: repo.mainId,
        root: repo.main,
        squealVersion: squealVersion(),
      };
      // 1) Ordinary start against an already-ready daemon.
      await fakeDaemon(sock, {
        ping: [{ ...basePing, startedAt: 100, phase: "ready" }],
        resume: [{ ok: true }],
      });
      const out1: string[] = [];
      const err1: string[] = [];
      const ordinary = await countAsync(() =>
        startCommand([], {
          stdout: (t) => out1.push(t),
          stderr: (t) => err1.push(t),
          cwd: repo.main,
          env: { ...process.env, XDG_RUNTIME_DIR: runtime },
        }),
      );
      expect(err1.join("")).toBe("");
      expect(ordinary.value).toBe(0);
      expect(ordinary.statements).toBe(0);
      expect(out1.join("")).toContain("Squeal daemon");
      closeFakeDaemons();
      rmSync(sock, { force: true });

      // 2) Successful handoff: stopping daemon answers stopping, then successor answers ready.
      await fakeDaemon(sock, {
        ping: [
          { ...basePing, startedAt: 100, phase: "stopping" },
          { ...basePing, startedAt: 100, phase: "stopping" },
          { ...basePing, startedAt: 200, phase: "ready" },
        ],
        stop: [{ ok: true }],
      });
      const out2: string[] = [];
      const err2: string[] = [];
      const handoff = await countAsync(() =>
        startCommand(
          [],
          {
            stdout: (t) => out2.push(t),
            stderr: (t) => err2.push(t),
            cwd: repo.main,
            env: { ...process.env, XDG_RUNTIME_DIR: runtime },
          },
          { lockMs: 500, socketMs: 500, leftoversMs: 500 },
        ),
      );
      expect(err2.join("")).toBe("");
      expect(handoff.value).toBe(0);
      expect(handoff.statements).toBe(0);
      expect(out2.join("")).toContain("handed over");
    } finally {
      closeFakeDaemons();
      if (prevRuntime === undefined) delete process.env.XDG_RUNTIME_DIR;
      else process.env.XDG_RUNTIME_DIR = prevRuntime;
      rmSync(runtime, { recursive: true, force: true });
    }
  });
});
