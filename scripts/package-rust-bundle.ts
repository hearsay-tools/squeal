import { execFileSync } from "node:child_process";
import {
  chmodSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve, sep } from "node:path";
import { isDeepStrictEqual, parseArgs } from "node:util";
import { gunzipSync, gzipSync } from "node:zlib";
import { build } from "esbuild";
import { asciiBundles } from "../src/harness/ascii.js";
import {
  copyCiRuntime,
  copyCoverageRuntime,
  copyJestRuntime,
  copyNodeTestRuntime,
  copyObserveRuntime,
  nodeFloor,
  REPO_ROOT,
  rootVersion,
} from "../src/harness/build.js";
import { isRuntimeVersion } from "../src/harness/codex/runtime-release/manifest.js";
import { sha256Of } from "../src/harness/codex/runtime-release/tree.js";
import { binarySize, platformFor } from "./verify-rust-binary.js";

// Schema 1 is a closed inventory. Neither the archive nor a manifest gets to choose
// a path to write. A new runtime file requires a deliberate addition here.
const names = (dir: string, files: string) => files.split(/\s+/).map((name) => `${dir}/${name}`);
const paths = [
  "LICENSE",
  "THIRD_PARTY_NOTICES",
  "bin/squeal",
  "bundle.json",
  ...names("dist/cli", "runner-host.mjs lint-worker.mjs coverage-map.mjs"),
  ...names("dist/node-test", "recorder.cjs reporter.mjs"),
  ...names("dist/jest", "observe-runtime.cjs squeal-reporter.cjs warm-worker.cjs"),
  ...names("dist/observe", "fs.cjs preloads.cjs recorder.cjs spawn.cjs"),
  "dist/coverage/provider.mjs",
  ...names(
    "dist/ci",
    `attribution.cjs children.cjs clock.cjs descriptors.cjs evidence-hooks.cjs
    evidence.cjs hidden.cjs own-fs.cjs own-map.cjs source-text.cjs node-test-ci.cjs node-test-reporter.mjs
    coverage-drops.cjs coverage-stamps.cjs coverage-v8.cjs coverage.cjs inspector.cjs map-client.cjs
    select-filter.cjs shared.cjs vitest-ci.cjs`,
  ),
  ...names("shims/client", "index.mjs protocol.mjs socket.mjs"),
  ...names("shims/pi", "delivery.mjs host.mjs index.mjs"),
  ...names("shims/opencode", "index.mjs session.mjs turns.mjs"),
].sort();
const limit = 256 * 2 ** 20;
const mode = (path: string) => (path === "bin/squeal" ? 0o755 : 0o644);
const json = (value: unknown) => Buffer.from(`${JSON.stringify(value, null, 2)}\n`);
const digest = (data: Buffer) => ({ sha256: sha256Of(data), size: data.length });
const exists = (path: string) => lstatSync(path, { throwIfNoEntry: false });

function safePath(input: string): string {
  const path = resolve(input);
  if (
    !input.trim() ||
    input.startsWith("--") ||
    input.split(sep).includes("..") ||
    path.split(sep).includes(".git") ||
    path === dirname(path)
  )
    throw new Error(`unsafe bundle path: ${input}`);
  for (let p = path; p !== dirname(p); p = dirname(p)) {
    // macOS's system temporary directories live below /private.
    if (process.platform === "darwin" && (p === "/var" || p === "/tmp")) break;
    if (exists(p)?.isSymbolicLink()) throw new Error(`symlink in bundle path: ${p}`);
  }
  return path;
}

function read(path: string, max = limit): Buffer {
  const info = lstatSync(path);
  if (!info.isFile() || info.size > max) throw new Error(`invalid file or size: ${path}`);
  return readFileSync(path);
}

