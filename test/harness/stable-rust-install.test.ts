// 032-1170: the installation that a plugin starts by itself has no reader. What
// refuses or ends it must reach the user, and what it leaves half done must be
// repaired by the next session or command: this user never ran install.sh.
import { execFileSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readlinkSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { expect, it, vi } from "vitest";
import { type Fixture, fixture, release, version } from "./stable-fixture.js";

const paths = ({ home, claude }: Fixture) => ({
  native: join(home, ".local/share/squeal/native"),
  outcome: join(home, ".local/state/squeal/install.json"),
  start: join(claude, "dist/session-start.mjs"),
  prompt: join(claude, "dist/user-prompt-submit.mjs"),
  cli: join(claude, "dist/cli/squeal.mjs"),
});
const said = (stdout: string) => JSON.parse(stdout).hookSpecificOutput;
const failed = (file: string) => {
  try {
    return typeof JSON.parse(readFileSync(file, "utf8")).error === "string";
  } catch {
    return false;
  }
};
const session = (id: string) => JSON.stringify({ session_id: id });

it("a refusal reaches the same session at its next prompt, and every later one at its start", {
  timeout: 30000,
}, async () => {
  const f = await fixture();
  const { outcome, start, prompt, cli } = paths(f);
  const first = said(f.run([start], session("one")).stdout);
  expect(first.additionalContext).toContain("Not watching tests yet");
  await vi.waitFor(() => expect(failed(outcome)).toBe(true), { timeout: 10000 });
  // The real reason: the release cannot be read where it should be.
  const reason = "offline/squeal-";
  const told = said(f.run([prompt], session("one")).stdout);
  expect(told.hookEventName).toBe("UserPromptSubmit");
  expect(told.additionalContext).toContain(reason);
  expect(told.additionalContext).toContain("squeal update");
  expect(f.run([prompt], session("one")).stdout).toBe("");
  const next = said(f.run([start], session("two")).stdout);
  expect(next.hookEventName).toBe("SessionStart");
  expect(next.additionalContext).toContain(reason);
  expect(next.additionalContext).toContain("squeal update");
  // By hand it says the same.
  const update = f.run([cli, "update"], "", 15000);
  expect(update.status).toBe(1);
  expect(update.stderr).toContain(reason);
});

it("an installation that was cut off without a word is told and tried again", {
  timeout: 30000,
}, async () => {
  const f = await fixture();
  await release(f);
  const { native, outcome, start } = paths(f);
  writeFileSync(join(f.home, "held"), "");
  f.run([start]);
  await vi.waitFor(() => expect(existsSync(join(f.home, "reached"))).toBe(true), {
    timeout: 10000,
  });
  const { pid } = JSON.parse(readFileSync(outcome, "utf8"));
  process.kill(-pid, "SIGKILL");
  rmSync(join(f.home, "held"));
  await vi.waitFor(() => expect(() => process.kill(pid, 0)).toThrow(), { timeout: 5000 });
  expect(said(f.run([start]).stdout).additionalContext).toContain("cut off");
  await vi.waitFor(
    () => {
      expect(existsSync(join(native, "current"))).toBe(true);
      expect(existsSync(outcome)).toBe(false);
    },
    { timeout: 10000 },
  );
});

it("Ctrl-C ends the command that installs, not the switch, and the command says what it does", {
  timeout: 30000,
}, async () => {
  const f = await fixture();
  await release(f);
  const { native, cli } = paths(f);
  writeFileSync(join(f.home, "held"), "");
  const command = f.start([cli, "status"], { detached: true, stdio: ["ignore", "ignore", "pipe"] });
  let stderr = "";
  command.stderr?.on("data", (data) => {
    stderr += data;
  });
  const ended = new Promise((done) => command.once("exit", (_, signal) => done(signal)));
  await vi.waitFor(() => expect(existsSync(join(f.home, "reached"))).toBe(true), {
    timeout: 10000,
  });
  expect(stderr).toContain(`installing ${version}`);
  process.kill(-(command.pid as number), "SIGINT");
  expect(await ended).toBe("SIGINT");
  rmSync(join(f.home, "held"));
  await vi.waitFor(
    () => {
      expect(readlinkSync(join(native, "current"))).toBe(`versions/${version}`);
      expect(existsSync(join(native, "pending.json"))).toBe(false);
    },
    { timeout: 10000 },
  );
});

it("a switch killed at any write is finished by the next session or command", {
  timeout: 300000,
}, async () => {
  const f = await fixture();
  await release(f);
  // The 0.1 plugin that open sessions still use, so that the switch seals it.
  const old = join(f.home, ".claude/plugins/cache/hearsay/squeal/0.1.812");
  // Its files are the tag's: from 0.2.0 on, this repository's own plugin is one
  // that the switch leaves alone.
  mkdirSync(old, { recursive: true });
  const shipped = execFileSync(
    "git",
    ["archive", "--format=tar", "squeal--v0.1.812:plugins/claude-code"],
    { maxBuffer: 64 << 20 },
  );
  execFileSync("tar", ["-x", "-C", old], { input: shipped });
  expect(existsSync(join(old, "dist/native.mjs"))).toBe(false);
  const { native, outcome, start, cli } = paths(f);
  const crash = join(f.home, "crash.cjs");
  const kept = join(f.home, "kept");
  cpSync(old, kept, { recursive: true });
  let steps = 0;
  const left = new Set<string>();
  for (let at = 0, killed = true; killed; at++, steps++) {
    // Ends the installer as a power cut does, just before its write number `at`.
    writeFileSync(
      crash,
      `const fs = require("node:fs"); let step = -1;
for (const name of ["renameSync", "unlinkSync", "rmSync", "rmdirSync"]) {
  const real = fs[name];
  fs[name] = (...args) => {
    if (step >= 0 && step++ === ${at}) process.kill(process.pid, "SIGKILL");
    if (step < 0 && name === "renameSync" && /\\/pending\\.json$/.test(args[1])) step = 0;
    return real(...args);
  };
}
`,
    );
    f.env.NODE_OPTIONS = `--require ${crash}`;
    const first = f.run([cli, "--version"], "", 30000);
    Reflect.deleteProperty(f.env, "NODE_OPTIONS");
    killed = first.status !== 0;
    if (killed) expect(first.stderr, `${at}`).toContain("install failed");
    left.add(
      ["pending.json", "current"].filter((name) => existsSync(join(native, name))).join(" "),
    );
    if (at % 2) {
      const hook = f.run([start]);
      expect(hook.status, `${at} ${hook.stderr}`).toBe(0);
      await vi.waitFor(
        () => {
          expect(existsSync(join(native, "current")), `${at}`).toBe(true);
          expect(existsSync(join(native, "pending.json")), `${at}`).toBe(false);
          expect(existsSync(outcome), `${at}`).toBe(false);
        },
        { timeout: 20000 },
      );
    } else {
      const next = f.run([cli, "--version"], "", 30000);
      expect(next.stdout.trim(), `${at} ${next.stderr}`).toBe(version);
    }
    expect(existsSync(join(native, "pending.json")), `${at}`).toBe(false);
    expect(readlinkSync(join(native, "current")), `${at}`).toBe(`versions/${version}`);
    // The open session's hooks are native, and no temporary entry stayed.
    expect(readFileSync(join(old, "hooks/run"), "utf8"), `${at}`).not.toContain("kill -0");
    expect(readFileSync(join(old, "hooks/run"), "utf8"), `${at}`).toContain("# Native hook");
    rmSync(join(f.home, ".local"), { recursive: true });
    rmSync(old, { recursive: true });
    cpSync(kept, old, { recursive: true });
  }
  expect(steps).toBeGreaterThan(8);
  // Both sides of the moment that decides: before `current` and after it.
  expect([...left].sort()).toEqual(["current", "pending.json", "pending.json current"]);
});
