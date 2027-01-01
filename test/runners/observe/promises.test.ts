import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { nodeTestRuntime } from "../../../src/runners/node-test/runtime.js";
import { OBSERVE_VARIABLE, observeRecorder } from "../../../src/runners/observe/runtime.js";
import { CI_RECORD_VARIABLE, ciHook } from "../../../src/runners/vitest/ci-record.js";

/*
 * Row 032-590: a promise of the test's stays the test's. A handler a recorder
 * adds to it marks its rejection as handled, so a test that forgets an `await`
 * on a failing call passes where it fails without Squeal. One script, run in
 * plain Node and under each of the three recorders, says the same of every
 * promise Node's file calls give.
 */

/** Calls that fail, each a promise: what they fail with is Node's own. */
const FAILING = {
  open: 'open("gone/x")',
  openWrite: 'open("gone/x", "w")',
  openViaFs: 'fs.promises.open("gone/x", "r")',
  openFlags: 'open("data.txt", "nonsense")',
  mkdtemp: 'mkdtemp("gone/x-")',
  mkdtempViaFs: 'fs.promises.mkdtemp("gone/x-")',
  opendir: 'opendir("gone")',
  readFile: 'readFile("gone")',
  readFileHandle: "readFile(closed)",
  handleRead: "closed.read(Buffer.alloc(1), 0, 1, 0)",
  handleReadv: "closed.readv([Buffer.alloc(1)], 0)",
  handleReadFile: "closed.readFile()",
  handleStat: "closed.stat()",
  handleWrite: 'readOnly.write("x")',
  handleWriteFile: 'readOnly.writeFile("x")',
  handleTruncate: "readOnly.truncate(0)",
  dirRead: "closedDir.read()",
  access: 'access("gone")',
  stat: 'stat("gone")',
  lstat: 'lstat("gone")',
  realpath: 'realpath("gone")',
  readdir: 'readdir("gone")',
  writeFile: 'writeFile("gone/x", "x")',
  appendFile: 'appendFile("gone/x", "x")',
  mkdir: 'mkdir("gone/x")',
  mkdirNew: "mkdir(`none-${n++}/x`)",
  mkdirNewUrl: "mkdir(new URL(`none-${n++}/x`, import.meta.url), { mode: 0o700 })",
  mkdirRecursive: "mkdir(`data.txt/${n++}`, { recursive: true })",
  mkdirMode: 'mkdir(`none-${n++}`, { mode: "x" })',
  rm: 'rm("gone")',
  rmdir: 'rmdir("gone")',
  unlink: 'unlink("gone")',
  truncate: 'truncate("gone")',
  utimes: 'utimes("gone", 1, 1)',
  copyFile: 'copyFile("gone", "to")',
  cp: 'cp("gone", "to")',
  rename: 'rename("gone", "to")',
  link: 'link("gone", "to")',
  symlink: 'symlink("data.txt", "gone/link")',
} as const;

