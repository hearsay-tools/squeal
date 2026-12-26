import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { gunzipSync, gzipSync } from "node:zlib";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import {
  extractVerifiedRustBundle,
  packageRustBundle,
  verifyRustBundle,
} from "../../scripts/package-rust-bundle.js";
import {
  checkCargoTree,
  checkDarwin,
  checkMusl,
  platformFor,
} from "../../scripts/verify-rust-binary.js";
import {
  createHostedNodeTest,
  createHostedPytest,
} from "../../src/core/runner-host/process-host.js";
import type { PytestProject } from "../../src/core/types/policy.js";
import {
  CI_RUNTIME,
  COVERAGE_RUNTIME,
  JEST_RUNTIME,
  NODE_TEST_RUNTIME,
  OBSERVE_RUNTIME,
  REPO_ROOT,
  rootVersion,
} from "../../src/harness/build.js";
import { requireSynced, syncFixture } from "../helpers/pytest-env.js";

describe("release binary checks", () => {
  it("maps only the four release triples", () => {
    expect(platformFor("x86_64-unknown-linux-musl")).toBe("linux-x64");
    expect(platformFor("aarch64-unknown-linux-musl")).toBe("linux-arm64");
    expect(platformFor("aarch64-apple-darwin")).toBe("darwin-arm64");
    expect(platformFor("x86_64-apple-darwin")).toBe("darwin-x64");
    expect(() => platformFor("x86_64-unknown-linux-gnu")).toThrow();
  });

  it("requires a static ELF with no dynamic libraries or interpreter", () => {
    const dynamic = "There is no dynamic section in this file.";
    const headers = "Program Headers:\n  LOAD  0x0000";
    checkMusl(dynamic, headers);
    checkMusl("Dynamic section at offset 0x123 contains 1 entries:\n 0 (NULL)", headers);
    for (const lib of ["libc.so.6", "libssl.so.3"]) {
      expect(() => checkMusl(`0x01 (NEEDED) Shared library: [${lib}]`, headers)).toThrow(/NEEDED/);
    }
    expect(() => checkMusl(dynamic, `${headers}\n INTERP  0x31`)).toThrow(/INTERP/);
    expect(() => checkMusl("", "")).toThrow();
  });

  it("accepts only system linkage on Darwin", () => {
    const output = "squeal:\n\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0)\n";
    checkDarwin(
      `${output}\t/System/Library/Frameworks/Security.framework/Versions/A/Security (compatibility version 1.0.0)`,
    );
    for (const library of [
      "/opt/homebrew/lib/a.dylib",
      "/usr/local/lib/a.dylib",
      "@rpath/a",
      "/usr/lib/libssl.dylib",
      "/usr/lib/../local/lib/a.dylib",
    ]) {
      expect(() => checkDarwin(`${output}\t${library} (compatibility version 1.0.0)`)).toThrow();
    }
    expect(() => checkDarwin("squeal:\n")).toThrow();
  });

  it("checks exact crate names in the normal tree", () => {
    const clean = "squeal-cli v0.0.0 (root)\nrustls v0.23.0\nring v0.17.14\n";
    checkCargoTree(clean);
    for (const name of ["openssl-sys", "native-tls", "aws-lc-rs", "tokio", "reqwest", "hyper"]) {
      expect(() => checkCargoTree(`${clean}${name} v1.0.0 (*)`)).toThrow(name);
    }
    expect(() => checkCargoTree("")).toThrow();
  });
});

