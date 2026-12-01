import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, describe, expect, it, onTestFinished } from "vitest";
import {
  encodeLine,
  type HostMethod,
  type HostReply,
  LineReader,
  RUNNER_HOST_PROTOCOL,
} from "../../src/core/runner-host/protocol.js";
import { createTreeHost, type TreeHost } from "../../src/core/runner-host/remote/tree-host.js";
import {
  packFiles,
  type TreeEntry,
  treeBlob,
} from "../../src/core/runner-host/remote/tree-wire.js";
import { fakeAdapter, inProcessHost, POLICY, REPORT } from "./fake-channel.js";

/*
 * Spec 026 row 026-96 (remote-tree-owner.md): `serveRunnerHost` checks
 * `tree.held()` at M3 (before `differing` and `runDir`) and M4 (after `logs`
 * and after the proof's `blobs` read). Losing the tree produces a reply with
 * `e.ends === true` and no report, proof or coverage.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-host-tree-taken-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const A = "aaaa0000aaaa0000";
const B = "bbbb1111bbbb1111";
const TEST_FILE = { project: "", path: "test/a.test.ts" };

const entry = (path: string, text: string): TreeEntry => ({
  path,
  blob: treeBlob(Buffer.from(text)),
});

let n = 0;
function makeTreeDir() {
  const state = join(scratch, `t${++n}`);
  const root = join(state, "root");
  mkdirSync(root, { recursive: true });
  return { state, root };
}

/** Sends raw protocol requests to an `inProcessHost` and resolves each exact `HostReply`. */
function rawClient(host: ReturnType<typeof inProcessHost>) {
  const reader = new LineReader();
  const pending = new Map<number, (reply: HostReply) => void>();
  let nextId = 1;
  host.channel.output.on("data", (chunk: string) => {
    for (const raw of reader.push(chunk)) {
      const msg = raw as HostReply | { ev: string };
      if ("id" in msg) {
        const resolve = pending.get(msg.id);
        if (resolve !== undefined) {
          pending.delete(msg.id);
          resolve(msg);
        }
      }
    }
  });
  const send = (m: HostMethod, a: readonly unknown[]): Promise<HostReply> => {
    const id = nextId++;
    return new Promise((resolve) => {
      pending.set(id, resolve);
      host.channel.write(encodeLine({ id, m, a }));
    });
  };
  return { send };
}

async function startAndAttach(
  client: ReturnType<typeof rawClient>,
  files: Record<string, string>,
  worktreeId: string,
) {
  const entries = Object.entries(files).map(([path, text]) => entry(path, text));
  const treeReply = await client.send("tree", [entries, { worktreeId }]);
  expect("r" in treeReply).toBe(true);
  const { missing } = (treeReply as { id: number; r: { missing: string[] } }).r;
  if (missing.length > 0) {
    const packed = await packFiles(
      missing.map((path) => ({
        entry: entry(path, files[path] as string),
        bytes: Buffer.from(files[path] as string),
      })),
    );
    const writeReply = await client.send("write", [{ ...packed, removed: [] }]);
    expect("r" in writeReply).toBe(true);
  }
  const startReply = await client.send("start", [
    {
      protocol: RUNNER_HOST_PROTOCOL,
      version: "0.0.0-test",
      runner: "vitest",
      options: { childEnv: {} },
      policy: POLICY,
    },
  ]);
  expect("r" in startReply).toBe(true);
}

