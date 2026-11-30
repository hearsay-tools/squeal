import { execFileSync } from "node:child_process";
import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { ensureGitTree } from "../../../../src/core/runner-host/remote/providers/bootstrap/git-tree.js";
import { ensureNode } from "../../../../src/core/runner-host/remote/providers/bootstrap/node.js";
import { BOOTSTRAP_DEADLINES } from "../../../../src/core/runner-host/remote/providers/bootstrap/timing.js";
import type { SshTarget } from "../../../../src/core/runner-host/remote/ssh.js";
import { fakeSshAt } from "./fake-ssh.js";

/*
 * Spec 029 D2.3 and D2.4: the shared Node bootstrap marks its `PATH` line
 * `squeal-node`, adds none where Agent37's older `squeal-agent37` line is,
 * and names a tool the machine lacks. Over the fake `ssh`; nothing is
 * downloaded.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-bootstrap-node-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const VERSION = "99.2.0";
const LINE = 'export PATH="$HOME/.local/bin:$PATH" # squeal-node';

function script(path: string, lines: readonly string[]): void {
  writeFileSync(path, ["#!/bin/sh", ...lines, ""].join("\n"));
  chmodSync(path, 0o755);
}

/** A `PATH` directory holding links to `tools` only. */
function toolsOnly(dir: string, tools: readonly string[]): string {
  mkdirSync(dir, { recursive: true });
  for (const tool of tools) {
    const found = execFileSync("sh", ["-c", `command -v ${tool}`], { encoding: "utf8" }).trim();
    symlinkSync(found, join(dir, tool));
  }
  return dir;
}

let n = 0;
/** A fake machine; `node` the script its installed Node runs, absent: none installed. */
function machine(options: { node?: readonly string[]; path?: string } = {}) {
  const dir = join(scratch, `m${++n}`);
  const ssh = fakeSshAt(dir);
  if (options.node !== undefined) {
    const bin = join(ssh.home, `.local/node-v${VERSION}/bin`);
    mkdirSync(bin, { recursive: true });
    script(join(bin, "node"), options.node);
  }
  const target: SshTarget = {
    destination: "user@guest",
    env: { ...process.env, PATH: `${ssh.bin}:${options.path ?? process.env.PATH}` },
  };
  return { dir, ssh, target };
}

const lines = (path: string, text: string) =>
  readFileSync(path, "utf8")
    .split("\n")
    .filter((line) => line.includes(text));

describe("the shared Node bootstrap's PATH line (spec 029 D2.3)", { timeout: 30_000 }, () => {
  it("writes one squeal-node line to .bashrc and .profile, and no second on the next run", async () => {
    const m = machine({ node: [`echo v${VERSION}`] });
    await ensureNode(m.target, "node-absent", `v${VERSION}`, 20_000);
    await ensureNode(m.target, "node-absent", `v${VERSION}`, 20_000);
    for (const file of [".bashrc", ".profile"]) {
      expect(lines(join(m.ssh.home, file), "squeal-")).toEqual([LINE]);
    }
  });

  it("adds no line to a login file that has Agent37's squeal-agent37 one", async () => {
    const m = machine({ node: [`echo v${VERSION}`] });
    const old = 'export PATH="$HOME/.local/bin:$PATH" # squeal-agent37';
    for (const file of [".bashrc", ".profile"]) {
      writeFileSync(join(m.ssh.home, file), `${old}\necho kept\n`);
    }
    await ensureNode(m.target, "node-absent", `v${VERSION}`, 20_000);
    for (const file of [".bashrc", ".profile"]) {
      expect(readFileSync(join(m.ssh.home, file), "utf8")).toBe(`${old}\necho kept\n`);
    }
  });
});

describe("a tool the bootstrap needs and the machine lacks (spec 029 D2.4)", {
  timeout: 30_000,
}, () => {
  it("names curl when Node must be downloaded and there is no curl", async () => {
    const path = toolsOnly(join(scratch, "no-curl"), [
      "sh",
      "uname",
      "mktemp",
      "grep",
      "sha256sum",
      "tar",
      "xz",
    ]);
    const m = machine({ path });
    await expect(ensureNode(m.target, "node-absent", `v${VERSION}`, 20_000)).rejects.toThrow(
      /user@guest has no curl: .*image or template/,
    );
  });

  it("names libatomic.so.1 when the installed Node cannot load it", async () => {
    const m = machine({
      node: [
        "echo 'node: error while loading shared libraries: libatomic.so.1: cannot open shared object file' >&2",
        "exit 127",
      ],
    });
    await expect(ensureNode(m.target, "node-absent", `v${VERSION}`, 20_000)).rejects.toThrow(
      /user@guest has no libatomic\.so\.1/,
    );
  });

  it("names git when the tree's .git must be made and there is no git there", async () => {
    const root = join(scratch, "repo");
    mkdirSync(root, { recursive: true });
    const git = (...args: string[]) =>
      execFileSync("git", ["-C", root, ...args], { stdio: "pipe" });
    git("init", "-q");
    writeFileSync(join(root, "a.txt"), "a\n");
    git("add", "a.txt");
    git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "a");
    const path = toolsOnly(join(scratch, "no-git"), ["sh", "mkdir", "cat"]);
    const m = machine({ path });
    await expect(
      ensureGitTree(m.target, join(m.ssh.home, "tree"), root, BOOTSTRAP_DEADLINES),
    ).rejects.toThrow(/user@guest has no git/);
  });
});