const sha = (data: Buffer) => createHash("sha256").update(data).digest("hex");
const target = "x86_64-unknown-linux-musl";
const version = rootVersion();
const stem = "squeal-linux-x64";
const dir = realpathSync(mkdtempSync(join(tmpdir(), "rust-bundle-")));
const env = {
  PATH: process.env.PATH,
  HOME: dir,
  TMPDIR: dir,
  XDG_RUNTIME_DIR: dir,
  XDG_CACHE_HOME: dir,
  XDG_STATE_HOME: dir,
  GIT_NO_REPLACE_OBJECTS: "1",
};
const binary = join(dir, "squeal");
const out = join(dir, "assets");
const archive = join(out, `${stem}.tar.gz`);
const descriptor = join(out, `${stem}.sha256.json`);
const installed = join(dir, "versions", version);
const cli = (...args: string[]) =>
  execFileSync(process.execPath, ["--import", "tsx", "scripts/package-rust-bundle.ts", ...args], {
    cwd: REPO_ROOT,
    env,
    stdio: "pipe",
  });
const inputs = ["--archive", archive, "--descriptor", descriptor];
const bytes = Buffer.from("stand-in native binary");

beforeAll(() => {
  mkdirSync(join(dir, "versions"));
  writeFileSync(binary, bytes);
  cli("--target", target, "--binary", binary, "--out", out);
}, 30_000);
afterAll(() => rmSync(dir, { recursive: true, force: true }));

function inventory() {
  const files = (prefix: string, ...sources: string[]) =>
    sources.flatMap((source) =>
      readdirSync(join(REPO_ROOT, source))
        .filter(
          (name) => /\.[cm]js$/.test(name) && !name.endsWith(".test.mjs") && name !== "fixture.mjs",
        )
        .map((name) => `${prefix}/${name}`),
    );
  return [
    "LICENSE",
    "THIRD_PARTY_NOTICES",
    "bin/squeal",
    "bundle.json",
    "dist/cli/runner-host.mjs",
    "dist/cli/lint-worker.mjs",
    "dist/cli/coverage-map.mjs",
    ...files("dist/node-test", NODE_TEST_RUNTIME),
    ...files("dist/jest", JEST_RUNTIME),
    ...files("dist/ci", ...CI_RUNTIME),
    ...files("dist/coverage", COVERAGE_RUNTIME),
    ...files("dist/observe", OBSERVE_RUNTIME),
    ...["client", "pi", "opencode"].flatMap((name) => files(`shims/${name}`, `rust/shims/${name}`)),
  ].sort();
}

it("packs deterministic, interoperable tar and binds the binary and archive to HEAD", async () => {
  const commit = execFileSync("git", ["--no-replace-objects", "rev-parse", "HEAD"], {
    cwd: REPO_ROOT,
    env,
    encoding: "utf8",
  }).trim();
  const second = join(dir, "second");
  await packageRustBundle({ target, binary, out: second, version, commit });
  const data = readFileSync(archive);
  expect(data.equals(readFileSync(join(second, `${stem}.tar.gz`)))).toBe(true);
  expect(data.readUInt32LE(4)).toBe(0);
  expect(
    execFileSync("tar", ["-tzf", archive], { env, encoding: "utf8" }).trim().split("\n"),
  ).toEqual(inventory());
  expect(JSON.parse(readFileSync(descriptor, "utf8"))).toEqual({
    schemaVersion: 1,
    version,
    commit,
    target,
    tag: `squeal--v${version}`,
    platform: "linux-x64",
    asset: `${stem}.tar.gz`,
    sha256: sha(data),
    size: data.length,
    binarySha256: sha(bytes),
    binarySize: bytes.length,
  });
  verifyRustBundle({ archive, descriptor });
}, 30_000);

