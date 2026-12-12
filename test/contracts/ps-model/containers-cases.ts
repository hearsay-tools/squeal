import {
  containerBlock,
  listManagedContainers,
  type PsContainer,
} from "../../../src/core/ps/containers.js";
import { pidAlive } from "../../../src/core/runner-host/container/manager.js";
import { fakeKill, type Signals } from "./checkouts-cases.js";
import { stringify } from "./host.js";

/*
 * Row 032-20: `squeal ps`'s managed containers (`containers.ts`, spec 027
 * D7.3). A `containers` case gives `listManagedContainers` a fake `docker
 * ps`: its stdout, or `null` for a Docker that fails or is absent (the
 * runner rejects). Liveness is `pidAlive` over a fake `process.kill`: the
 * case's `signals` say which pids answer signal 0, which refuse it with
 * `EPERM` and which with another code; any other pid is `ESRCH`. The output
 * is the arguments `docker` was given, the containers, and the pids signal 0
 * was sent to. A `containerBlock` case gives the block's lines for its
 * containers.
 */

const ID = "0123456789abcdef".repeat(4);

/** One `docker ps` line in `PS_FORMAT`: ID, name, state, worktree, target, image, pid. */
const row = (...fields: string[]): string => fields.join("\t");

const LISTING = [
  row(ID, "squeal-live", "running", "wt-1", "node22", "sha256:aa", "101"),
  row("feedbeef00112233", "squeal-dead", "exited", "wt-2", "py", "sha256:bb", "202"),
  row("c0ffee", "squeal-unlabelled", "created", "wt-3", "node22", "sha256:cc", ""),
  row("abc1", "squeal-letters", "running", "wt-4", "t", "i", "12a"),
  row("abc2", "squeal-negative", "running", "wt-4", "t", "i", "-5"),
  row("abc3", "squeal-spaced", "running", "wt-4", "t", "i", " 42"),
  row("abc4", "squeal-exponent", "running", "wt-4", "t", "i", "1e3"),
  row("abc5", "squeal-zero", "running", "wt-4", "t", "i", "0"),
  row("abc6", "squeal-padded", "running", "wt-4", "t", "i", "00101"),
  row("abc7", "squeal-huge", "running", "wt-4", "t", "i", "9".repeat(400)),
  row("abc7b", "squeal-beyond-int32", "running", "wt-4", "t", "i", "4294967297"),
  row("abc8", "squeal-denied", "running", "wt-5", "t", "i", "303"),
  row("abc9", "squeal-odd-error", "running", "wt-5", "t", "i", "404"),
  row("abcdefghijk\u{1F600}xyz", "squeal-astral", "paused", "wt-6", "t", "i", "202"),
  row("short", "only-two"),
  row("extra", "n", "s", "w", "t", "i", "101", "more", "fields"),
  "   \t  ",
  "",
  row("crlf", "squeal-crlf", "running", "wt-7", "t", "i", "101\r"),
].join("\n");

const SIGNALS: Signals = { live: [101], eperm: [303], other: [404] };

interface ContainersCase {
  readonly name: string;
  /** `docker ps`'s stdout; `null`: Docker failed, timed out or is absent. */
  readonly stdout: string | null;
  readonly signals: Signals;
}

const CASES: readonly ContainersCase[] = [
  { name: "present", stdout: `${LISTING}\n`, signals: SIGNALS },
  { name: "none-listed", stdout: "", signals: SIGNALS },
  { name: "blank-lines-only", stdout: "\n \n\t\n", signals: SIGNALS },
  { name: "docker-fails-or-absent", stdout: null, signals: SIGNALS },
];

async function containersLine(c: ContainersCase): Promise<object> {
  const args: (readonly string[])[] = [];
  const run = (given: readonly string[]): Promise<string> => {
    args.push(given);
    return c.stdout === null
      ? Promise.reject(new Error("spawn docker ENOENT"))
      : Promise.resolve(c.stdout);
  };
  const sent: number[] = [];
  const restore = fakeKill(c.signals, sent);
  let containers: PsContainer[];
  try {
    containers = await listManagedContainers(run, pidAlive);
  } finally {
    restore();
  }
  const input = { stdout: c.stdout, signals: c.signals };
  const output = { args, containers, signalled: sent };
  return JSON.parse(stringify({ kind: "containers", name: c.name, input, output })) as object;
}

const BLOCK: readonly PsContainer[] = [
  {
    id: "0123456789ab",
    name: "squeal-live",
    state: "running",
    worktree: "wt-1",
    target: "node22",
    image: "sha256:aa",
    pid: 101,
    ownerAlive: true,
  },
  {
    id: "feedbeef0011",
    name: "squeal-dead",
    state: "exited",
    worktree: "wt-2",
    target: "py",
    image: "sha256:bb",
    pid: 202,
    ownerAlive: false,
  },
  {
    id: "c0ffee",
    name: "squeal-unlabelled",
    state: "created",
    worktree: "wt-3",
    target: "node22",
    image: "sha256:cc",
    pid: null,
    ownerAlive: false,
  },
  {
    id: "abcdefghijk\uD83D",
    name: "squeal-astral",
    state: "paused",
    worktree: "",
    target: "",
    image: "",
    pid: 1e21,
    ownerAlive: false,
  },
  {
    id: "abc7",
    name: "squeal-huge",
    state: "running",
    worktree: "wt-4",
    target: "t",
    image: "i",
    pid: Number.POSITIVE_INFINITY,
    ownerAlive: false,
  },
];

function blockLine(name: string, containers: readonly PsContainer[]): object {
  const output = containerBlock(containers);
  return JSON.parse(
    stringify({ kind: "containerBlock", name, input: containers, output }),
  ) as object;
}

export async function containerLines(): Promise<object[]> {
  const lines: object[] = [];
  for (const c of CASES) lines.push(await containersLine(c));
  lines.push(blockLine("none", []), blockLine("some", BLOCK));
  return lines;
}