describe("serveRunnerHost tree-hold checks M3 and M4 (row 026-96)", () => {
  it("M3: refuses before differing and runDir, never calling adapter.run or creating runs/", async () => {
    const { state, root } = makeTreeDir();
    let runCalls = 0;
    let differingCalls = 0;
    const baseTree = createTreeHost(root, () => {});
    const tree: TreeHost = {
      ...baseTree,
      differing: async (expected) => {
        differingCalls += 1;
        return baseTree.differing(expected);
      },
    };
    const host = inProcessHost(
      async () =>
        fakeAdapter({
          run: async (files) => {
            runCalls += 1;
            return { ...REPORT, completedFiles: [...files] };
          },
        }),
      "0.0.0-test",
      { tree },
    );
    onTestFinished(() => host.channel.kill());
    const client = rawClient(host);
    await startAndAttach(client, { "test/a.test.ts": "a\n" }, A);

    // Another worktree takes the tree before A sends `run`.
    await createTreeHost(root, () => {}).tree([entry("test/a.test.ts", "b\n")], { worktreeId: B });

    // Even with a differing expected blob, M3 fails with `ends: true` before `differing` or `runDir`.
    const reply = await client.send("run", [
      [TEST_FILE],
      {
        runId: "r-m3",
        logDir: "/ignored",
        timeoutMs: 10_000,
        expected: { "test/a.test.ts": "wrong-blob" },
      },
    ]);
    expect(reply).toEqual({
      id: reply.id,
      e: {
        message: `runner host: its tree was handed to another worktree since it attached (owner.json names ${B})`,
        ends: true,
      },
    });
    expect(runCalls).toBe(0);
    expect(differingCalls).toBe(0);
    const runsDir = join(state, "runs");
    expect(existsSync(runsDir) ? readdirSync(runsDir) : []).toEqual([]);
  });

  it("M4: returns an ends error with no report or proof when hand-over happens during adapter.run", async () => {
    const { root } = makeTreeDir();
    const files = { "test/a.test.ts": "a\n" };
    const blobA = treeBlob(Buffer.from("a\n"));
    const host = inProcessHost(
      async () =>
        fakeAdapter({
          run: async (runFiles) => {
            // Another worktree attaches while the adapter's run is in flight.
            await createTreeHost(root, () => {}).tree([entry("test/a.test.ts", "a\n")], {
              worktreeId: B,
            });
            return { ...REPORT, completedFiles: [...runFiles] };
          },
        }),
      "0.0.0-test",
      { tree: createTreeHost(root, () => {}) },
    );
    onTestFinished(() => host.channel.kill());
    const client = rawClient(host);
    await startAndAttach(client, files, A);

    const reply = await client.send("run", [
      [TEST_FILE],
      {
        runId: "r-m4-run",
        logDir: "/ignored",
        timeoutMs: 10_000,
        expected: { "test/a.test.ts": blobA },
      },
    ]);
    expect("r" in reply).toBe(false);
    expect(reply).toEqual({
      id: reply.id,
      e: {
        message: `runner host: its tree was handed to another worktree since it attached (owner.json names ${B})`,
        ends: true,
      },
    });
  });

  it("M4 order pin: still returns an ends error when hand-over runs inside the proof's blobs read", async () => {
    const { root } = makeTreeDir();
    const files = { "test/a.test.ts": "a\n" };
    const blobA = treeBlob(Buffer.from("a\n"));
    const baseTree = createTreeHost(root, () => {});
    const wrapped: TreeHost = {
      ...baseTree,
      blobs: async (paths) => {
        const result = await baseTree.blobs(paths);
        // Hand-over happens during the proof's `blobs` read, after logs were read.
        await createTreeHost(root, () => {}).tree([entry("test/a.test.ts", "a\n")], {
          worktreeId: B,
        });
        return result;
      },
    };
    const host = inProcessHost(
      async () =>
        fakeAdapter({
          run: async (runFiles) => ({ ...REPORT, completedFiles: [...runFiles] }),
        }),
      "0.0.0-test",
      { tree: wrapped },
    );
    onTestFinished(() => host.channel.kill());
    const client = rawClient(host);
    await startAndAttach(client, files, A);

    const reply = await client.send("run", [
      [TEST_FILE],
      {
        runId: "r-m4-blobs",
        logDir: "/ignored",
        timeoutMs: 10_000,
        expected: { "test/a.test.ts": blobA },
      },
    ]);
    expect("r" in reply).toBe(false);
    expect(reply).toEqual({
      id: reply.id,
      e: {
        message: `runner host: its tree was handed to another worktree since it attached (owner.json names ${B})`,
        ends: true,
      },
    });
    expect(existsSync(join(dirname(root), "owner.json"))).toBe(true);
  });
});