it("verifies, activates only the shipping inventory and runs a real node:test via the extracted host", async () => {
  cli("--verify", ...inputs);
  cli("--extract", installed, ...inputs);
  const paths = readdirSync(installed, { recursive: true, encoding: "utf8" })
    .filter((p) => lstatSync(join(installed, p)).isFile())
    .sort();
  expect(paths).toEqual(inventory());
  const manifest = JSON.parse(readFileSync(join(installed, "bundle.json"), "utf8"));
  expect(manifest.files).toEqual(
    paths
      .filter((path) => path !== "bundle.json")
      .map((path) => {
        const file = join(installed, path);
        const mode = path === "bin/squeal" ? 0o755 : 0o644;
        expect(lstatSync(file).mode & 0o7777).toBe(mode);
        return { path, mode, sha256: sha(readFileSync(file)), size: lstatSync(file).size };
      }),
  );
  const host = join(installed, "dist/cli/runner-host.mjs");
  const hostText = readFileSync(host, "utf8");
  expect(hostText).not.toMatch(/store-process\/|daemon\/(?:daemon|front-desk)\.ts/);
  expect(hostText).toContain("createPytestAdapter");
  const root = join(dir, "fixture");
  mkdirSync(root);
  writeFileSync(join(root, "a.test.mjs"), 'import test from "node:test"; test("works", () => {});');
  const adapter = await createHostedNodeTest(
    { version, env, launch: { execPath: process.execPath, execArgv: [], cli: host, nice: 0 } },
    { name: "unit", cwd: ".", node: process.execPath, argv: [], env: {}, include: ["*.test.mjs"] },
    { root, tempDir: dir },
  );
  try {
    const files = await adapter.testFiles();
    expect(files).toEqual([{ path: "a.test.mjs", project: "unit" }]);
    const report = await adapter.run(files, {
      runId: "live",
      logDir: join(dir, "logs"),
      timeoutMs: 10000,
    });
    expect(report.end).toBe("completed");
    expect(report.results.map((result) => result.outcome)).toEqual(["pass"]);
  } finally {
    await adapter.close();
  }
}, 30000);

it("runs pytest through the packaged runner-host protocol", async (ctx) => {
  const synced = syncFixture(join(REPO_ROOT, "test/fixtures/pytest/small"), "3.13");
  const fixture = requireSynced(ctx, synced);
  const host = join(installed, "dist/cli/runner-host.mjs");
  const project: PytestProject = {
    name: "small",
    args: [],
    env: {},
    include: ["tests/unit/test_core.py", "outcomes/test_fail.py"],
  };
  const scratch = join(dir, "pytest-package");
  const adapter = await createHostedPytest(
    {
      version,
      env: fixture.env,
      launch: { execPath: process.execPath, execArgv: [], cli: host, nice: 0 },
    },
    project,
    {
      root: fixture.root as `${string}`,
      tempDir: join(scratch, "tmp") as `${string}`,
      cacheDir: join(scratch, "cache") as `${string}`,
    },
  );
  try {
    const files = await adapter.testFiles();
    expect(files).toEqual([
      { project: "small", path: "outcomes/test_fail.py" },
      { project: "small", path: "tests/unit/test_core.py" },
    ]);
    const report = await adapter.run(files, {
      runId: "pytest-package",
      logDir: join(scratch, "logs") as `${string}`,
      timeoutMs: 60_000,
    });
    expect(report.end).toBe("completed");
    expect(report.results).toHaveLength(8);
    expect(report.results.filter((result) => result.outcome === "fail")).toHaveLength(1);
    const failing = report.results.find((result) => result.check.fullName === "test_fails");
    expect(failing).toMatchObject({ outcome: "fail" });
    expect(failing?.errors[0]?.message).toContain("assert 1 == 2");
    expect(existsSync(join(installed, "dist/pytest"))).toBe(false);
  } finally {
    await adapter.close();
    fixture.cleanup();
  }
}, 180_000);