type Identity = { target: string; version: string; commit: string };
function metadata({ target, version, commit }: Identity) {
  if (!isRuntimeVersion(version) || typeof commit !== "string" || !/^[0-9a-f]{40}$/.test(commit))
    throw new Error("invalid bundle version or commit");
  return { schemaVersion: 1, version, platform: platformFor(target), target, commit };
}
type Meta = ReturnType<typeof metadata>;
type Files = Map<string, Buffer>;

function manifest(meta: Meta, files: Files) {
  return {
    ...meta,
    files: [...files]
      .filter(([path]) => path !== "bundle.json")
      .map(([path, data]) => ({ path, ...digest(data), mode: mode(path) })),
  };
}
function descriptor(meta: Meta, archive: ReturnType<typeof digest>, binary: Buffer) {
  return {
    ...meta,
    tag: `squeal--v${meta.version}`,
    asset: `squeal-${meta.platform}.tar.gz`,
    ...archive,
    binarySha256: sha256Of(binary),
    binarySize: binary.length,
  };
}

async function buildHost(outdir: string, version: string) {
  const { metafile } = await build({
    absWorkingDir: REPO_ROOT,
    outdir,
    entryPoints: {
      "runner-host": "src/cli/runner-host-index.ts",
      "coverage-map": "src/core/code/coverage/map-worker.ts",
      "lint-worker": "src/core/lint/provider/worker.ts",
    },
    outExtension: { ".js": ".mjs" },
    bundle: true,
    platform: "node",
    format: "esm",
    target: `node${nodeFloor()}`,
    define: { __SQUEAL_VERSION__: JSON.stringify(version) },
    banner: {
      js: 'import { createRequire as __requireFrom } from "node:module"; const require = __requireFrom(import.meta.url);',
    },
    external: ["vitest", "vitest/*", "@parcel/watcher"],
    loader: { ".wasm": "binary", ".py": "text" },
    plugins: [
      {
        name: "embed-pytest-wasm",
        setup(builder) {
          // The packaged host has no dist/pytest directory. Replace only the
          // Python parser's loader with the embedded bytes; source and plugin
          // builds keep the normal filesystem loader.
          builder.onLoad({ filter: /src\/runners\/python\/wasm\.ts$/ }, () => ({
            contents: `import { PYTHON_GRAMMAR, TREE_SITTER_RUNTIME } from "../pytest/embedded.ts";\nexport const RUNTIME_WASM = "web-tree-sitter.wasm";\nexport const GRAMMAR_WASM = "tree-sitter-python.wasm";\nexport function loadWasm() {\n  if (PYTHON_GRAMMAR !== undefined && TREE_SITTER_RUNTIME !== undefined)\n    return { runtime: TREE_SITTER_RUNTIME, grammar: PYTHON_GRAMMAR };\n  throw new Error("pytest graph: embedded WebAssembly files are missing");\n}`,
            loader: "ts",
            resolveDir: join(REPO_ROOT, "src/runners/python"),
          }));
          builder.onLoad({ filter: /src\/runners\/pytest\/embedded\.ts$/ }, () => ({
            contents: `import pytest from ${JSON.stringify(join(REPO_ROOT, "src/runners/pytest/runtime/squeal_pytest.py"))};\nimport site from ${JSON.stringify(join(REPO_ROOT, "src/runners/pytest/runtime/sitecustomize.py"))};\nimport grammar from ${JSON.stringify(join(REPO_ROOT, "src/runners/python/tree-sitter-python.wasm"))};\nimport runtime from ${JSON.stringify(join(REPO_ROOT, "node_modules/web-tree-sitter/web-tree-sitter.wasm"))};\nexport const SQUEAL_PYTEST = pytest;\nexport const SITECUSTOMIZE = site;\nexport const PYTHON_GRAMMAR = grammar;\nexport const TREE_SITTER_RUNTIME = runtime;`,
            loader: "ts",
            resolveDir: REPO_ROOT,
          }));
        },
      },
    ],
    legalComments: "none",
    metafile: true,
  });
  asciiBundles(metafile, REPO_ROOT);
  const dist = dirname(outdir);
  copyNodeTestRuntime(dist);
  copyJestRuntime(dist);
  copyObserveRuntime(dist);
  copyCoverageRuntime(dist);
  copyCiRuntime(dist);
}

