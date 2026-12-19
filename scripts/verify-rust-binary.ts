import { execFileSync } from "node:child_process";
import { lstatSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { parseArgs } from "node:util";

// Also used by the packager. This script runs directly under Node, without tsx.
const platforms = new Map([
  ["x86_64-unknown-linux-musl", "linux-x64"],
  ["aarch64-unknown-linux-musl", "linux-arm64"],
  ["aarch64-apple-darwin", "darwin-arm64"],
  ["x86_64-apple-darwin", "darwin-x64"],
]);

export function platformFor(target: string): string {
  const platform = platforms.get(target);
  if (!platform) throw new Error(`unsupported release target: ${target}`);
  return platform;
}

export function binarySize(path: string): number {
  const stat = lstatSync(path);
  if (basename(path) === "squeal-dev" || !stat.isFile() || !stat.size) {
    throw new Error(`expected a regular, nonempty shipping binary, not ${path}`);
  }
  return stat.size;
}

export function checkMusl(dynamic: string, program: string): void {
  if (/\bNEEDED\b/.test(dynamic)) throw new Error("musl binary has NEEDED libraries");
  if (/\bINTERP\b/.test(program)) throw new Error("musl binary has an INTERP header");
  // Static PIE can have a dynamic section. Insist that both tools recognized the ELF.
  if (
    !/no dynamic section|Dynamic section at offset/.test(dynamic) ||
    !/^\s*LOAD\s/m.test(program)
  ) {
    throw new Error("incomplete readelf output");
  }
}

export function checkDarwin(output: string): void {
  const [header, ...lines] = output.trim().split("\n");
  if (!header?.endsWith(":") || lines.length === 0) throw new Error("incomplete otool -L output");
  for (const line of lines) {
    const path = line.trim().split(" (compatibility version")[0] ?? "";
    if (
      !/^\/(usr\/lib|System\/Library)\//.test(path) ||
      path.split("/").includes("..") ||
      /openssl|libssl|libcrypto/i.test(path)
    ) {
      throw new Error(`unexpected Darwin linkage: ${line}`);
    }
  }
}

export function checkCargoTree(tree: string): void {
  const denied = /^\s*(openssl-sys|native-tls|aws-lc-rs|tokio|reqwest|hyper)\s/m.exec(
    tree,
  );
  if (denied) throw new Error(`forbidden dependency: ${denied[1]}`);
  if (!/^squeal-cli v\d/.test(tree)) throw new Error("missing squeal-cli dependency tree");
}

function run(tool: string, args: string[]): string {
  const output = execFileSync(tool, args, {
    cwd: join(import.meta.dirname, "../rust"),
    env: { ...process.env, LC_ALL: "C" },
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
  });
  console.log(`$ ${tool} ${args.join(" ")}`);
  process.stdout.write(output);
  return output;
}

function main(): void {
  const { values } = parseArgs({
    options: {
      target: { type: "string" },
      binary: { type: "string" },
      "check-tree": { type: "boolean" },
    },
  });
  if (!values.target || !values.binary)
    throw new Error("expected --target <triple> --binary <file> [--check-tree]");
  const platform = platformFor(values.target);
  const binary = resolve(values.binary);
  const size = binarySize(binary);
  console.log(`${platform}: ${size} bytes (${(size / 2 ** 20).toFixed(3)} MiB)`);
  if (platform.startsWith("linux-")) {
    checkMusl(run("readelf", ["-d", binary]), run("readelf", ["-l", binary]));
  } else {
    checkDarwin(run("otool", ["-L", binary]));
  }
  if (values["check-tree"]) {
    checkCargoTree(
      run("cargo", [
        "tree",
        "--locked",
        "--target",
        values.target,
        "-e",
        "normal",
        "-p",
        "squeal-cli",
        "--prefix",
        "none",
        "--color",
        "never",
      ]),
    );
  }
}

if (process.argv[1] && resolve(process.argv[1]) === import.meta.filename) {
  try {
    main();
  } catch (error) {
    console.error(`verify-rust-binary: ${error instanceof Error ? error.message : error}`);
    process.exitCode = 1;
  }
}
