import {
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import {
  RUNTIME_ARTIFACT_ASSET,
  RUNTIME_DESCRIPTOR_ASSET,
} from "../src/harness/codex/runtime-release/descriptor.js";
import { sha256Of } from "../src/harness/codex/runtime-release/tree.js";
import { stableRust } from "../src/harness/native-build.js";
import {
  type PackageRuntimeOptions,
  packageCodexRuntime,
  parseArgs,
  releaseGit,
} from "./package-codex-runtime.js";
import { verifyRustBundle } from "./package-rust-bundle.js";

/*
 * 010 D14. Run in the clone, with a private scratch directory as output:
 * pnpm exec tsx scripts/prepare-release.ts [--verify] --commit <full SHA> --out <dir>
 * Use the same Node/zlib build to verify. This checks local bytes only, not
 * review, CI, tags, hub state or publication.
 */
const INSTALLER = "install.sh";
const ASSETS = [INSTALLER, RUNTIME_ARTIFACT_ASSET, RUNTIME_DESCRIPTOR_ASSET];

function rootFile(cwd: string, commit: string, name: string): Buffer {
  const entry = releaseGit(cwd, ["ls-tree", "--full-tree", "-z", commit, "--", name]).toString();
  const blob = /^100(?:644|755) blob ([a-f0-9]{40})\t([^\0]+)\0$/.exec(entry);
  if (!blob?.[1] || blob[2] !== name)
    throw new Error(`${name} at ${commit} must be a regular file`);
  return releaseGit(cwd, ["cat-file", "blob", blob[1]]);
}

function installerAt(cwd: string, commit: string, version: string): Buffer {
  const root: { version?: unknown } | null = JSON.parse(
    rootFile(cwd, commit, "package.json").toString(),
  );
  if (root?.version !== version)
    throw new Error(`package.json at ${commit} must name version ${version}`);
  const installer = rootFile(cwd, commit, INSTALLER);
  const pins = installer
    .toString()
    .split("\n")
    .filter((line) => !/^\s*#/.test(line) && /\bSQUEAL_VERSION\s*=/.test(line));
  if (pins.length !== 1 || pins[0] !== `SQUEAL_VERSION=${version}`) {
    throw new Error(`${INSTALLER} at ${commit} must contain exactly one SQUEAL_VERSION=${version}`);
  }
  return installer;
}

function outputDirectory(cwd: string, path: string, verify: boolean): string {
  const out = resolve(cwd, path);
  if (
    !path.trim() ||
    path.startsWith("--") ||
    path.split(sep).includes("..") ||
    out.split(sep).includes(".git") ||
    realpathSync(dirname(out)) !== dirname(out)
  ) {
    throw new Error(`unsafe output directory: ${path}`);
  }
  const info = lstatSync(out, { throwIfNoEntry: false });
  if (info === undefined && !verify) mkdirSync(out, { mode: 0o700 });
  else if (!info?.isDirectory()) throw new Error(`expected a real output directory: ${out}`);
  if (!verify && readdirSync(out).length) throw new Error(`output directory must be empty: ${out}`);
  return out;
}

// Copy before verifying, then publish only the bytes that were checked. Each
// descriptor binds its archive, binary, inventory, target and source commit.
function rustAssets(stage: string, bundles: string | undefined, version: string, commit: string) {
  if (!stableRust(version)) return [];
  if (!bundles)
    throw Error(`Squeal ${version} requires --bundles <four Rust packages from the release run>`);
  return ["linux-x64", "linux-arm64", "darwin-arm64", "darwin-x64"].flatMap((platform) => {
    const stem = `squeal-${platform}`;
    const archive = `${stem}.tar.gz`,
      descriptor = `${stem}.sha256.json`;
    for (const name of [archive, descriptor]) {
      const path = join(bundles, name);
      if (!lstatSync(path, { throwIfNoEntry: false })?.isFile())
        throw Error(`missing regular release asset: ${path}`);
      writeFileSync(join(stage, name), readFileSync(path), { flag: "wx" });
    }
    const meta = verifyRustBundle({
      archive: join(stage, archive),
      descriptor: join(stage, descriptor),
    });
    if (meta.platform !== platform || meta.commit !== commit || meta.version !== version)
      throw Error(`${stem} does not match ${commit} at ${version}`);
    return [archive, descriptor];
  });
}

/** Pack only in fresh scratch, even on verification. No supplied file or digest selects the expected bytes. */
export function prepareRelease(
  options: PackageRuntimeOptions & { readonly verify?: boolean; readonly bundles?: string },
): string {
  const { commit, cwd = process.cwd(), verify = false } = options;
  const stage = mkdtempSync(join(tmpdir(), "squeal-prepare-release-"));
  try {
    const { version, tag } = packageCodexRuntime({ cwd, commit, out: stage });
    const installer = installerAt(cwd, commit, version);
    const assets = [...ASSETS, ...rustAssets(stage, options.bundles, version, commit)];
    const out = outputDirectory(cwd, options.out, verify);
    const lines = [`Verified local assets for ${tag} from ${commit} (SHA-256):`];
    for (const name of assets) {
      const expected = name === INSTALLER ? installer : readFileSync(join(stage, name));
      const path = join(out, name);
      if (!verify) writeFileSync(path, expected, { flag: "wx" });
      const info = lstatSync(path, { throwIfNoEntry: false });
      if (!info?.isFile() || info.nlink !== 1)
        throw new Error(`expected a single regular file for release assets: ${path}`);
      if (info.size !== expected.length || !readFileSync(path).equals(expected)) {
        throw new Error(`${path} differs from release assets for ${commit}`);
      }
      lines.push(`${sha256Of(expected)}  ${name}`);
    }
    if (readdirSync(out).length !== assets.length)
      throw new Error(`unexpected release assets in ${out}`);
    return lines.join("\n");
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
}

function releaseArgs(argv: readonly string[]) {
  const verify = argv[0] === "--verify";
  try {
    const args = argv.slice(verify ? 1 : 0);
    const at = args.indexOf("--bundles");
    if (at < 0) return { ...parseArgs(args), verify };
    const bundles = args.splice(at, 2)[1];
    if (!bundles || bundles.startsWith("--")) throw new Error("missing bundle directory");
    return { ...parseArgs(args), verify, bundles };
  } catch {
    throw new Error(
      "usage: prepare-release [--verify] --commit <full SHA> --out <scratch directory> [--bundles <directory>]",
    );
  }
}

if (process.argv[1] !== undefined && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    console.log(prepareRelease(releaseArgs(process.argv.slice(2))));
  } catch (error) {
    console.error(`prepare-release: ${error instanceof Error ? error.message : error}`);
    process.exitCode = 1;
  }
}