// One canonical ustar subset: short ASCII paths, regular files, epoch mtime,
// root ownership, zero padding. Verify whole headers, not just selected fields.
const block = 512;
const padding = (size: number) => (block - (size % block)) % block;
function header(path: string, size: number) {
  const h = Buffer.alloc(block);
  h.write(path);
  const octal = (n: number, width = 7) => n.toString(8).padStart(width, "0");
  h.write(octal(mode(path)), 100);
  h.write(octal(0), 108);
  h.write(octal(0), 116);
  h.write(octal(size, 11), 124);
  h.write(octal(0, 11), 136);
  h.fill(32, 148, 156);
  h.write("0", 156);
  h.write("ustar", 257);
  h.write("00", 263);
  const sum = h.reduce((sum, n) => sum + n, 0);
  h.write(`${octal(sum, 6)}\0 `, 148);
  return h;
}
function pack(files: Files) {
  const chunks: Buffer[] = [];
  for (const path of paths) {
    const data = files.get(path);
    if (!data?.length) throw new Error(`missing ${path}`);
    chunks.push(header(path, data.length), data, Buffer.alloc(padding(data.length)));
  }
  chunks.push(Buffer.alloc(2 * block));
  if (chunks.reduce((sum, b) => sum + b.length, 0) > limit) throw new Error("bundle too large");
  const gzip = gzipSync(Buffer.concat(chunks));
  gzip[9] = 255; // OS unknown
  return gzip;
}
function unpack(archive: Buffer) {
  const tar = gunzipSync(archive, { maxOutputLength: limit });
  const files: Files = new Map();
  let pos = 0;
  for (const path of paths) {
    const h = tar.subarray(pos, pos + block);
    const size = Number.parseInt(h.toString("ascii", 124, 135), 8);
    if (!Number.isSafeInteger(size) || size <= 0 || !h.equals(header(path, size)))
      throw new Error(`expected regular tar entry ${path} with canonical header`);
    pos += block;
    files.set(path, tar.subarray(pos, pos + size));
    pos += size;
    if (!tar.subarray(pos, pos + padding(size)).equals(Buffer.alloc(padding(size))))
      throw new Error(`bad padding: ${path}`);
    pos += padding(size);
  }
  if (!tar.subarray(pos).equals(Buffer.alloc(2 * block)))
    throw new Error("extra entry or malformed tar ending");
  return files;
}

