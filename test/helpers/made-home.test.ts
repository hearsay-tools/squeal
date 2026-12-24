import { type ChildProcess, spawn } from "node:child_process";
import {
  existsSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  renameSync,
  rmSync,
  symlinkSync,
} from "node:fs";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { end, guard, type Home, madeHome, make, remove, running, signal } from "./made-home.js";

const FOREIGN = "sq-made-foreign-aaaaaa";
const linux = process.platform === "linux";

function home() {
  const of = make("sq-made-");
  onTestFinished(() => rmSync(of.home, { recursive: true, force: true }));
  return of;
}

// A process with just this environment, running once this returns. `sh` with
// `script` keeps it alive under a signal, or gives it arguments to mention.
async function started(env: NodeJS.ProcessEnv, script = "exec sleep 60", ...args: string[]) {
  const child = spawn("/bin/sh", ["-c", `echo up; ${script}`, "sh", ...args], {
    env: { PATH: "/usr/bin:/bin", ...env },
    stdio: ["ignore", "pipe", "ignore"],
  });
  onTestFinished(() => void child.kill("SIGKILL"));
  await new Promise((up) => child.stdout.once("data", up));
  return child;
}
const ended = (child: ChildProcess) =>
  child.exitCode !== null || child.signalCode !== null
    ? Promise.resolve(child.signalCode)
    : new Promise((done) => child.once("exit", (_, name) => done(name)));
const alive = (child: ChildProcess) => {
  expect([child.exitCode, child.signalCode]).toEqual([null, null]);
  process.kill(child.pid as number, 0);
};

describe.runIf(linux)("the processes of a made HOME", () => {
  it("leaves processes alone that only mention the path or begin with it", async () => {
    const of = home();
    const foreign = await Promise.all([
      started({ HOME: `/tmp/${FOREIGN}`, OTHER: of.home, LIST: `HOME=${of.home}` }),
      started({ HOME: `${of.home}2`, XDG_RUNTIME_DIR: `${of.runtime}2` }),
      started({ HOME: `${of.home}/inner` }),
      started({ HOME: `/tmp/${FOREIGN}` }, "while :; do sleep 1; done", of.home),
    ]);
    expect(running(of)).toEqual({ own: [], unproven: [] });
    expect(await end(of, 0)).toEqual([]);
    for (const child of foreign) alive(child);
  });

  it("does not take /tmp/x-12 for /tmp/x-1, in either direction", async () => {
    const one: Home = { home: "/tmp/x-1", runtime: "/tmp/x-1/run-1", node: "" };
    const twelve: Home = { home: "/tmp/x-12", runtime: "/tmp/x-12/run-1", node: "" };
    const [a, b] = [await started({ HOME: one.home }), await started({ HOME: twelve.home })];
    expect(running(one).own.map((p) => p.pid)).toEqual([a.pid]);
    expect(running(twelve).own.map((p) => p.pid)).toEqual([b.pid]);
    expect(await end(one, 0)).toHaveLength(1);
    expect(await ended(a)).toBe("SIGTERM");
    alive(b);
  });

  it("ends and names what holds its HOME, or its runtime folder as a native daemon does", async () => {
    const of = home();
    const plain = await started({ HOME: of.home });
    const daemon = await started({ XDG_RUNTIME_DIR: of.runtime });
    const stubborn = await started({ HOME: of.home }, "trap '' TERM; while :; do sleep 1; done");
    const left = await end(of, 0);
    expect(left.map((name) => Number.parseInt(name, 10)).sort()).toEqual(
      expect.arrayContaining([plain.pid, daemon.pid, stubborn.pid]),
    );
    expect([await ended(plain), await ended(daemon)]).toEqual(["SIGTERM", "SIGTERM"]);
    expect(await ended(stubborn)).toBe("SIGKILL");
  });

  it("does not signal a process that took the number of the one it found", async () => {
    const of = home();
    const child = await started({ HOME: of.home });
    const found = running(of).own.find((p) => p.pid === child.pid);
    if (!found) throw new Error("not found");
    expect(signal({ ...found, start: "1" }, of, "SIGKILL")).toBe(false);
    alive(child);
    expect(signal(found, of, "SIGKILL")).toBe(true);
    expect(await ended(child)).toBe("SIGKILL");
  });

  it("ends nothing and names what is left where no environment can be read", async () => {
    const of = home();
    const child = await started({ HOME: of.home });
    expect(await end(of, 0, "/nonexistent")).toEqual([
      expect.stringMatching(new RegExp(`^${child.pid} `)),
    ]);
    alive(child);
  });

  it("the guard cleans up after a run that says nothing, and only then", async () => {
    const [gone, kept] = [home(), home()];
    const own = await started({ HOME: gone.home });
    const foreign = await started({ HOME: `/tmp/${FOREIGN}`, OTHER: gone.home });
    const still = await started({ HOME: kept.home });
    const [silent, told] = [guard(gone), guard(kept)];
    silent.child.stdin.end();
    told.done();
    await Promise.all([ended(silent.child), ended(told.child)]);
    expect(await ended(own)).toBe("SIGTERM");
    expect(existsSync(gone.home)).toBe(false);
    alive(foreign);
    alive(still);
    expect(existsSync(kept.home)).toBe(true);
  });

  it("the guard leaves a folder made again under the name, told or not", async () => {
    for (const told of [true, false]) {
      const of = home();
      const { child, done } = guard(of);
      rmSync(of.home, { recursive: true });
      mkdirSync(join(of.home, "another's"), { recursive: true });
      if (told) done();
      else child.stdin.end();
      await ended(child);
      expect(existsSync(join(of.home, "another's")), `told: ${told}`).toBe(true);
    }
  });

  it("a normal end releases the guard before it ends or removes anything", async () => {
    const of = madeHome("sq-made-");
    const { child, close } = of;
    await started({ HOME: of.home });
    const closing = close();
    await ended(child);
    // The process still runs, for `end` waits for it.
    expect(running(of).own).toHaveLength(1);
    expect(existsSync(of.home)).toBe(true);
    process.kill(running(of).own[0]?.pid as number, "SIGTERM");
    expect(await closing).toEqual([]);
    expect(existsSync(of.home)).toBe(false);
  });
});

