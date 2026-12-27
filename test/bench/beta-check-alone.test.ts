import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { afterEach, expect, it } from "vitest";

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

/** Loads the real driver on a prepared trial and runs the suspects of worktree a without Squeal. */
const DRIVER = `
import os, sys
class Uid(int):
    def __format__(self, spec): return 'test-%d' % os.getpid()
uid = Uid(os.getuid()); os.getuid = lambda: uid
sys.path.insert(0, sys.argv.pop(1)); sys.dont_write_bytecode = True
import json, check, alone
lock = check.lock.path
try:
    alone.suspects.update({(check.A, k): set(v) for k, v in json.loads(os.environ['SUSPECTS']).items()})
    alone.alone()
    print('ROWS' + json.dumps([[r['detail'], r['required']] for r in alone.results if 'without Squeal' in r['step']]))
finally:
    lock.unlink(missing_ok=True)
`;

it("says whether each failed test of node:test also fails by itself in every run", () => {
  const top = mkdtempSync(join(tmpdir(), "bca-"));
  dirs.push(top);
  const put = (path: string, text: string) => {
    mkdirSync(dirname(join(top, path)), { recursive: true });
    writeFileSync(join(top, path), text);
  };
  const providerConfig = {
    guestType: "lxc",
    sshKeyPath: join(top, "key"),
    proxyEnv: "SQUEAL_PROXY",
    apiUrl: "https://api.invalid",
    pveNode: "node-of-ours",
    sshJumpHost: "",
    template: "",
    pool: "",
  };
  const pools = { one: { provider: "proxmox", providerConfig } };
  put("home/.config/squeal/remote.json", JSON.stringify({ pools }));
  put("key", "");
  put("w/state.json", JSON.stringify({ release: { stable: "0.1.1" }, ids: {} }));
  put("w/evidence/results.json", "[]");
  put(
    "w/p/a/x.test.cjs",
    `const { test, describe, it } = require("node:test"); const fs = require("node:fs");
    test("no # tool here", () => { throw Error("absent"); });
    describe("outer", () => { it("inner", () => { throw Error("absent"); }); it("good", () => {}); });
    test("sometimes", () => { const n = fs.existsSync("n") ? +fs.readFileSync("n", "utf8") : 0;
      fs.writeFileSync("n", String(n + 1)); if (n % 2) throw Error("odd"); });`,
  );
  const run = (names: string[]) => {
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
          SUSPECTS: JSON.stringify({ "x.test.cjs": names }),
        },
      },
    );
    const rows = JSON.parse(/^ROWS(.*)$/m.exec(printed)?.[1] ?? "[]") as [string, boolean][];
    expect(rows).toHaveLength(1);
    expect(rows[0]?.[1]).toBe(false);
    return rows[0]?.[0] ?? "";
  };
  const same = run(["no # tool here", "outer > inner"]);
  expect(same).toContain("8 of 8 runs failed; the same 2 failed in every run");
  const other = run(["no # tool here", "outer > good", "sometimes"]);
  expect(other).toContain(
    "NOT the same: 2 of 3 did not fail in every run: ['outer > good', 'sometimes']",
  );
});
