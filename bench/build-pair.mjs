// Run inside the sandbox. Never reuse an installed daemon or a cargo target directory.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

const digest = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");
export function buildPair(o, plugins) {
  if (plugins.length !== 1 || process.version !== "v26.13.0")
    throw Error("Rust pairing requires one plugin and Node 26.13.0");
  const ts = plugins[0];
  ts.dir = resolve(ts.dir);
  const source = mkdtempSync(`${resolve(o.out)}-source-`);
  const archive = o.archive ?? join(source, "source.tar.gz");
  const read = (cmd, args, cwd) => execFileSync(cmd, args, { encoding: "utf8", cwd }).trim();
  const sha = o.archive
    ? o.rust
    : read("bash", [join(import.meta.dirname, "archive-rust.sh"), o.rust, archive]);
  const baseline = o["ts-sha"] ?? read("git", ["rev-parse", "HEAD"], ts.dir);
  if (![baseline, sha].every((x) => /^[a-f0-9]{40}$/.test(x))) throw Error("missing paired SHA");
  execFileSync("tar", ["xzf", archive, "-C", source]);
  const cwd = join(source, "rust");
  const rustc = read("rustc", ["-Vv"], cwd),
    cargo = read("cargo", ["-V"], cwd);
  const probe = (cmd) =>
    execFileSync(cmd, ["--version"], {
      cwd: source,
      env: { PATH: process.env.PATH, HOME: source, GIT_NO_REPLACE_OBJECTS: "1" },
      encoding: "utf8",
    }).trim();
  const version = JSON.parse(readFileSync(join(source, "package.json"))).version;
  // A stable release beside a beta: the Rust leg then runs with the beta's own plugin.
  const dir = o["rust-plugin"] ? resolve(o["rust-plugin"]) : ts.dir;
  const own = JSON.parse(readFileSync(join(dir, "package.json"))).version;
  if (
    !rustc.startsWith("rustc 1.100.1 ") ||
    !cargo.startsWith("cargo 1.100.1 ") ||
    version !== own ||
    probe(join(ts.dir, "bin/squeal")) !== ts.version
  )
    throw Error(`paired version mismatch: ${version}, ${ts.version}, ${rustc}, ${cargo}`);
  const target = /^host: (.+)$/m.exec(rustc)[1];
  execFileSync(
    "cargo",
    ["build", "--release", "--locked", "-j", "2", "-p", "squeal-cli", "--bin", "squeal"],
    {
      cwd,
      stdio: "inherit",
    },
  );
  const bin = join(cwd, "target/release/squeal");
  if (probe(bin) !== version) throw Error("wrong release binary");
  Object.assign(ts, {
    backend: "ts",
    label: `ts-${baseline.slice(0, 12)}`,
    sha: baseline,
    bundleSha256: digest(join(ts.dir, "dist/cli/squeal.mjs")),
    launcherSha256: digest(join(ts.dir, "bin/squeal")),
  });
  plugins.push({
    dir,
    version,
    backend: "rust",
    label: `rust-${sha.slice(0, 12)}`,
    sha,
    target,
    allocator: "jemalloc",
    rustc,
    cargo,
    archiveSha256: digest(archive),
    binSha256: digest(bin),
  });
  return ["--squeal-bin", bin];
}
export function pairBudget(cell, elapsed) {
  // TS maxima plus post-Stop residence on both legs. Reforecast from measured pairs.
  // A used-store pair also makes its store, and may rerun every test in both worktrees.
  const minutes = cell.used === "full" ? 50 : cell.files >= 2000 ? 13 : 10;
  const estimate = 2 * 60000 * (minutes + (cell.postStop ? 7 : 0));
  return 1.25 * Math.max(estimate, elapsed ?? 0);
}
