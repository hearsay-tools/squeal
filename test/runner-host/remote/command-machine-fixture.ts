import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, onTestFinished } from "vitest";
import type { DiskProbe } from "../../../src/core/runner-host/remote/disk-check.js";
import { shareMachine } from "../../../src/core/runner-host/remote/machine-share.js";
import { readMachines } from "../../../src/core/runner-host/remote/machines-store.js";
import type { MachineRequest } from "../../../src/core/runner-host/remote/provider.js";
import type { RemoteLane } from "../../../src/core/runner-host/remote/settings.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";

/*
 * Spec 026 D11: a `command` machine whose hooks log their calls, and a
 * machine share by itself over one (`slowShare`), its disk check given each
 * probe's answer in turn. Shared by the disk check's tests.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-command-machine-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

let n = 0;

/** A disk probe's answer: every write at `ms`. */
export const disk = (ms: number): DiskProbe => ({ medianMs: ms, samplesMs: Array(20).fill(ms) });

export interface MachineExtra {
  /** What `acquire` prints beside its id and destination. Default: sleeps on idle. */
  readonly answer?: Record<string, unknown>;
  /** Each disk probe's answer in turn, the last repeating. Default: a healthy disk. */
  readonly disks?: readonly DiskProbe[];
  /** How many `release` calls fail first, as a provider's HTTP 503 would. Default: none. */
  readonly releaseFails?: number;
  /** How long each `release` call takes. Default: no wait. */
  readonly releaseMs?: number;
}

/** A `command` machine's hooks in `dir`, each logging its call; `release` its reason too. */
export function commandHooks(dir: string, extra: MachineExtra) {
  const calls = join(dir, "calls.log");
  const reasons = join(dir, "reasons.log");
  const hook = (name: string, body = "") => {
    const path = join(dir, `${name}.mjs`);
    writeFileSync(
      path,
      `import { appendFileSync } from "node:fs";
appendFileSync(${JSON.stringify(calls)}, "${name} " + Date.now() + "\\n");
${body}`,
    );
    return [process.execPath, path];
  };
  const answer = {
    v: 1,
    id: "lan",
    destination: "dev@lan-box",
    sleepOnIdle: true,
    ...extra.answer,
  };
  const release = `import { readFileSync } from "node:fs";
appendFileSync(${JSON.stringify(reasons)}, process.env.SQUEAL_RELEASE_REASON + "\\n");
const count = readFileSync(${JSON.stringify(reasons)}, "utf8").trim().split("\\n").length;
await new Promise((resolve) => setTimeout(resolve, ${extra.releaseMs ?? 0}));
if (count <= ${extra.releaseFails ?? 0}) {
  console.error("HTTP 503 Service Unavailable");
  process.exit(1);
}`;
  const lines = (file: string): string[] => {
    try {
      return readFileSync(file, "utf8").trim().split("\n");
    } catch {
      return [];
    }
  };
  return {
    providerConfig: {
      acquire: hook("acquire", `console.log(${JSON.stringify(JSON.stringify(answer))});`),
      wake: hook("wake"),
      sleep: hook("sleep"),
      release: hook("release", release),
    },
    calls: (): string[] => lines(calls).map((line) => line.split(" ")[0] ?? ""),
    /** Each `release` call's reason. */
    reasons: (): string[] => lines(reasons),
    callAt: (name: string): number =>
      Number(
        lines(calls)
          .find((line) => line.startsWith(`${name} `))
          ?.split(" ")[1],
      ),
  };
}

/**
 * Review 0.1.620 B2, S1: a machine share by itself over a `command`
 * machine, its disk check refusing a slow disk; `probe` counts each
 * measurement.
 */
export function slowShare(
  extra: MachineExtra = {},
  clock?: () => number,
  more: Partial<RemoteLane> = {},
) {
  const dir = join(scratch, `s${++n}`);
  mkdirSync(dir, { recursive: true });
  const hooks = commandHooks(dir, extra);
  const env = {
    XDG_STATE_HOME: join(dir, "state"),
    HOME: join(dir, "home"),
    PATH: process.env.PATH,
  };
  const lane: RemoteLane = {
    provider: "command",
    providerConfig: { ...hooks.providerConfig, node: "node", cache: ".squeal-remote" },
    runners: ["vitest"],
    lanes: ["background"],
    planning: "local",
    coverage: "off",
    environmentMode: "match-local",
    diskCheck: { enabled: true, maxWriteMs: 10, onSlowDisk: "refuse" },
    whenLost: "local",
    node: "node",
    cache: ".squeal-remote",
    ...more,
  };
  const logs: string[] = [];
  const request: MachineRequest = {
    repositoryKey: dir,
    worktreeId: `w${n}`,
    worktreeRoot: dir as AbsolutePath,
    commonDir: join(dir, ".git") as AbsolutePath,
    remoteUrls: [],
    // A command machine's hooks are given it; none of them reads it.
    nodeVersion: "v24.0.0",
    log: (line) => logs.push(line),
    env,
  };
  const share = shareMachine({
    lane,
    request,
    env,
    ...(clock === undefined ? {} : { now: clock }),
  });
  onTestFinished(() => share.release());
  let probes = 0;
  const disks = extra.disks ?? [disk(40)];
  const probe = async () => disks[Math.min(++probes, disks.length) - 1] as DiskProbe;
  return {
    ...hooks,
    share,
    logs,
    probes: () => probes,
    tracked: () => readMachines(env).machines,
    /** The machine reached, and its disk check's rejection. */
    check: async () => {
      const { machine } = await share.reach();
      return {
        machine,
        error: await share.checkDisk(machine, probe).then(
          () => null,
          (e) => e,
        ),
      };
    },
  };
}
