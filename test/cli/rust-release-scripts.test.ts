import { execFileSync, spawnSync } from "node:child_process";
import {
  copyFileSync,
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";
import { parseYaml } from "../ci-action/workflow-yaml.js";

const sign = "scripts/macos-sign-binary.sh";
const scratch: string[] = [];
function temp() {
  const dir = mkdtempSync(join(tmpdir(), "rust release-"));
  scratch.push(dir);
  return dir;
}
afterEach(() => {
  for (const dir of scratch.splice(0)) rmSync(dir, { recursive: true, force: true });
});

it("signing is a no-op off macOS or with --dry-run, and ad-hoc without secrets", () => {
  execFileSync("bash", ["-n", sign]);
  expect(statSync(sign).mode & 0o111).toBe(0o111);
  expect(statSync(sign).mode & 0o002).toBe(0);
  const dir = temp();
  const binary = join(dir, "squeal");
  writeFileSync(binary, "fixture");
  const env = { PATH: `${dir}:${process.env.PATH}`, HOME: dir, TMPDIR: dir };
  writeFileSync(join(dir, "uname"), "#!/bin/sh\necho Linux\n", { mode: 0o755 });
  expect(execFileSync(sign, [binary], { env, encoding: "utf8" })).toMatch(/not macOS/);
  writeFileSync(join(dir, "uname"), "#!/bin/sh\necho Darwin\n");
  writeFileSync(join(dir, "codesign"), '#!/bin/sh\necho "$*"\n', { mode: 0o755 });
  const dry = execFileSync(sign, ["--dry-run", binary], { env, encoding: "utf8" });
  expect(dry).toMatch(/dry-run/);
  expect(dry).not.toContain("--sign");
  const adHoc = execFileSync(sign, [binary], { env, encoding: "utf8" });
  expect(adHoc).toContain(`--force --sign - ${binary}`);
  expect(adHoc).toContain("no Apple signing secrets configured; applied ad-hoc signature");
});

it.each(["Accepted", "Invalid"])(
  "notary %s: checks the verdict and removes key material",
  (status) => {
    const dir = temp();
    const binary = join(dir, "squeal");
    writeFileSync(binary, "fixture");
    for (const [command, body] of Object.entries({
      uname: "echo Darwin",
      uuidgen: "echo keychain-password",
      base64: "cat",
      security: 'echo "$*" >&2; echo "$1" >> "$HOME/log"',
      codesign: 'echo "$*" >&2; echo "$2" >> "$HOME/log"',
      ditto: "true",
      xcrun: 'echo "$*" >&2; echo "$1 $2 $4" >> "$HOME/log"',
      plutil: `echo ${status}`,
    })) {
      writeFileSync(join(dir, command), `#!/bin/sh\n${body}\n`, { mode: 0o755 });
    }
    const result = spawnSync(sign, [binary], {
      encoding: "utf8",
      env: {
        PATH: `${dir}:${process.env.PATH}`,
        HOME: dir,
        TMPDIR: dir,
        APPLE_SIGNING_CERTIFICATE_P12: "private-cert",
        APPLE_SIGNING_CERTIFICATE_PASSWORD: "private-password",
        APPLE_SIGNING_IDENTITY: "private-identity",
        APPLE_NOTARY_KEY: "private-key",
        APPLE_NOTARY_KEY_ID: "private-id",
        APPLE_NOTARY_ISSUER_ID: "private-issuer",
      },
    });
    expect(result.status).toBe(status === "Accepted" ? 0 : 1);
    expect(result.stdout + result.stderr).not.toMatch(/private-|keychain-password/);
    expect(readFileSync(join(dir, "log"), "utf8")).toContain(
      "import\nset-key-partition-list\n--options\n--strict\nnotarytool submit --wait\ndelete-keychain\n",
    );
    expect(readdirSync(dir).filter((name) => name.startsWith("squeal-sign."))).toEqual([]);
  },
);

const smoke = "scripts/smoke-rust-bundle.sh";
function bundleFixture(version = JSON.parse(readFileSync("package.json", "utf8")).version) {
  const dir = temp();
  for (const folder of ["bin", "dist/cli", "shims/client", "shims/pi", "shims/opencode"]) {
    mkdirSync(join(dir, folder), { recursive: true });
  }
  for (const shim of ["client", "pi", "opencode"]) {
    copyFileSync(`rust/shims/${shim}/index.mjs`, join(dir, `shims/${shim}/index.mjs`));
  }
  writeFileSync(join(dir, "dist/cli/runner-host.mjs"), "");
  writeFileSync(join(dir, "bundle.json"), `${JSON.stringify({ schemaVersion: 1, version })}\n`);
  return dir;
}

it("the smoke isolates the fixture, rejects a false green status and stops on failure", () => {
  execFileSync("bash", ["-n", smoke]);
  expect(statSync(smoke).mode & 0o111).toBe(0o111);
  expect(statSync(smoke).mode & 0o002).toBe(0);
  const dir = bundleFixture("0.1.812");
  writeFileSync(
    join(dir, "bin/squeal"),
    `#!/usr/bin/env node
const fs = require('node:fs');
const assert = require('node:assert/strict');
const {dirname} = require('node:path');
const log = __dirname + '/log';
fs.appendFileSync(log, process.argv.slice(2).join(' ') + '\\n');
if (process.argv[2] === '--version') {
  console.log('0.1.812');
}
if (process.argv[2] === 'start') {
  for (const key of ['HOME','TMPDIR','XDG_RUNTIME_DIR','XDG_STATE_HOME','XDG_CACHE_HOME']) {
    assert.equal(dirname(process.env[key]), dirname(process.cwd()));
    assert(fs.statSync(process.env[key]).isDirectory());
  }
  assert.equal(fs.statSync(process.env.XDG_RUNTIME_DIR).mode & 0o777, 0o700);
  assert.equal(process.env.SQUEAL_RUNNER_HOST, undefined);
  assert.equal(process.env.GIT_NO_REPLACE_OBJECTS, '1');
  fs.writeFileSync(log + '.cwd', process.cwd());
}
if (process.argv[2] === 'status') {
  fs.mkdirSync('.git/squeal');
  new (require('node:sqlite').DatabaseSync)('.git/squeal/store.sqlite').exec(\`
    CREATE TABLE checks (id, test_path, kind, full_name);
    CREATE TABLE results (check_id, outcome);
    INSERT INTO checks VALUES (1, 'a.test.mjs', 'test', 'bundle smoke');
    INSERT INTO results VALUES (1, 'fail');
  \`);
}
`,
    { mode: 0o755 },
  );
  const result = spawnSync(smoke, [dir], {
    encoding: "utf8",
    env: { ...process.env, SQUEAL_RUNNER_HOST: "outside", GIT_DIR: "/invalid" },
  });
  expect(result.status).toBe(1);
  expect(result.stderr).toContain("no recorded pass");
  expect(readFileSync(join(dir, "bin/log"), "utf8")).toBe(
    "--version\nstart\nstatus --wait 20000 a.test.mjs\nstop\n",
  );
  expect(existsSync(readFileSync(join(dir, "bin/log.cwd"), "utf8").trim())).toBe(false);
});

it("the smoke rejects a binary whose --version disagrees with bundle.json", () => {
  const dir = bundleFixture("0.1.813");
  writeFileSync(join(dir, "bin/squeal"), "#!/bin/sh\necho 0.1.812\n", { mode: 0o755 });
  const result = spawnSync(smoke, [dir], { encoding: "utf8" });
  expect(result.status).toBe(1);
  expect(result.stderr).toContain(
    "bin/squeal --version (0.1.812) != bundle.json version (0.1.813)",
  );
});

const local = ["rust/target/debug/squeal", "rust/target/release/squeal"].find((path) =>
  existsSync(path),
);
it.skipIf(!local)(
  "runs the local native binary with a fixture runner-host bundle",
  () => {
    const dir = bundleFixture();
    copyFileSync(String(local), join(dir, "bin/squeal"));
    // Before packaging, the committed CLI implements the same runner-host entry point.
    const dist = "plugins/claude-code/dist";
    copyFileSync(`${dist}/cli/squeal.mjs`, join(dir, "dist/cli/runner-host.mjs"));
    for (const name of ["node-test", "observe", "coverage", "ci"]) {
      cpSync(`${dist}/${name}`, join(dir, "dist", name), { recursive: true });
    }
    const output = execFileSync(smoke, [dir], { encoding: "utf8" });
    expect(output).toContain("recorded pass: a.test.mjs");
    expect(output).toContain("ci record + export ok");
  },
  90_000,
);

it("runs the verified bundle on each native runner, including ARM Linux with 64K pages", () => {
  const workflow = parseYaml(readFileSync(".github/workflows/rust-release.yml", "utf8")) as {
    permissions: Record<string, string>;
    jobs: {
      bundle: {
        "runs-on": string;
        strategy: { matrix: { include: Record<string, string>[] } };
        steps: { if?: string; run?: string; uses?: string; with?: Record<string, string> }[];
      };
    };
  };
  expect(workflow.permissions).toEqual({ contents: "read" });
  const job = workflow.jobs.bundle;
  expect(job["runs-on"]).toMatch(/^\$\{\{ matrix\.os \}\}$/);
  expect(job.strategy.matrix.include).toEqual([
    { platform: "linux-x64", os: "ubuntu-24.04", target: "x86_64-unknown-linux-musl" },
    { platform: "linux-arm64", os: "ubuntu-24.04-arm", target: "aarch64-unknown-linux-musl" },
    { platform: "darwin-arm64", os: "macos-26", target: "aarch64-apple-darwin" },
    { platform: "darwin-x64", os: "macos-26", target: "x86_64-apple-darwin" },
  ]);
  const find = (command: string) => {
    const step = job.steps.find((s) => s.run?.includes(command));
    expect(step, command).toBeDefined();
    return step;
  };
  const linux = find("musl-tools");
  expect(linux?.if).toBe("runner.os == 'Linux'");
  expect(linux?.run).toMatch(/aarch64-unknown-linux-musl[\s\S]*JEMALLOC_SYS_WITH_LG_PAGE=16/);
  for (const arch of ["aarch64", "x86_64"]) {
    expect(linux?.run).toContain(`CC_${arch}_unknown_linux_musl=musl-gcc`);
    expect(linux?.run).toContain(
      `CARGO_TARGET_${arch.toUpperCase()}_UNKNOWN_LINUX_MUSL_LINKER=musl-gcc`,
    );
  }
  expect(linux?.run).toContain("RUSTFLAGS=-C target-feature=+crt-static");
  expect(find("cargo build --locked --release --target")?.if).toBeUndefined();
  expect(find(sign)?.if).toBe("runner.os == 'macOS'");
  expect(find("scripts/verify-rust-binary.ts")?.run).toContain("--check-tree");
  expect(find("scripts/package-rust-bundle.ts")?.run).toMatch(/--verify[\s\S]*--extract/);
  const live = find(smoke);
  expect(live?.if).toBeUndefined();
  expect(live?.run).toMatch(/darwin-x64.*arch -x86_64/);
  expect(job.steps.at(-1)?.uses).toBe("actions/upload-artifact@v4");
  expect(job.steps.at(-1)?.with?.path).toMatch(/\.tar\.gz\n.*\.sha256\.json/);
  expect(readFileSync("rust/Cargo.toml", "utf8")).toMatch(
    /\[profile.release\]\s+strip = "symbols"/,
  );
});

it.each(["bin/squeal-dev", "dist/cli/squeal.mjs"])(
  "refuses an extra %s before starting",
  (path) => {
    const dir = bundleFixture();
    writeFileSync(join(dir, "bin/squeal"), "#!/bin/sh\nexit 20\n", { mode: 0o755 });
    writeFileSync(join(dir, path), "");
    const result = spawnSync(smoke, [dir], { encoding: "utf8" });
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(`unexpected ${path}`);
  },
);
