import { writeFileSync } from "node:fs";
import { commandHoldMetaKey } from "../../../src/core/scheduler/hold-rows.js";
import { type FixtureProcess, startTicksOf, writeProcess } from "../../ps/fixture.js";
import {
  daemonProcess,
  daemonRecord,
  type FixtureRepo,
  lockLine,
  makeRepo,
  NODE,
  PID_NAMESPACE,
  writeStore,
} from "../../ps/fixture-stores.js";
import { type HostCase, hostLine, put } from "./host.js";
import { key, NOW, rel, writeBase } from "./host-common.js";

/*
 * Row 032-20: the `squeal exec` and `squeal hold` commands (`held-commands.ts`,
 * spec 030 D6.1). `alpha` is served by daemon 800 and records holds; `beta`
 * is the current repository, with no daemon; `gamma`'s store cannot be read.
 * The pool's user directory holds exec marks, each with its mtime, and
 * `pool.<i>.lock` permits. Every host case records `readHeldCommands`,
 * `withPermits`, `heldPids`, `measuredPids` and `heldShape` (`host.ts`).
 */

const proc = (pid: number, ppid: number, ageS = 30): FixtureProcess => ({
  pid,
  ppid,
  pgid: pid,
  comm: "node",
  nice: 0,
  ageS,
  lifeCpuPct: 1,
  cmdline: [NODE, "/opt/squeal.mjs", "exec", "--", "make"],
});

const harness = (p: FixtureProcess, namespace = PID_NAMESPACE) => ({
  pid: p.pid,
  startTime: startTicksOf(p),
  pidNamespace: namespace,
});

const entry = (token: string, more: Record<string, unknown>) => ({
  token,
  since: NOW - 10_000,
  until: NOW + 60_000,
  command: `make ${token}`,
  wrapper: null,
  child: null,
  ...more,
});

