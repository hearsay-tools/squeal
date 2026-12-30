import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { afterEach, expect, it } from "vitest";

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

/**
 * A boat CLI with one sandbox, which is the folder `home`. The check itself is
 * replaced: it leaves a result and the exit code CHECK, or never ends.
 */
const BOAT = `#!/bin/bash
echo "$*" >>"$TOP/calls"
case $1 in
  new) touch "$TOP/alive"; echo '{"id":"one"}' ;;
  delete) [ -n "$STUCK" ] || rm -f "$TOP/alive" ;;
  list) [ -e "$TOP/alive" ] && echo '{"sandboxes":[{}]}' || echo '{"sandboxes":[]}' ;;
  ssh)
    cd "$TOP/home"
    if [[ $4 == *boat-sandbox.sh* ]]; then
      echo "$4" >>"$TOP/calls"
      tar xf bc.tar; mkdir -p started bc/w/evidence
      echo VERDICT >bc/run.log; echo '{}' >bc/w/result.json; echo '[]' >bc/w/evidence/results.json
      [ -z "$CHECK" ] || echo "$CHECK" >bc/FINISHED
    elif [[ -n $LOST && $4 == cat*bc.tar ]]; then cat >/dev/null
    else bash -c "$4"; fi ;;
esac
`;

function start(env: Record<string, string>, ...options: string[]) {
  const top = mkdtempSync(join(tmpdir(), "bcb-"));
  dirs.push(top);
  for (const dir of ["bin", "home", "package", "tmp"]) mkdirSync(join(top, dir));
  writeFileSync(join(top, "bin/boat"), BOAT, { mode: 0o755 });
  writeFileSync(join(top, "bin/sleep"), "#!/bin/sh\nexec /bin/sleep 0.05\n", { mode: 0o755 });
  writeFileSync(join(top, "package/squeal-linux-x64.tar.gz"), "the package");
  writeFileSync(join(top, "package/squeal-linux-x64.sha256.json"), "{}");
  writeFileSync(join(top, "package/private"), "");
  const digest = createHash("sha256").update("the package").digest("hex");
  const child = spawn(
    "bash",
    [
      resolve("bench/beta-check/boat-run.sh"),
      ...options,
      join(top, "package"),
      "a".repeat(40),
      digest,
      join(top, "out"),
    ],
    {
      stdio: "ignore",
      env: {
        PATH: `${join(top, "bin")}:${process.env.PATH}`,
        TMPDIR: join(top, "tmp"),
        TOP: top,
        ...env,
      },
    },
  );
  const ended = new Promise<number | null>((done) => child.on("exit", done));
  return { top, child, ended, alive: () => existsSync(join(top, "alive")) };
}

it("brings the result back, exits with the check's code and deletes its sandbox", async () => {
  const run = start({ CHECK: "1" });
  expect(await run.ended).toBe(1);
  expect(run.alive()).toBe(false);
  for (const file of ["result.json", "evidence/results.json", "run.log", "sandbox.txt"])
    expect(existsSync(join(run.top, "out", file)), file).toBe(true);
  // Only the package's two files and the scripts were sent.
  expect(existsSync(join(run.top, "home/bc/harness/check.py"))).toBe(true);
  expect(existsSync(join(run.top, "home/bc/package/squeal-linux-x64.tar.gz"))).toBe(true);
  expect(existsSync(join(run.top, "home/bc/package/private"))).toBe(false);
  expect(readFileSync(join(run.top, "calls"), "utf8")).toMatch(/^new .*--no-env/);
});

it.each([3, 4, 6, 10])("starts %i trees without a new snapshot", async (trees) => {
  const options = trees === 3 ? [] : ["--trees", String(trees)];
  const run = start({ CHECK: "0" }, "--snapshot", "a-store", ...options);
  expect(await run.ended).toBe(0);
  const calls = readFileSync(join(run.top, "calls"), "utf8");
  expect(calls).toMatch(/^new --from a-store .*--no-env --no-snapshots/);
  expect(calls).toMatch(/boat-sandbox\.sh a{40} [0-9a-f]{64} [0-9.]+ store /);
  expect(calls).toContain(`store ${trees} >bc/run.log`);
  expect(run.alive()).toBe(false);
});

it("deletes its sandbox when the upload never arrives", async () => {
  const run = start({ CHECK: "0", LOST: "1" });
  expect(await run.ended).toBe(3);
  expect(run.alive()).toBe(false);
});

it("deletes its sandbox after a signal", async () => {
  const run = start({});
  while (!existsSync(join(run.top, "home/started"))) await new Promise((r) => setTimeout(r, 20));
  run.child.kill("SIGTERM");
  expect(await run.ended).toBe(2);
  expect(run.alive()).toBe(false);
});

it("says so when a passed check leaves its sandbox behind", async () => {
  const run = start({ CHECK: "0", STUCK: "1" });
  expect(await run.ended).toBe(4);
  expect(run.alive()).toBe(true);
});
