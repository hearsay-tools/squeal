import { spawnSync } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";

const bench = join(import.meta.dirname, "../../bench");
const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

// Only the selector import and Node's inline JSON parsing use the real Node.
// Neither a benchmark entry nor a live Boat CLI is reachable from this PATH.
function stub() {
  const dir = mkdtempSync(join(tmpdir(), "boat-stub-"));
  dirs.push(dir);
  const folder = join(dir, "bench");
  mkdirSync(folder);
  for (const file of ["boat-run.sh", "boat-pair.sh", "boat-remote.sh"]) {
    copyFileSync(join(bench, file), join(folder, file));
  }
  symlinkSync(join(bench, "run-all.mjs"), join(folder, "run-all.mjs"));
  const script = (name: string, text: string) =>
    writeFileSync(join(dir, name), `#!/bin/bash\nset -eu\n${text}\n`, { mode: 0o755 });
  script(
    "node",
    `case "$1" in
   -v) echo v26.13.0 ;;
   -pe|-e|--input-type=module) exec "$REAL_NODE" "$@" ;;
   bench/run-all.mjs) mkdir -p results; echo failed > results/scorecard.md; exit 17 ;;
   *) exit 88 ;;
 esac`,
  );
  script(
    "rustup",
    `[[ "$*" == 'toolchain install 1.100.1 --profile minimal --no-self-update' ]] || exit 99`,
  );
  script("date", `if [[ $1 == +%s ]]; then cat clock; else echo 2026-01-02; fi`);
  writeFileSync(join(dir, "clock"), "1000");
  script(
    "sleep",
    `if [[ $1 == 120 ]]; then [[ $(cat clock) != 25000 ]] || exit 1; echo 25000 > clock; fi`,
  );
  script(
    "boat",
    `echo "$*" >> calls
 case "$1" in
  new) echo '{"id":"stub"}' ;;
  ssh) case "$4" in
    *'model name'*) echo cpu ;;
    *FINISHED*) if [[ -f results/FINISHED ]]; then cat results/FINISHED; else exit 1; fi ;;
    *meta.json*) echo '{}' ;;
    *tail*) [[ $(cat clock) != 25000 ]] || exit 1 ;;
  esac ;;
  scp) tar czf "$3" results ;;
 esac`,
  );
  const run = (...args: string[]) =>
    spawnSync("bash", args, {
      cwd: dir,
      env: { PATH: `${dir}:/usr/bin:/bin`, HOME: dir, REAL_NODE: process.execPath },
      encoding: "utf8",
      timeout: 2500,
    });
  const read = (file: string) => readFileSync(join(dir, file), "utf8").trim();
  return { dir, run, read };
}

it("uses the stock rustup without attempting a self-update", () => {
  const { run } = stub();
  expect(run("bench/boat-pair.sh", "--rust", ".").status).toBe(17);
});

it.each([[], ["--rust"], ["--post-stop-idle"]].map((flags) => ({ flags })))(
  "rejects profiled cells before provisioning: $flags",
  ({ flags }) => {
    const { dir, run } = stub();
    for (const cell of ["churn", "ref,store-7g", "age-store", "ff-known", "@contention"]) {
      const result = run("bench/boat-run.sh", ...flags, "--profile", "oxlint", "--cells", cell);
      expect(result.status, cell).toBe(2);
      expect(existsSync(join(dir, "calls"))).toBe(false);
    }
  },
);

it.each(
  [
    ["node", "bench/run-all.mjs"],
    ["bash", "bench/boat-pair.sh", "--rust", "."],
  ].map((command) => ({ command })),
)(
  "records $command failure even with a scorecard, then fetches and propagates it",
  ({ command }) => {
    const { run, read } = stub();
    const remote = run("bench/boat-remote.sh", "2000", ...command);
    expect(remote.status, remote.stderr).toBe(17);
    expect(read("results/FINISHED")).toBe("17");
    expect(read("results/PARTIAL")).toContain("17");
    const flags = command[0] === "node" ? ["--profile", "oxlint"] : ["--attach", "stub"];
    const result = run("bench/boat-run.sh", ...flags);
    expect(result.status, result.stderr).toBe(17);
    expect(read("calls")).toContain("scp stub:");
  },
);

it("publishes timeout status before launch if the sandbox budget is exhausted", () => {
  const { run, read } = stub();
  expect(run("bench/boat-remote.sh", "999", "true").status).toBe(124);
  expect(read("results/FINISHED")).toBe("124");
  expect(read("results/PARTIAL")).toContain("124");
});

it("records a killed child even before Node starts", () => {
  const { run, read } = stub();
  const result = run("bench/boat-remote.sh", "2000", "bash", "-c", "kill -TERM $$");
  expect(result.status, result.stderr).toBe(143);
  expect(read("results/FINISHED")).toBe("143");
  expect(read("results/PARTIAL")).toContain("143");
});

it.each([true, false])(
  "bounds missing-marker polling (attach: %s)",
  (attach) => {
    const { run, read } = stub();
    const result = run(
      "bench/boat-run.sh",
      ...(attach ? ["--attach", "stub"] : ["--profile", "oxlint", "--cells", "ref"]),
    );
    expect(result.status, result.stderr).toBe(124);
    expect(result.stderr).toContain("FINISHED");
    const calls = read("calls");
    if (!attach) expect(calls).toContain("bash bench/boat-remote.sh");
    expect(calls.match(/FINISHED/g)).toHaveLength(1);
  },
  6000,
);