const held: HostCase = {
  name: "held-commands",
  build: (base) => {
    writeBase(base);
    const [alpha, beta, gamma] = ["alpha", "beta", "gamma"].map((n) => makeRepo(base, n)) as [
      FixtureRepo,
      FixtureRepo,
      FixtureRepo,
    ];
    writeProcess(base, daemonProcess({ pid: 800, root: alpha.root, lockPath: alpha.lockPath }));
    writeProcess(base, daemonProcess({ pid: 802, root: gamma.root, lockPath: gamma.lockPath }));
    const [w1, c1, w2, w5, c5, m1, below1] = [
      proc(1300, 1049),
      proc(1301, 1300),
      proc(1310, 1049),
      proc(1330, 1049),
      proc(1331, 1330),
      proc(1400, 1049),
      proc(1401, 1400),
    ];
    for (const p of [w1, c1, w2, w5, c5, m1, below1]) writeProcess(base, p);
    const gone = { pid: 1320, startTime: 1, pidNamespace: PID_NAMESPACE };
    const holds = {
      v: 1,
      entries: [
        entry("local", {
          wrapper: harness(w1),
          child: harness(c1),
          placement: "local",
          remoteMachineId: "x",
        }),
        entry("remote", { wrapper: harness(w2), placement: "remote", remoteMachineId: "m1" }),
        entry("remote-no-id", { wrapper: harness(w2), placement: "remote" }),
        entry("expired", { wrapper: harness(w1), until: NOW }),
        entry("gone", { wrapper: gone, child: { ...gone, pid: 1321 } }),
        entry("other-namespace", {
          wrapper: harness(w5, "pid:[1]"),
          child: harness(c5),
          placement: "elsewhere",
        }),
        entry("no-processes", {}),
        { ...entry("missing-wrapper", {}), wrapper: undefined },
        entry("bad-wrapper", { wrapper: { pid: "1300" } }),
        entry("bad-token", { token: 7 }),
        "not an entry",
      ],
    };
    writeStore(alpha, daemonRecord(alpha), (store) => {
      store.meta.set(commandHoldMetaKey(alpha.id), JSON.stringify(holds));
      store.meta.set(
        commandHoldMetaKey("0123456789abcdef"),
        JSON.stringify({ v: 1, entries: [entry("unregistered", { wrapper: harness(w2) })] }),
      );
      store.meta.set(commandHoldMetaKey("1111111111111111"), "not json");
      store.meta.set(commandHoldMetaKey("2222222222222222"), JSON.stringify({ v: 2, entries: [] }));
    });
    writeStore(beta, null, (store) => {
      store.meta.set(
        commandHoldMetaKey(beta.id),
        JSON.stringify({ v: 1, entries: [entry("beta", { child: harness(c5) })] }),
      );
    });
    writeFileSync(gamma.storePath, "not a database ".repeat(40));

    const user = `tmp/squeal-${process.getuid?.() ?? 1000}`;
    const mark = (name: string, value: unknown, ageMs = 1_000) => {
      const path = `${user}/${name}`;
      put(base, path, typeof value === "string" ? value : JSON.stringify(value));
      return [path, NOW - ageMs] as const;
    };
    const exec = (pid: number, more: Record<string, unknown> = {}) => ({
      id: `exec-${pid}`,
      want: 1,
      grant: 1,
      since: NOW - 5_000,
      kind: "exec",
      pid,
      permitIndex: 2,
      worktreeId: alpha.id,
      command: `run ${pid}`,
      ...more,
    });
    const mtimes = Object.fromEntries([
      mark("pool.mark.a1", exec(1300)),
      mark("pool.mark.a2", exec(1400, { permitIndex: null })),
      mark("pool.mark.a3", exec(1500, { worktreeId: "9999999999999999" })),
      mark("pool.mark.a4", exec(1600), 30_000),
      mark("pool.mark.a5", exec(1601), 29_999),
      mark("pool.mark.a6.tmp", exec(1602)),
      mark("pool.mark.e3b0c44298fc1c14", exec(1603)),
      mark("pool.mark.a7", "{"),
      mark("pool.mark.a8", "[]"),
      mark("pool.mark.a8n", "null"),
      mark("pool.mark.a8s", "7"),
      mark("pool.mark.a9", { ...exec(1604), kind: "slot" }),
      mark("pool.mark.b1", exec(1605, { permitIndex: undefined })),
      mark("pool.mark.b2", exec(1400, { permitIndex: 5, command: "later" })),
      mark("pool.mark.b3", exec(1606, { id: "" })),
      mark("pool.mark.b4", exec(1607, { want: 1.5 })),
      mark("pool.mark.b5", exec(1608, { since: "x" })),
      mark("pool.mark.b6", exec(1609, { pid: -1 })),
      mark("other.mark", exec(1610)),
    ]);
    const permit = (name: string) => rel(base, put(base, `${user}/${name}`));
    const [p3, p4, p0] = [permit("pool.3.lock"), permit("pool.4.lock"), permit("pool.x.lock")];
    const locks = [
      lockLine(1, 800, key(base, alpha.lockPath)),
      lockLine(2, 802, key(base, gamma.lockPath)),
      lockLine(3, 1301, `{key:${p3}}`),
      lockLine(4, 1310, `{key:${p4}}`, true),
      `5: POSIX  ADVISORY  READ 1400 {key:${p4}} 0 EOF`,
      lockLine(6, 1401, `{key:${p0}}`),
    ];
    return {
      now: NOW,
      roots: ["alpha", "beta", "gamma"],
      places: { commonDir: beta.commonDir },
      mtimes,
      locks,
      locksAgain: [...locks.slice(0, 2), lockLine(7, 1401, `{key:${p4}}`)],
    };
  },
};

/** The same, with the window's second `/proc/locks` reading lost. */
const heldLost: HostCase = {
  name: "held-commands-second-reading-lost",
  build: (base, places) => ({ ...held.build(base, places), locksAgain: null }),
};

export const heldLines = (): object[] => [held, heldLost].map(hostLine);