interface PackOptions {
  target: string;
  binary: string;
  out: string;
  version?: string;
  commit?: string;
}
export async function packageRustBundle(options: PackOptions) {
  const commit =
    options.commit ??
    execFileSync("git", ["--no-replace-objects", "rev-parse", "HEAD"], {
      cwd: REPO_ROOT,
      encoding: "utf8",
    }).trim();
  const meta = metadata({
    target: options.target,
    version: options.version ?? rootVersion(),
    commit,
  });
  const out = safePath(options.out);
  const base = join(out, `squeal-${meta.platform}`);
  const archive = `${base}.tar.gz`;
  const described = `${base}.sha256.json`;
  if (exists(archive) || exists(described)) throw new Error(`output already exists: ${base}`);
  const source = safePath(options.binary);
  binarySize(source);
  const binary = read(source);
  const stage = mkdtempSync(join(tmpdir(), "squeal-pack-"));
  try {
    await buildHost(join(stage, "dist/cli"), meta.version);
    const files: Files = new Map();
    for (const path of paths) {
      if (path === "bundle.json") continue;
      const root = path.startsWith("dist/")
        ? stage
        : path.startsWith("shims/")
          ? join(REPO_ROOT, "rust")
          : REPO_ROOT;
      files.set(path, path === "bin/squeal" ? binary : read(join(root, path)));
    }
    files.set("bundle.json", json(manifest(meta, files)));
    const data = pack(files);
    const desc = descriptor(meta, digest(data), binary);
    mkdirSync(safePath(out), { recursive: true, mode: 0o700 });
    writeFileSync(archive, data, { flag: "wx" });
    try {
      writeFileSync(described, json(desc), { flag: "wx" });
    } catch (error) {
      rmSync(archive);
      throw error;
    }
    return { archive, descriptor: described };
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
}

interface Inputs {
  archive: string;
  descriptor: string;
}
function stageBundle(input: Inputs, dest?: string) {
  const desc = JSON.parse(read(input.descriptor, 65536).toString());
  const meta = metadata(desc);
  const data = read(input.archive);
  const { sha256, size } = digest(data);
  if (sha256 !== desc.sha256 || size !== desc.size)
    throw new Error("archive sha256 or size mismatch");
  const files = unpack(data);
  const binary = files.get("bin/squeal");
  if (!binary || !isDeepStrictEqual(desc, descriptor(meta, { sha256, size }, binary)))
    throw new Error("invalid descriptor or binary mismatch");
  const listed = files.get("bundle.json");
  if (!listed?.equals(json(manifest(meta, files))))
    throw new Error("bundle.json metadata or file mismatch");
  if (dest && exists(dest)) throw new Error(`destination exists: ${dest}`);
  const parent = dest ? dirname(dest) : tmpdir();
  mkdirSync(parent, { recursive: true, mode: 0o700 });
  const stage = mkdtempSync(join(parent, ".squeal-stage-"));
  let activated = false;
  try {
    for (const [path, bytes] of files) {
      const file = join(stage, path);
      mkdirSync(dirname(file), { recursive: true });
      writeFileSync(file, bytes, { flag: "wx" });
      chmodSync(file, mode(path));
    }
    if (dest) {
      if (exists(dest)) throw new Error(`destination exists: ${dest}`);
      renameSync(stage, dest);
      activated = true;
    }
    return meta;
  } finally {
    if (!activated) rmSync(stage, { recursive: true, force: true });
  }
}
export function verifyRustBundle(input: Inputs) {
  return stageBundle(input);
}
export function extractVerifiedRustBundle(input: Inputs & { dest: string }) {
  return stageBundle(input, safePath(input.dest));
}

async function main() {
  const text = { type: "string" } as const;
  const { values: v, tokens } = parseArgs({
    tokens: true,
    options: {
      target: text,
      binary: text,
      out: text,
      version: text,
      commit: text,
      verify: { type: "boolean" },
      extract: text,
      archive: text,
      descriptor: text,
    },
  });
  const keys = Object.keys(v);
  if (keys.length !== tokens.length) throw new Error("duplicate option");
  if (v.archive && v.descriptor && keys.length === 3) {
    const input = { archive: v.archive, descriptor: v.descriptor };
    if (v.extract) return extractVerifiedRustBundle({ ...input, dest: v.extract });
    if (v.verify) return verifyRustBundle(input);
  }
  if (
    v.target &&
    v.binary &&
    v.out &&
    keys.every((key) => ["target", "binary", "out", "version", "commit"].includes(key))
  ) {
    return packageRustBundle({ ...v, target: v.target, binary: v.binary, out: v.out });
  }
  throw new Error(
    "expected --target <triple> --binary <path> --out <dir> [--version <version>] [--commit <sha>] or (--verify | --extract <dir>) --archive <file> --descriptor <file>",
  );
}
if (process.argv[1] && resolve(process.argv[1]) === import.meta.filename) {
  try {
    console.log(JSON.stringify(await main()));
  } catch (error) {
    console.error(`package-rust-bundle: ${error instanceof Error ? error.message : error}`);
    process.exitCode = 1;
  }
}
