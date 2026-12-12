import { chmodSync, mkdirSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { harnessGone, pidNamespace } from "../../../src/core/delivery/harness-process.js";
import { hostLoad } from "../../../src/core/retry/load.js";
import { type HeldPermit, heldPermits } from "../../../src/core/slow/slot.js";
import { readRecord } from "../../../src/core/slow/slot-holding.js";
import { pidRuns, slowSlotDirOf } from "../../../src/core/status/slot-holders.js";
import type { AbsolutePath, WorktreeId } from "../../../src/core/types/common.js";
import { SLOW_GROUP } from "../../../src/core/types/scheduler.js";
import type { Store } from "../../../src/core/types/store.js";
import { startProcesses } from "../presence/processes.js";
import {
  type Holder,
  hold,
  holderSql,
  holdingSql,
  privateDir,
  privateSub,
  removeDir,
  runRust,
  writeDb,
  writeText,
} from "./live.js";

/*
 * Row 032-16: the host probes `status` reads outside the store, run by
 * TypeScript's functions and by `squeal-presence`'s `host-probes` example
 * on the same live states: real processes alive, stopped, a zombie and
 * reaped; permits held by another process, free, unreadable and released;
 * the slow slot's directory under both `capacity.groupSlotScope`s. Skipped
 * when `SQUEAL_HOST_PROBES_BIN` is unset, so no stale binary is compared
 * (`README.md` says how to build it). The processes need `/proc`: Linux.
 */

const BIN = process.env.SQUEAL_HOST_PROBES_BIN || undefined;
const LINUX = process.platform === "linux";
/** Directory modes bind this process (not root), so a 0500 directory refuses its writes. */
const MODES_BIND = process.getuid?.() !== 0;

/** `HeldPermit` as the Rust type holds it: no file name, `unknown` always written. */
function view(held: readonly HeldPermit[]): unknown[] {
  return held.map((p) => ({ record: p.record, unknown: p.unknown === true }));
}

/** `heldPermits` as the states sections call it: `null` where it throws. */
function tsHeld(dir: string, permits: number, group: string): unknown[] | null {
  try {
    return view(heldPermits({ dir: dir as AbsolutePath, permits, group }));
  } catch {
    return null;
  }
}

/** `slowSlotOf`'s read of the slot's permits for a worktree whose row has `commonDir`. */
function tsSlowSlot(commonDir: string | null, permits: number): unknown[] | null {
  const store = {
    worktrees: { get: () => (commonDir === null ? null : { commonDir }) },
  } as unknown as Store;
  try {
    const dir = slowSlotDirOf(store, "0123456789abcdef" as WorktreeId);
    return view(heldPermits({ dir, permits, group: SLOW_GROUP }));
  } catch {
    return null;
  }
}

/** Each answer as JSON text, so the comparison also holds the properties' order. */
const texts = (answers: readonly unknown[]) => answers.map((a) => JSON.stringify(a));

const holders: Holder[] = [];
const dirs: string[] = [];

afterEach(async () => {
  vi.unstubAllEnvs();
  await Promise.all(holders.splice(0).map((h) => h.stop()));
  for (const dir of dirs.splice(0)) removeDir(dir);
});

describe.skipIf(BIN === undefined)(
  "host probes: TypeScript and Rust on live states (row 032-16)",
  () => {
    const bin = BIN as string;

    it.skipIf(!LINUX)(
      "reads the load, the pid namespace, and processes alive, stopped, a zombie and reaped",
      async () => {
        const processes = await startProcesses();
        try {
          const ns = pidNamespace();
          const kinds = ["alive", "stopped", "zombie", "dead"] as const;
          const records = kinds.map((kind) => {
            const { pid, start } = processes.of(kind);
            return { pid, startTime: start, pidNamespace: ns ?? "" };
          });
          const alive = records[0] as { pid: number; startTime: number; pidNamespace: string };
          const harnesses = [
            ...records,
            { ...alive, startTime: alive.startTime + 1 },
            { ...alive, pidNamespace: "pid:[1]" },
            { ...alive, pid: alive.pid + 0.5 },
          ];
          const pids = [...records.map((r) => r.pid), 0, -1, 1, 2 ** 31];
          const queries = [
            { op: "pidNamespace" },
            ...harnesses.map((process) => ({ op: "harnessGone", process })),
            ...pids.map((pid) => ({ op: "pidRuns", pid })),
            { op: "load" },
          ];
          const before = hostLoad();
          const rust = runRust(bin, queries, process.env);
          const after = hostLoad();
          const ts = [ns, ...harnesses.map((h) => harnessGone(h, ns)), ...pids.map(pidRuns)];
          expect(texts(rust.slice(0, -1))).toEqual(texts(ts));
          // The states themselves, so a wrong fixture cannot pass both sides.
          expect(ts.slice(1, 8)).toEqual([false, false, true, true, true, false, true]);
          // The load moves while it is read: Rust's is the one before or after.
          const load = rust.at(-1) as { oneMinute: number | null; cpus: number };
          expect(load.cpus).toBe(before.cpus);
          expect([before.oneMinute, after.oneMinute]).toContain(load.oneMinute);
        } finally {
          await processes.stop();
        }
      },
      60_000,
    );

    it("reads permits held by another process, free, unreadable and released", async () => {
      const root = privateDir("permits");
      dirs.push(root);
      const slow = privateSub(root, "slow");
      const files = '[{"project":"p","path":"a.test.ts","durationMs":null,"extra":1}]';
      // slow.lock: held, with the files its holder runs.
      holders.push(
        await hold(
          join(slow, "slow.lock"),
          `${holderSql(4242, "wt-a", 1000)} ${holdingSql(4242, 1000, files)}`,
        ),
      );
      // slow.1.lock: free, with an earlier holder's row.
      writeDb(join(slow, "slow.1.lock"), holderSql(1, "wt-old", 5));
      // slow.2.lock: held, its files stamped by an earlier holder.
      holders.push(
        await hold(
          join(slow, "slow.2.lock"),
          `${holderSql(7, "wt-b", 2000)} ${holdingSql(1, 1, "[]")}`,
        ),
      );
      // slow.3.lock: not a database.
      writeText(join(slow, "slow.3.lock"), "not a database, but long enough to be read as one");
      // slow.4.lock: held, no holder table.
      holders.push(await hold(join(slow, "slow.4.lock"), "CREATE TABLE other (a);"));
      // slow.5.lock: held, a holder whose pid is text.
      holders.push(
        await hold(
          join(slow, "slow.5.lock"),
          "CREATE TABLE holder (pid, worktree_id, since); INSERT INTO holder VALUES ('9', 'wt', 1);",
        ),
      );
      // slow.6.lock: no one may open it (as root the mode keeps no one out).
      writeDb(join(slow, "slow.6.lock"), holderSql(2, "wt", 3));
      chmodSync(join(slow, "slow.6.lock"), 0o000);
      // Another group's permits, one held.
      const lint = privateSub(root, "lint");
      holders.push(await hold(join(lint, "group.lint.0.lock"), holderSql(55, "wt-c", 9)));
      writeDb(join(lint, "group.lint.1.lock"), holderSql(56, "wt-c", 10));
      // A directory others may read, and one that does not exist.
      const open = join(root, "open");
      mkdirSync(open, { mode: 0o755 });
      chmodSync(open, 0o755);

      const asks: [string, number, string][] = [
        [slow, 8, "slow"],
        [slow, 2, "slow"],
        [slow, 2.5, "slow"],
        [slow, 0, "slow"],
        [slow, -3, "slow"],
        [lint, 2, "lint"],
        [lint, 2, "no/name"],
        [lint, 2, ""],
        [open, 1, "slow"],
        [join(root, "none"), 1, "slow"],
        [join(root, "slow", "..", "slow"), 1, "slow"],
      ];
      const queries = asks.map(([dir, permits, group]) => ({
        op: "heldPermits",
        dir,
        permits,
        group,
      }));
      const phase = () => {
        const rust = runRust(bin, queries, process.env);
        const ts = asks.map(([dir, permits, group]) => tsHeld(dir, permits, group));
        expect(texts(rust)).toEqual(texts(ts));
        return ts;
      };
      const held = phase()[0] as { record: { kind: string }; unknown: boolean }[];
      expect(held.map((p) => [p.record.kind, p.unknown])).toEqual([
        ["holder", false],
        ["holder", false],
        ["unreadable", true],
        ["missing", false],
        ["unreadable", false],
        ...(process.getuid?.() === 0 ? [] : [["unreadable", true]]),
      ]);
      // Released: every holder stopped, so only the unreadable files stay held.
      await Promise.all(holders.splice(0).map((h) => h.stop()));
      const released = phase()[0] as { record: { kind: string } }[];
      expect(released.every((p) => p.record.kind === "unreadable")).toBe(true);
    }, 60_000);

    it("names the slow slot's directory from the environment and the scope", async () => {
      const root = privateDir("slot");
      dirs.push(root);
      const config = join(root, "config");
      mkdirSync(join(config, "squeal"), { recursive: true });
      const run = privateSub(root, "run");
      const env = { XDG_RUNTIME_DIR: run, XDG_CONFIG_HOME: config };
      for (const [key, value] of Object.entries(env)) vi.stubEnv(key, value);
      const scope = (text: string) => writeFileSync(join(config, "squeal", "config.json"), text);

      // The repository with an id: its `repo.<key>` directory, one permit held.
      const withId = join(root, "with-id.git");
      mkdirSync(join(withId, "squeal"), { recursive: true });
      writeFileSync(join(withId, "squeal", "repository-id"), "00112233445566778899aabbccddeeff\n");
      const userDir = privateSub(run, "squeal");
      scope("{}");
      const repoDir = slowSlotDirOf(
        { worktrees: { get: () => ({ commonDir: withId }) } } as unknown as Store,
        "0123456789abcdef" as WorktreeId,
      );
      privateSub(repoDir, ".");
      holders.push(await hold(join(repoDir, "slow.lock"), holderSql(31, "wt-r", 41)));
      holders.push(await hold(join(userDir, "slow.lock"), holderSql(32, "wt-u", 42)));
      // A repository without an id: TypeScript draws one (after Rust has read), whose directory
      // does not exist.
      const withoutId = join(root, "without-id.git");
      mkdirSync(withoutId);

      // Review wave-2c B1: where `repositoryId` throws, with no write from Rust. A readable id
      // whose permit is held, in a directory the draft cannot be written to.
      const lockedId = join(root, "locked-id.git");
      mkdirSync(join(lockedId, "squeal"), { recursive: true });
      writeFileSync(join(lockedId, "squeal", "repository-id"), "0123456789abcdef\n");
      const lockedIdDir = slowSlotDirOf(
        { worktrees: { get: () => ({ commonDir: lockedId }) } } as unknown as Store,
        "0123456789abcdef" as WorktreeId,
      );
      privateSub(lockedIdDir, ".");
      holders.push(await hold(join(lockedIdDir, "slow.lock"), holderSql(123, "wt", 456)));
      chmodSync(join(lockedId, "squeal"), 0o500);
      // A missing id under a parent that cannot be written: `mkdirSync` throws.
      const lockedParent = join(root, "locked-parent");
      mkdirSync(lockedParent);
      chmodSync(lockedParent, 0o500);
      // No id in a `squeal` directory that cannot be written: the draft's write throws.
      const lockedEmpty = join(root, "locked-empty.git");
      mkdirSync(join(lockedEmpty, "squeal"), { recursive: true });
      chmodSync(join(lockedEmpty, "squeal"), 0o500);
      // A writable `squeal` directory under a parent that cannot be written: drawn, none held.
      const openUnderLocked = join(root, "open-under-locked");
      mkdirSync(join(openUnderLocked, "repo.git", "squeal"), { recursive: true });
      chmodSync(openUnderLocked, 0o500);

      // Review wave-2c-r2 N3: a dangling link as the common dir, or as its `squeal` directory:
      // `mkdirSync` throws, so no section (Rust read them as a directory it could make).
      const danglingCommon = join(root, "dangling.git");
      symlinkSync(join(root, "missing"), danglingCommon);
      const danglingSqueal = join(root, "dangling-squeal.git");
      mkdirSync(danglingSqueal);
      symlinkSync(join(root, "missing-squeal"), join(danglingSqueal, "squeal"));

      const asks: [string | null, number][] = [
        [withId, 1],
        [withId, 2],
        [withoutId, 1],
        [null, 1],
        [lockedId, 1],
        [join(lockedParent, "repo.git"), 1],
        [lockedEmpty, 1],
        [join(openUnderLocked, "repo.git"), 1],
        [danglingCommon, 1],
        [danglingSqueal, 1],
      ];
      const queries = asks.map(([commonDir, permits]) => ({
        op: "slowSlotPermits",
        commonDir,
        permits,
      }));
      const configs = [
        "{}",
        '{"capacity":{"groupSlotScope":"user"}}',
        '{"capacity":{"groupSlotScope":"repository","hostSlots":"x"}}',
        '{"capacity":{"groupSlotScope":"users"}}',
        '{"capacity":"user"}',
        "{",
      ];
      const kinds: string[] = [];
      for (const text of configs) {
        scope(text);
        const rust = runRust(bin, queries, { ...process.env, ...env });
        const ts = asks.map(([commonDir, permits]) => tsSlowSlot(commonDir, permits));
        expect(texts(rust), text).toEqual(texts(ts));
        kinds.push(JSON.stringify(ts.map((t) => t?.length ?? null)));
      }
      // `user` reads the base for every worktree; the default reads the repository's, and gives
      // no section where `repositoryId` throws (as root no mode refuses, so the held permit shows).
      const repository = MODES_BIND
        ? "[1,1,0,null,null,null,null,0,null,null]"
        : "[1,1,0,null,1,0,0,0,null,null]";
      expect(kinds).toEqual([
        repository,
        "[1,1,1,1,1,1,1,1,1,1]",
        repository,
        repository,
        repository,
        repository,
      ]);
    }, 60_000);

    it("reads permit records as Node's sqlite gives their columns", () => {
      const root = privateDir("records");
      dirs.push(root);
      const holder = "CREATE TABLE holder (pid, worktree_id, since);";
      const holding = "CREATE TABLE holding (pid, since, files);";
      const cases: [string, string][] = [
        ["holder", `${holder} INSERT INTO holder VALUES (1, 'wt', 2);`],
        ["empty", holder],
        ["no-table", "CREATE TABLE other (a);"],
        ["real", `${holder} INSERT INTO holder VALUES (5.0, 'w', 6.0);`],
        ["past-safe", `${holder} INSERT INTO holder VALUES (9007199254740992, 'w', 6);`],
        // Review wave-2c N1: the minimum SQLite integer, as the holder and as the files' stamp.
        ["min-pid", `${holder} INSERT INTO holder VALUES (-9223372036854775808, 'wt', 2);`],
        [
          "min-holding",
          `${holder} INSERT INTO holder VALUES (1, 'wt', 2); ${holding} INSERT INTO holding VALUES (-9223372036854775808, 2, '[]');`,
        ],
      ];
      const asks = cases.map(([name, sql]) => {
        const path = join(root, `${name}.lock`);
        writeDb(path, sql);
        return path;
      });
      // Review wave-2c N2: text holding a NUL. Rust keeps it whole, as Node 26.13 (the
      // development Node, which the daemon runs) reads it; Node 22.19 cuts it at the NUL.
      const nul = join(root, "nul.lock");
      writeDb(nul, `${holder} INSERT INTO holder VALUES (1, CAST(x'610062' AS TEXT), 2);`);
      const tsRecord = (path: string) => {
        const record = readRecord(path as AbsolutePath);
        return typeof record === "string" ? { kind: record } : { kind: "holder", ...record };
      };
      const queries = [...asks, nul].map((path) => ({ op: "readRecord", path }));
      const rust = runRust(bin, queries, process.env);
      expect(texts(rust.slice(0, -1))).toEqual(texts(asks.map(tsRecord)));
      expect(texts(rust.slice(-3, -1))).toEqual([
        '{"kind":"unreadable"}',
        '{"kind":"holder","pid":1,"worktreeId":"wt","since":2}',
      ]);
      const whole = '{"kind":"holder","pid":1,"worktreeId":"a\\u0000b","since":2}';
      expect(JSON.stringify(rust.at(-1))).toBe(whole);
      const ts = JSON.stringify(tsRecord(nul));
      const cut = '{"kind":"holder","pid":1,"worktreeId":"a","since":2}';
      // Measured: Node 22.19 and 24.15 cut at the NUL; 24.22.1 and 26.13 keep the text whole.
      if (Number(process.versions.node.split(".")[0]) >= 26) expect(ts).toBe(whole);
      else if (process.versions.node === "22.19.0") expect(ts).toBe(cut);
      else expect([whole, cut]).toContain(ts);
    });
  },
);