describe("the folder of a made HOME", () => {
  it("goes when it is the folder that was made", () => {
    const of = home();
    mkdirSync(of.runtime);
    remove(of);
    expect(existsSync(of.home)).toBe(false);
  });

  it("stays when a link or another folder is at its path", () => {
    const [of, other] = [home(), home()];
    mkdirSync(other.runtime);
    const moved = `${of.home}-moved`;
    onTestFinished(() => rmSync(moved, { recursive: true, force: true }));
    renameSync(of.home, moved);
    symlinkSync(other.home, of.home);
    remove(of);
    expect(existsSync(other.runtime)).toBe(true);
    rmSync(of.home);
    mkdirSync(join(of.home, "kept"), { recursive: true });
    remove(of);
    expect(existsSync(join(of.home, "kept"))).toBe(true);
  });

  it("is told from a later one that got the same inode by when it was made", () => {
    const of = home();
    const { dev, ino, birthtimeNs } = lstatSync(of.home, { bigint: true });
    expect(of.node).toBe(`${dev}:${ino}:${birthtimeNs}`);
    remove({ ...of, node: `${dev}:${ino}:${birthtimeNs - 1n}` });
    expect(existsSync(of.home)).toBe(true);
  });

  it("nothing goes and nothing ends without a home", async () => {
    const none = { home: "", runtime: "", node: "" };
    remove(none);
    remove({ ...none, home: "/tmp" });
    expect(running(none)).toEqual({ own: [], unproven: [] });
    expect(await end(none, 0)).toEqual([]);
    expect(existsSync("/tmp")).toBe(true);
    expect(readFileSync("package.json", "utf8")).not.toBe("");
  });
});