const names = [
  ...new Set(Object.values(FAILING).flatMap((call) => /^(\w+)\(/.exec(call)?.[1] ?? [])),
];

const SCRIPT = `import fs from "node:fs";
import { ${names.join(", ")} } from "node:fs/promises";
const calls = { ${Object.entries(FAILING)
  .map(([name, call]) => `${name}: () => ${call}`)
  .join(", ")} };
let n = 0;
const later = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
// A handle that was read through before it was closed, so a recorder tracks it.
const closed = await open("data.txt");
await closed.stat();
const readOnly = await open("data.txt");
const closedDir = await opendir(".");
let reported = [];
process.on("unhandledRejection", (error, promise) => reported.push([error, promise]));
const out = {};
for (const [name, call] of Object.entries(calls)) {
  if (name.startsWith("handleRe") && closed.fd !== -1) await closed.close();
  if (name === "readFileHandle") await closed.close();
  if (name === "dirRead") await closedDir.close();
  const seen = { kind: "", forgotten: [], caught: "", late: "", handled: 0 };
  reported = [];
  let owned;
  try {
    owned = call();
  } catch (error) {
    out[name] = "threw " + error.code;
    continue;
  }
  seen.kind = Object.prototype.toString.call(owned) + (owned.constructor === Promise);
  await later(20);
  seen.forgotten = reported.map(([error, promise]) => [error.code, promise === owned]);
  reported = [];
  const awaiting = async () => { await call(); };
  // Its stack but for the recorder's own calls: a failure's location is read from the test's frames.
  await awaiting().catch((error) => {
    const stack = error.stack.replace(/x-\\w{6}/, "x-").replaceAll(process.cwd(), "").split("\\n");
    seen.caught = [error.code, ...stack.filter((line) => !line.includes("/runners/"))].join("\\n");
  });
  const attached = call();
  await new Promise((resolve) => attached.catch((error) => { seen.late = error.code; resolve(); }));
  await later(5);
  seen.handled = reported.length;
  out[name] = seen;
}
await readOnly.close();
// What a call that succeeds gives.
const handle = await open("data.txt", "r+");
const text = await handle.readFile("utf8");
const dir = await mkdtemp("made-");
const bytes = await mkdtemp("made-", { encoding: "buffer" });
out.values = {
  handle: handle.constructor.name, fd: typeof handle.fd, text,
  dispose: typeof handle[Symbol.asyncDispose], dir: /^made-.{6}$/.test(dir) && fs.existsSync(dir),
  bytes: Buffer.isBuffer(bytes) && fs.existsSync(bytes),
};
await handle.close();
out.values.closed = handle.fd;
// Two calls, each with its own handlers: the order the test sees them in.
const order = [];
const first = open("data.txt");
first.then(() => order.push("first a"));
first.then((h) => { order.push("first b"); return h.close(); });
await first;
order.push("awaited");
await later(20);
out.order = order;
out.unhandled = reported.length;
process.stdout.write(JSON.stringify(out));
`;

let scratch = "";
beforeAll(() => {
  scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-promises-")));
});
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

/** What the script says of each call, run with `options` and `env` beside a plain environment. */
function said(name: string, options: readonly string[], env: (root: string) => NodeJS.ProcessEnv) {
  const root = join(scratch, name);
  mkdirSync(join(root, ".out"), { recursive: true });
  writeFileSync(join(root, "data.txt"), "data");
  writeFileSync(join(root, "script.mjs"), SCRIPT);
  const text = execFileSync(process.execPath, [...options, "script.mjs"], {
    cwd: root,
    encoding: "utf8",
    timeout: 50_000,
    // Settings naming an output nothing writes: a Squeal that observes this test leaves it alone.
    env: {
      PATH: process.env.PATH ?? "",
      [OBSERVE_VARIABLE]: JSON.stringify({ out: join(scratch, ".off") }),
      ...env(root),
    },
  });
  return JSON.parse(text) as Record<string, { forgotten: unknown; handled: number }>;
}

const load = (path: string | null) => `--import=${pathToFileURL(path as string).href}`;

const RECORDERS: Record<string, () => ReturnType<typeof said>> = {
  "the daemon's recorder": () =>
    said("observe", [load(observeRecorder())], (root) => ({
      [OBSERVE_VARIABLE]: JSON.stringify({
        out: join(root, ".out"),
        root,
        skip: [],
        file: join(root, "a.test.ts"),
      }),
    })),
  "the evidence of `squeal ci record`": () =>
    said("ci", [load(ciHook())], (root) => ({
      [CI_RECORD_VARIABLE]: JSON.stringify({
        evidence: { out: join(root, ".out"), root, skip: [], format: "sha1" },
        hooks: [ciHook()],
      }),
    })),
  "node:test's recorder": () =>
    said("node-test", ["--require", nodeTestRuntime().recorder], (root) => ({
      SQUEAL_NODE_TEST_GRAPH: join(root, ".out", "graph-0"),
    })),
};

describe("a promise of the test's under a recorder (032-590)", { timeout: 60_000 }, () => {
  let plain: ReturnType<typeof said>;
  beforeAll(() => {
    plain = said("plain", [], () => ({}));
  }, 60_000);

  it("fails unhandled, once, in plain Node", () => {
    for (const name of ["open", "mkdtemp", "readFileHandle", "handleRead"]) {
      expect(plain[name], name).toMatchObject({ forgotten: [[expect.any(String), true]] });
      expect(plain[name], name).toMatchObject({ handled: 0 });
      expect(plain[name], name).toMatchObject({
        caught: expect.stringMatching(/at (async )?awaiting/),
      });
    }
  });

  it.each(Object.keys(RECORDERS))("is under %s what it is in plain Node", (name) => {
    expect(RECORDERS[name]?.()).toEqual(plain);
  });
});
