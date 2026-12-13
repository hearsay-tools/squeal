import { chmodSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/*
 * Spec 029 D2.5: the fake `ssh` every remote test shares (first in
 * `agent37-api-mock.ts`, spec 026 row 026-15). Nothing reaches the network
 * or the real `~/.ssh`.
 */

/**
 * A fake `ssh` in `<dir>/bin`: by default it records its arguments as one JSON line
 * in `<dir>/ssh.jsonl`, skips its options as ssh would take them, and runs
 * the command with `sh -c` in `<dir>/home`, as a login would in its home.
 */
export function fakeSshAt(
  dir: string,
  { recordArgs = true } = {},
): { bin: string; home: string; argv: () => string[][] } {
  const bin = join(dir, "bin");
  const home = join(dir, "home");
  const runtime = join(dir, "runtime");
  const log = join(dir, "ssh.jsonl");
  mkdirSync(bin, { recursive: true });
  mkdirSync(home, { recursive: true });
  mkdirSync(runtime, { recursive: true });
  const ssh = join(bin, "ssh");
  writeFileSync(
    ssh,
    [
      "#!/bin/sh",
      recordArgs
        ? `${JSON.stringify(process.execPath)} -e 'require("fs").appendFileSync(process.argv[1], JSON.stringify(process.argv.slice(2)) + "\\n")' ${JSON.stringify(log)} "$@"`
        : "",
      'while [ $# -gt 0 ]; do case "$1" in -T) shift ;; -o|-i) shift 2 ;; *) break ;; esac; done',
      // Review 0.1.622 B1: give the fake remote its own XDG_RUNTIME_DIR so its
      // runner hosts use a remote capacity pool separate from the local daemon's.
      `cd ${JSON.stringify(home)} && HOME=${JSON.stringify(home)} XDG_RUNTIME_DIR=${JSON.stringify(runtime)} exec sh -c "$2"`,
      "",
    ].join("\n"),
  );
  chmodSync(ssh, 0o755);
  return {
    bin,
    home,
    argv: () => {
      try {
        return readFileSync(log, "utf8")
          .trim()
          .split("\n")
          .filter((line) => line !== "")
          .map((line) => JSON.parse(line) as string[]);
      } catch {
        return [];
      }
    },
  };
}
