// 032-1170: a marketplace refresh brings back the shipped plugin, not the
// wrappers install.sh wrote into the old copy. Use that plugin as shipped.
import { spawnSync } from "node:child_process";
import {
  chmodSync,
  mkdirSync,
  readFileSync,
  realpathSync,
  symlinkSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { expect, it } from "vitest";
import { tempDir } from "../store/helpers.js";

const plugin = resolve("plugins/claude-code");
const version = "0.2.0-beta.255";
const hooks = JSON.parse(readFileSync(join(plugin, "hooks/hooks.json"), "utf8")).hooks as Record<
  string,
  { hooks: { args: string[] }[] }[]
>;

function fixture() {
  const home = realpathSync(tempDir("squeal native "));
  const native = join(home, ".local/share/squeal/native");
  const target = `versions/${version}`;
  const bin = join(native, target, "bin");
  const exe = join(bin, "squeal");
  mkdirSync(bin, { recursive: true });
  writeFileSync(join(home, "squeal.config.json"), "{}");
  symlinkSync(target, join(native, "current"));
  const history = join(native, "previous.json");
  writeFileSync(history, JSON.stringify({ schemaVersion: 1, version, originals: [] }));
  writeFileSync(
    exe,
    `#!/bin/sh
if [ "$1" = --version ]; then echo ${version}; exit; fi
[ -z "\${SQUEAL_OWN_COMPILE_CACHE-}" ] || exit 78
printf 'native <%s>\\n' "$@"
cat
exit "\${NATIVE_EXIT:-0}"
`,
    { mode: 0o755 },
  );
  // Detect even a Node start that eventually reaches a guarded JS bundle.
  writeFileSync(join(home, "node"), "#!/bin/sh\necho unexpected-node >&2\nexit 42\n", {
    mode: 0o755,
  });
  const env: NodeJS.ProcessEnv = { HOME: home, PATH: `${home}:/usr/bin:/bin` };
  function run(entry: string, args: string[], input = "") {
    const path = join(plugin, entry);
    const [cmd, ...rest] = entry.endsWith(".mjs")
      ? [process.execPath, "--disable-warning=ExperimentalWarning", path, ...args]
      : [path, ...args];
    const { status, stdout, stderr } = spawnSync(cmd as string, rest, {
      cwd: home,
      // bin/squeal keeps its exact 0.1.812 signature for released updaters.
      env:
        entry === "bin/squeal" ? { ...env, PATH: `${dirname(process.execPath)}:${env.PATH}` } : env,
      input,
      encoding: "utf8",
      timeout: 5000,
    });
    return { status, stdout, stderr };
  }
  return { run, home, native, env, exe, history };
}

it("routes every shipped command, including waiter and subagents, with its input before Node", () => {
  const { run } = fixture();
  for (const [event, groups] of Object.entries(hooks)) {
    const input = JSON.stringify({ hook_event_name: event });
    for (const { args } of groups.flatMap((group) => group.hooks)) {
      const action = args
        .at(-1)
        ?.split("/")
        .at(-1)
        ?.replace(/\.mjs$/, "");
      expect(run("hooks/run", args, input), event).toEqual({
        status: 0,
        stdout: `native <hook>\nnative <claude-code>\nnative <${action}>\n${input}`,
        stderr: "",
      });
    }
  }
  expect(run("hooks/run", [], "exit 2")).toEqual({ status: 0, stdout: "", stderr: "" });
});

const entries = ["bin/squeal", "bin/squeal-launcher", "dist/cli/squeal.mjs", "dist/cli/ps.mjs"];
it("covers the Bash tool, PATH, and both CLI targets an older launcher imports", () => {
  const { run, env, native, home } = fixture();
  env.NATIVE_EXIT = "7";
  env.SQUEAL_NATIVE_HOME = native;
  env.XDG_DATA_HOME = join(home, "elsewhere");
  for (const entry of entries) {
    expect(run(entry, ["ps", "a b"], "from stdin"), entry).toEqual({
      status: 7,
      stdout: "native <ps>\nnative <a b>\nfrom stdin",
      stderr: "",
    });
  }
});

function expectNativeEntries(run: ReturnType<typeof fixture>["run"]) {
  for (const entry of entries) {
    expect
      .soft(run(entry, ["ps"]), entry)
      .toEqual({ status: 0, stdout: "native <ps>\n", stderr: "" });
  }
  for (const event of ["session-start", "waiter"]) {
    expect.soft(run("hooks/run", ["node", `${event}.mjs`]), event).toEqual({
      status: 0,
      stdout: `native <hook>\nnative <claude-code>\nnative <${event}>\n`,
      stderr: "",
    });
  }
}

for (const variable of ["SQUEAL_NATIVE_HOME", "XDG_DATA_HOME"]) {
  it.each(["/", "//", "/./"])(`accepts ${variable} with %s in every entry`, (separator) => {
    const { run, env, home, native } = fixture();
    const base = variable === "SQUEAL_NATIVE_HOME" ? native : join(home, ".local/share");
    env[variable] =
      separator === "/" ? `${base}/` : `${dirname(base)}${separator}${basename(base)}`;
    expectNativeEntries(run);
  });
}

// Rust's install::parents allows the system alias, not arbitrary symlinks.
it.runIf(process.platform === "darwin" && /^\/private\/(var|tmp)\//.test(realpathSync(tmpdir())))(
  "accepts the macOS system alias in every entry",
  () => {
    const { run, env, native } = fixture();
    env.SQUEAL_NATIVE_HOME = native.slice("/private".length);
    expectNativeEntries(run);
  },
);

it.each([
  "pending",
  "dangling",
  "missing",
  "wrong version",
  "unowned",
  "mode",
  "broken",
  "truncated",
  "history only",
  "pending with current",
  "indirect",
  "linked native root",
  "linked parent",
  "parent traversal",
])("%s: no TypeScript fallback and one repair at SessionStart", (failure) => {
  const { run, native, exe, history, home, env } = fixture();
  if (failure === "linked native root" || failure === "linked parent") {
    const alias = join(home, "link");
    symlinkSync(failure === "linked native root" ? native : dirname(native), alias);
    env.SQUEAL_NATIVE_HOME = failure === "linked native root" ? `${alias}/` : `${alias}/./native`;
  }
  if (failure === "parent traversal") env.SQUEAL_NATIVE_HOME = `${native}/versions/..`;
  const current = join(native, "current");
  if (failure === "pending") {
    unlinkSync(history);
    unlinkSync(current);
    writeFileSync(join(native, "pending.json"), "{}");
  }
  if (failure === "dangling") {
    unlinkSync(history);
    unlinkSync(current);
    symlinkSync("versions/absent", current);
  }
  if (failure === "pending with current") writeFileSync(join(native, "pending.json"), "{}");
  if (failure === "truncated") writeFileSync(history, readFileSync(history, "utf8").slice(0, -2));
  if (failure === "history only") unlinkSync(current);
  if (failure === "indirect") {
    unlinkSync(current);
    symlinkSync(join(native, "versions", version), current);
  }
  if (failure === "missing") unlinkSync(exe);
  if (failure === "wrong version")
    writeFileSync(history, JSON.stringify({ schemaVersion: 1, version: "0.2.0", originals: [] }));
  if (failure === "unowned") unlinkSync(history);
  if (failure === "mode") chmodSync(exe, 0o644);
  if (failure === "broken") writeFileSync(exe, "#!/bin/sh\nexit 1\n");
  const start = ["node", "session-start.mjs"];
  const result = run("hooks/run", start, "{}");
  expect(result.status).toBe(0);
  expect(JSON.parse(result.stdout).hookSpecificOutput).toMatchObject({
    hookEventName: "SessionStart",
    additionalContext: expect.stringContaining("install.sh"),
  });
  for (const [args, input] of [
    [start, '{"hook_event_name":"SubagentStart"}'],
    [["node", "waiter.mjs"], "{}"],
  ] as const) {
    expect(run("hooks/run", [...args], input)).toEqual({ status: 0, stdout: "", stderr: "" });
  }
  for (const entry of entries) {
    expect(run(entry, ["ps"]), entry).toMatchObject({
      status: 1,
      stdout: "",
      stderr: expect.stringContaining("install.sh"),
    });
  }
});
