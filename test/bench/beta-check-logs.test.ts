import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { afterEach, expect, it } from "vitest";

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

/**
 * Loads the real driver on a prepared trial and calls its rollback. The
 * installer is replaced: it writes the logs anew, as the stable does. The host
 * lock gets a name of its own, so the test and a running check do not meet.
 */
const DRIVER = `
import os, sys
class Uid(int):
    def __format__(self, spec): return 'test-%d' % os.getpid()
uid = Uid(os.getuid()); os.getuid = lambda: uid
sys.path.insert(0, sys.argv.pop(1)); sys.dont_write_bytecode = True
import check
lock = check.lock.path
try:
    check.ids.update({check.A: 'aa', check.B: 'bb'}); check.locked = lambda i: False
    def install(*args, **kw):
        for i in 'aa', 'bb': (check.G / 'logs' / f'daemon-{i}.log').write_text('the stable\\n')
        raise RuntimeError('the test ends here')
    check.run = install
    assert not check.rollback()
    check.keep_logs()
finally:
    lock.unlink(missing_ok=True)
`;

it("keeps the beta's logs of both worktrees from before the rollback, and prints nothing of them", () => {
  const top = mkdtempSync(join(tmpdir(), "bcl-"));
  dirs.push(top);
  const put = (path: string, text: string) => {
    mkdirSync(dirname(join(top, path)), { recursive: true });
    writeFileSync(join(top, path), text);
  };
  const pool = {
    provider: "proxmox",
    providerConfig: {
      guestType: "lxc",
      sshKeyPath: join(top, "key"),
      proxyEnv: "SQUEAL_PROXY",
      apiUrl: "https://api.invalid",
      pveNode: "node-of-ours",
      sshJumpHost: "",
      template: "",
      pool: "",
    },
  };
  put("home/.config/squeal/remote.json", JSON.stringify({ pools: { one: pool } }));
  put("key", "");
  put("w/state.json", JSON.stringify({ release: { stable: "0.1.1" }, ids: {} }));
  put("w/evidence/results.json", "[]");
  for (const id of ["aa", "bb"])
    put(`w/p/a/.git/squeal/logs/daemon-${id}.log`, `the beta's hook of ${id} on node-of-ours\n`);
  const printed = execFileSync(
    "python3",
    [
      "-c",
      DRIVER,
      resolve("bench/beta-check"),
      "cleanup",
      "--work",
      join(top, "w"),
      "--node-bin",
      dirname(process.execPath),
    ],
    {
      encoding: "utf8",
      env: {
        PATH: process.env.PATH,
        HOME: join(top, "home"),
        SQUEAL_PROXY: "http://proxy.invalid",
        SSL_CERT_FILE: join(top, "key"),
      },
    },
  );
  const kept = (path: string) => readFileSync(join(top, "w/evidence/logs", path), "utf8");
  for (const id of ["aa", "bb"]) {
    expect(kept(`beta/daemon-${id}.log`)).toBe(`the beta's hook of ${id} on <node>\n`);
    expect(kept(`daemon-${id}.log`)).toBe("the stable\n");
  }
  expect(printed).toContain("rollback to 0.1.1");
  expect(printed).not.toContain("the beta's hook");
});
