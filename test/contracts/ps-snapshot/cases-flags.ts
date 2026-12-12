import { chmodSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { departedMetaKey } from "../../../src/core/delivery/expiry.js";
import { worktreeIdFor } from "../../../src/core/fs/git-layout.js";
import type { PsPlaces } from "../../../src/core/ps/model.js";
import { lockFileFor } from "../../../src/core/store/paths.js";
import type { Store } from "../../../src/core/types/store.js";
import { worktreeMetaKey } from "../../../src/core/types/store.js";
import {
  daemonProcess,
  daemonRecord,
  type FixtureRepo,
  writeStore,
} from "../../ps/fixture-stores.js";
import { consumer, Host, MINUTE, NOW, put, registeredAt, type Serve, tokenOf } from "./common.js";
import type { Built, SnapshotCase } from "./host.js";

/*
 * Row 032-23: the daemon flags (`flags.ts`) and the information states,
 * each daemon of its own repository `r<pid>`, healthy but for what it shows.
 * `install-and-older`: root-gone (a missing root, a linked worktree whose
 * gitdir is missing; none for an unreadable `.git` file), install-gone,
 * older (Claude Code's installed version, Codex's newest cache folder),
 * `older (session N holds it)`, draining and older, and the `unknown` older
 * names. `life`: hung, past-departure both
 * ways, draining, past-idle, past-unused, dead-consumer (a heartbeat between
 * the samples: the store changes in the window) and their unknowns.
 * `locks`: no-lock with and without `--await-lock`, and duplicate by lock
 * file.
 */

const AGE_S = 7_200;

const slowWaits = (store: Store, repo: FixtureRepo) =>
  store.meta.set(
    worktreeMetaKey("slowTier", repo.id),
    JSON.stringify({ kind: "waiting", for: "fast" }),
  );

const departed = (store: Store, repo: FixtureRepo, ago: number) =>
  store.meta.set(departedMetaKey(repo.id), String(NOW - ago));

function installAndOlder(base: string, places: PsPlaces): Built {
  const h = new Host(base, places);
  h.claudeInstalls("0.1.300");
  const r = (pid: number) => h.repo(`r${pid}`);
  const claude = (v: string) => h.script("claude", v);

  // A root that is gone, and a daemon that waits briefly: no lock line names it.
  h.process(
    daemonProcess({ pid: 1100, root: join(base, "gone"), script: claude("0.1.300"), ageS: 30 }),
  );
  // A linked worktree whose gitdir is missing.
  const main = r(1110);
  const linked = join(base, "linked");
  put(linked, ".git", `gitdir: ${join(main.commonDir, "worktrees", "linked")}\n`);
  const id = worktreeIdFor(linked);
  const lockPath = lockFileFor(main.commonDir, id);
  writeFileSync(lockPath, "");
  h.serve({
    pid: 1110,
    repo: { root: linked, commonDir: main.commonDir, id, lockPath, storePath: main.storePath },
    script: claude("0.1.300"),
  });
  // A linked worktree whose `.git` file is unreadable: its daemon's own check decides.
  const shut = join(base, "shut");
  put(shut, ".git", `gitdir: ${join(main.commonDir, "worktrees", "shut")}\n`);
  const shutId = worktreeIdFor(shut);
  const shutLock = lockFileFor(main.commonDir, shutId);
  writeFileSync(shutLock, "");
  h.serve({
    pid: 1115,
    repo: {
      root: shut,
      commonDir: main.commonDir,
      id: shutId,
      lockPath: shutLock,
      storePath: main.storePath,
    },
    script: claude("0.1.300"),
  });
  chmodSync(join(shut, ".git"), 0);
  // A bundle that is gone, in a marketplace Claude Code does not install.
  h.serve({
    pid: 1120,
    repo: r(1120),
    script: join(base, "home/.claude/plugins/cache/gone/squeal/0.1.300/dist/cli/squeal.mjs"),
  });
  h.serve({ pid: 1130, repo: r(1130), script: claude("0.1.235") });
  const r1135 = r(1135);
  h.serve({
    pid: 1135,
    repo: r1135,
    script: claude("0.1.235"),
    fill: (store) =>
      consumer(store, r1135, "s-elsewhere", {
        harness: { pid: 3212240, startTicks: 5 },
        namespace: "pid:[1]",
        version: "0.1.235",
      }),
  });
  const r1140 = r(1140);
  h.serve({
    pid: 1140,
    repo: r1140,
    script: claude("0.1.235"),
    fill: (store) =>
      consumer(store, r1140, "s-alive", {
        harness: { pid: 1049, startTicks: 1_000_000 },
        version: "0.1.235",
      }),
  });
  for (const v of ["0.1.236", "notes"])
    mkdirSync(join(base, "home/.codex/plugins/cache/hearsay/squeal", v), { recursive: true });
  h.serve({ pid: 1150, repo: r(1150), script: h.script("codex", "0.1.234") });
  h.serve({ pid: 1160, repo: r(1160), script: h.script("codex", "0.2.0-dev", "dev") });
  const r1170 = r(1170);
  h.serve({
    pid: 1170,
    repo: r1170,
    script: claude("0.1.235"),
    ageS: AGE_S,
    fill: (store) => {
      departed(store, r1170, 42 * MINUTE);
      slowWaits(store, r1170);
    },
  });
  // Older, with no store: its work is unknown.
  const r1180 = r(1180);
  h.process(
    daemonProcess({
      pid: 1180,
      root: r1180.root,
      lockPath: r1180.lockPath,
      script: claude("0.1.235"),
    }),
  );
  h.lock(1180, r1180.lockPath);
  // Antigravity's copies: one whose installed plugin names a newer version, one with no manifest.
  const gemini = (home: string, version: string) =>
    h.file(
      `${home}/.gemini/antigravity-cli/plugin_data/squeal/versions/${version}/dist/cli/squeal.mjs`,
    );
  h.file("home/.gemini/config/plugins/squeal/plugin.json", JSON.stringify({ version: "0.1.700" }));
  h.serve({ pid: 1190, repo: r(1190), script: gemini("home", "0.1.600") });
  h.serve({ pid: 1195, repo: r(1195), script: gemini("other", "0.1.600") });
  return {
    cwd: base,
    roots: [
      "gone",
      "linked",
      "shut",
      ...[1110, 1120, 1130, 1135, 1140, 1150, 1160, 1170, 1180, 1190, 1195].map((p) => `r${p}`),
    ],
    locks: h.locks,
  };
}

function life(base: string, places: PsPlaces): Built {
  const h = new Host(base, places);
  h.claudeInstalls("0.1.235");
  interface Daemon extends Pick<Serve, "record" | "used"> {
    readonly fill?: (store: Store, repo: FixtureRepo) => void;
  }
  const serve = (pid: number, o: Daemon = {}): FixtureRepo => {
    const repo = h.repo(`r${pid}`);
    h.serve({ pid, repo, ageS: AGE_S, ...o, fill: (store) => o.fill?.(store, repo) });
    return repo;
  };
  serve(2100, { record: { heartbeatAt: NOW - 11_000 } });
  serve(2110, { fill: (s, r) => departed(s, r, 2 * MINUTE) });
  serve(2111, { fill: (s, r) => departed(s, r, 30_000) });
  serve(2120, {
    fill: (s, r) => {
      departed(s, r, 61 * MINUTE);
      slowWaits(s, r);
    },
  });
  serve(2130, {
    fill: (s, r) => {
      departed(s, r, 38 * MINUTE);
      s.checkpoints.start({
        id: "cp",
        worktreeId: r.id,
        revision: 1,
        kind: "run-all",
        testFiles: [{ project: "default", path: "a.test.ts" }],
        startedAt: NOW - 50 * MINUTE,
      });
    },
  });
  serve(2140, { used: { usedAt: NOW, activeAt: NOW - 61 * MINUTE } });
  serve(2150, {
    used: { usedAt: NOW - 31 * MINUTE, activeAt: NOW },
    fill: (s, r) => {
      consumer(s, r, "s-quiet");
      consumer(s, r, "s-quieter");
    },
  });
  serve(2155, {
    used: { usedAt: NOW - 31 * MINUTE, activeAt: NOW },
    fill: (s, r) => consumer(s, r, "s-alone"),
  });
  const gone = { harness: { pid: 4999, startTicks: 1 } };
  const r2160 = serve(2160, {
    record: { heartbeatAt: NOW - 4_000 },
    fill: (s, r) => consumer(s, r, "s-dead", gone),
  });
  serve(2165, {
    record: { heartbeatAt: NOW - 4_000 },
    fill: (s, r) => consumer(s, r, "s-left", gone),
  });
  serve(2170, {
    fill: (s, r) => {
      departed(s, r, 2 * MINUTE);
      s.meta.set(worktreeMetaKey("slowTier", r.id), "42");
    },
  });
  serve(2180, { used: null });
  serve(2190, { used: null, fill: (s, r) => consumer(s, r, "s-1") });
  serve(2195, {
    fill: (s, r) => {
      for (const id of ["s-ns", "s-ns2"])
        consumer(s, r, id, { harness: { pid: 3212240, startTicks: 5 }, namespace: "pid:[1]" });
    },
  });
  // A departure before the daemon's own start is a predecessor's: the idle rule reads it.
  serve(2199, {
    used: { usedAt: NOW - 2 * 3_600_000, activeAt: NOW - 2 * 3_600_000 },
    fill: (s, r) => departed(s, r, 3 * 3_600_000),
  });
  return {
    cwd: base,
    roots: [
      2100, 2110, 2111, 2120, 2130, 2140, 2150, 2155, 2160, 2165, 2170, 2180, 2190, 2195, 2199,
    ].map((p) => `r${p}`),
    locks: h.locks,
    // The heartbeat between the samples, which kept the dead consumer of 2160.
    during: () => {
      writeStore(
        r2160,
        daemonRecord(r2160, {
          startedAt: registeredAt(AGE_S),
          heartbeatAt: NOW + 1_000,
          token: tokenOf(2160),
        }),
      );
      return undefined;
    },
  };
}

function locks(base: string, places: PsPlaces): Built {
  const h = new Host(base, places);
  h.claudeInstalls("0.1.235");
  const script = h.script("claude", "0.1.235");
  const [alpha, beta, gamma] = ["alpha", "beta", "gamma"].map((n) => h.repo(n)) as [
    FixtureRepo,
    FixtureRepo,
    FixtureRepo,
  ];
  const waiter = (pid: number, repo: FixtureRepo, ageS: number, awaitLock = false) => {
    h.process(
      daemonProcess({ pid, root: repo.root, lockPath: repo.lockPath, script, ageS, awaitLock }),
    );
    h.lock(pid, repo.lockPath, true);
  };
  h.serve({ pid: 3000, repo: alpha });
  // A second lock file of alpha's root, held by another daemon of that root.
  const other = h.file(`${h.rel(alpha.commonDir)}/squeal/locks/0123456789abcdef.sqlite`);
  h.process(daemonProcess({ pid: 3010, root: alpha.root, lockPath: other, script }));
  h.lock(3010, other);
  waiter(3020, alpha, 600);
  h.serve({ pid: 3100, repo: beta });
  waiter(3110, beta, 100, true);
  waiter(3120, beta, 200, true);
  waiter(3130, beta, 20);
  waiter(3200, gamma, 600);
  waiter(3210, gamma, 600);
  // A waiter on its own lock file, which nobody holds, beside the holder of another of its root.
  const eps = h.repo("eps");
  const epsOther = h.file(`${h.rel(eps.commonDir)}/squeal/locks/0123456789abcdef.sqlite`);
  h.process(daemonProcess({ pid: 3400, root: eps.root, lockPath: epsOther, script }));
  h.lock(3400, epsOther);
  waiter(3410, eps, 600);
  // A lock that passed from 3500 to 3510 between the readings, and a waiter behind both.
  const zeta = h.repo("zeta");
  h.serve({ pid: 3500, repo: zeta });
  const first = [...h.locks];
  h.process(daemonProcess({ pid: 3510, root: zeta.root, lockPath: zeta.lockPath, script }));
  waiter(3520, zeta, 600);
  const again = [
    ...first.filter((l) => !/ 3500 /.test(l)),
    `90: POSIX  ADVISORY  WRITE 3510 ${h.key(zeta.lockPath)} 0 EOF`,
  ];
  return {
    cwd: alpha.root,
    roots: ["alpha", "beta", "gamma", "eps", "zeta"],
    locks: h.locks,
    locksAgain: again,
  };
}

export const FLAG_CASES: readonly SnapshotCase[] = [
  { name: "flags-install-and-older", argv: ["--json"], build: installAndOlder },
  { name: "flags-life", argv: ["--json"], build: life },
  { name: "flags-locks", argv: ["--json"], build: locks },
  {
    name: "flags-locks-one-reading",
    argv: ["--json"],
    build: (base, places) => ({ ...locks(base, places), locksAgain: null }),
  },
  {
    name: "flags-locks-without-locks",
    argv: ["--json"],
    build: (base, places) => ({ ...locks(base, places), withoutLocks: true }),
  },
];