it("refuses unsafe binary inputs, output aliases and clobbering", async () => {
  const link = join(dir, "link");
  const dev = join(dir, "squeal-dev");
  symlinkSync(binary, link);
  writeFileSync(dev, bytes);
  const fresh = join(dir, "unused");
  const alias = join(dir, "alias");
  symlinkSync(dir, alias);
  await expect(packageRustBundle({ target, binary, out: join(alias, "unused") })).rejects.toThrow();
  await expect(
    packageRustBundle({ target, binary: join(alias, "squeal"), out: fresh }),
  ).rejects.toThrow();
  await expect(
    packageRustBundle({ target, binary, out: fresh, version: "../escape" }),
  ).rejects.toThrow();
  await expect(packageRustBundle({ target, binary, out: fresh, commit: "HEAD" })).rejects.toThrow();
  for (const path of [dir, link, dev])
    await expect(packageRustBundle({ target, binary: path, out: fresh })).rejects.toThrow();
  await expect(packageRustBundle({ target, binary, out })).rejects.toThrow();
  await expect(packageRustBundle({ target, binary, out: `${dir}/../escape` })).rejects.toThrow();
  expect(() => extractVerifiedRustBundle({ archive, descriptor, dest: out })).toThrow();
  expect(existsSync(fresh)).toBe(false);
  const empty = mkdtempSync(join(dir, "existing-"));
  expect(() => cli("--extract", empty, ...inputs)).toThrow();
  expect(readdirSync(empty)).toEqual([]);
});

// Keep the outer digest valid for all inner attacks, even on changed tar headers.
function changeHeader(tar: Buffer, change: (header: Buffer) => void) {
  const h = tar.subarray(0, 512);
  change(h);
  h.fill(32, 148, 156);
  const sum = h.reduce((sum, n) => sum + n, 0);
  h.write(`${sum.toString(8).padStart(6, "0")}\0 `, 148);
  return tar;
}
const mutations: Record<string, (tar: Buffer) => Buffer> = {
  "manifest hash": (tar) => {
    const at = tar.indexOf('"sha256"');
    expect(at).toBeGreaterThan(0);
    const pos = tar.indexOf('"', at + 8) + 1;
    tar[pos] = tar[pos] === 48 ? 49 : 48;
    return tar;
  },
  "file bytes": (tar) => {
    tar[512] = 0;
    return tar;
  },
  "extra file": (tar) => {
    const extra = changeHeader(Buffer.from(tar.subarray(0, 512)), (h) => {
      h.fill(0, 0, 100);
      h.write("extra");
      h.write("00000000000\0", 124);
    });
    return Buffer.concat([tar.subarray(0, -1024), extra, Buffer.alloc(1024)]);
  },
  symlink: (tar) =>
    changeHeader(tar, (h) => {
      h.write("2", 156);
      h.write("../escape", 157);
    }),
  hardlink: (tar) =>
    changeHeader(tar, (h) => {
      h.write("1", 156);
      h.write("bin/squeal", 157);
    }),
  traversal: (tar) =>
    changeHeader(tar, (h) => {
      h.fill(0, 0, 100);
      h.write("../escape");
    }),
  mode: (tar) =>
    changeHeader(tar, (h) => {
      h.write("0000777\0", 100);
    }),
};
it.each(["archive byte", "descriptor hash", "binary size", ...Object.keys(mutations)])(
  "rejects %s without activating or leaking scratch",
  (kind) => {
    const data = readFileSync(archive);
    const d = JSON.parse(readFileSync(descriptor, "utf8"));
    const mutate = mutations[kind];
    let bad = data;
    if (mutate) {
      bad = gzipSync(mutate(gunzipSync(data)));
      d.sha256 = sha(bad);
      d.size = bad.length;
    } else if (kind === "descriptor hash") d.sha256 = "0".repeat(64);
    else if (kind === "binary size") d.binarySize++;
    else bad[0] = 0;
    const root = mkdtempSync(join(dir, "tamper-"));
    const paths = {
      archive: join(root, "archive"),
      descriptor: join(root, "descriptor"),
      dest: join(root, "dest"),
    };
    writeFileSync(paths.archive, bad);
    writeFileSync(paths.descriptor, JSON.stringify(d));
    if (kind === "manifest hash") {
      expect(() =>
        cli("--extract", paths.dest, "--archive", paths.archive, "--descriptor", paths.descriptor),
      ).toThrow(/bundle.json/);
    } else expect(() => extractVerifiedRustBundle(paths)).toThrow();
    expect(readdirSync(root).sort()).toEqual(["archive", "descriptor"]);
  },
);
