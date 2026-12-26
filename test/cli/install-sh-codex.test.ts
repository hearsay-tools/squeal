import { copyFileSync, existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { REPO_ROOT } from "../../src/harness/build.js";
import { currentFile } from "../../src/harness/codex/adapter/layout.js";
import { codexDataOf, writeRuntime } from "./codex-runtime-fixture.js";
import {
  type FixedCodex,
  install,
  LAUNCHER,
  laterLauncher,
  launcherOf,
  type Machine,
  machine,
  ownedOf,
  snapshot,
} from "./install-fixture.js";

/*
 * Spec 002 D7 and D8, `install.sh` with the fixed Codex plugin: one plugin,
 * then this release's runtime through the seed's `squeal codex-runtime`
 * (`tasks/wave-5-contract.md`), before the install reports success.
 */

/** The fixed plugin freezes this source's launcher; the release's runtime ships a later format. */
const FIXED: FixedCodex = {
  adapter: "1.0.0",
  seed: "0.1.360",
  launcher: readFileSync(LAUNCHER, "utf8"),
};
const RELEASE = "0.1.370";
const RELEASE_LAUNCHER = laterLauncher(99);
/** The launcher format 7, as `install.sh` copied it before the fixed plugin (005-84, 98c5c9565). */
const FORMAT_7 = readFileSync(join(REPO_ROOT, "test/fixtures/codex/launcher-format-7"), "utf8");
const formatOf = (text: string) => Number(/^# squeal-launcher format (\d+)$/m.exec(text)?.[1]);

const cacheOf = (m: Machine) => join(m.codexHome, "plugins", "cache", "hearsay", "squeal");
const rootOf = (m: Machine) => join(cacheOf(m), FIXED.adapter);
const currentOf = (m: Machine) =>
  (JSON.parse(readFileSync(currentFile(codexDataOf(m.codexHome)), "utf8")) as { version: string })
    .version;
const ensure = (m: Machine) => `squeal codex-runtime ensure --plugin-root ${rootOf(m)}`;
const update = (m: Machine, v = RELEASE) =>
  `squeal codex-runtime update --plugin-root ${rootOf(m)} --tag squeal--v${v}`;

function fixedMachine(harnesses: Parameters<typeof machine>[0] = ["codex"]): Machine {
  const m = machine(harnesses);
  m.publish(RELEASE, RELEASE_LAUNCHER, FIXED);
  return m;
}

/** Runs the installed launcher as the user's terminal would, and reads the CLI's report. */
function squeal(m: Machine, ...args: string[]) {
  const r = m.sh([launcherOf(m), ...args]);
  return { ...r, ran: r.stdout === "" ? null : (JSON.parse(r.stdout) as Record<string, unknown>) };
}

// Each installer run spawns about ten processes; 1.9 s alone at a load of 77 on 24 cores, past 5 s under the full suite.
describe("install.sh with the fixed Codex plugin", { timeout: 30_000 }, () => {
  it("installs one plugin, then this release's runtime, and runs it from the terminal", () => {
    const m = fixedMachine();
    const r = install(m);
    expect(r.stderr).toBe("");
    expect(r.status).toBe(0);
    expect(m.calls()).toEqual([
      `codex plugin marketplace add file://${m.hub}`,
      "codex plugin add squeal@hearsay",
      ensure(m),
      update(m),
    ]);
    expect(readdirSync(cacheOf(m))).toEqual([FIXED.adapter]);
    expect(r.stdout).toContain(
      `$ node --disable-warning=ExperimentalWarning ${rootOf(m)}/seed/dist/cli/squeal.mjs codex-runtime ensure --plugin-root ${rootOf(m)}\n`,
    );
    expect(r.stdout.trimEnd().split("\n").at(-1)).toBe("Next, in each repository: squeal setup");
    expect(currentOf(m)).toBe(RELEASE);
    const runtime = join(codexDataOf(m.codexHome), "versions", RELEASE);
    // The selected runtime's launcher, never the one frozen into the fixed plugin.
    expect(readFileSync(launcherOf(m), "utf8")).toBe(RELEASE_LAUNCHER);
    expect(squeal(m, "--version").ran).toEqual({
      version: RELEASE,
      harness: "codex-runtime",
      args: ["--version"],
      cli: join(runtime, "dist", "cli", "squeal.mjs"),
    });
  });

  it("reports a failed runtime update as a failure, keeps the seed it prepared, and a rerun provisions", () => {
    const m = fixedMachine();
    m.env.STUB_FAIL = "squeal codex-runtime update";
    const r = install(m);
    expect(r.status).toBe(1);
    expect(r.stderr).toContain(`installing Squeal runtime ${RELEASE} for Codex failed`);
    expect(r.stderr).toContain(`Codex sessions use the runtime prepared before it, not ${RELEASE}`);
    expect(r.stdout).not.toContain("Next, in each repository");
    expect(existsSync(launcherOf(m))).toBe(false);
    // The seed serves Codex sessions offline; it is not called current.
    expect(currentOf(m)).toBe(FIXED.seed);
    expect(readFileSync(ownedOf(m), "utf8")).toBe("codex\n");
    delete m.env.STUB_FAIL;
    m.clearLog();
    const again = install(m);
    expect(again.stderr).toBe("");
    expect(again.status).toBe(0);
    expect(m.calls()).toEqual([ensure(m), update(m)]);
    expect(currentOf(m)).toBe(RELEASE);
  });

  // Row 032-440: the native 0.2.0-beta.141 stamp asks for the stable Codex runtime its fixed
  // adapter runs, 0.1.812, never a prerelease runtime tag; failure and retry name that pin.
  it("provisions the stable 0.1.812 Codex runtime from the native 0.2.0-beta.141 installer", () => {
    const [native, stable] = ["0.2.0-beta.141", "0.1.812"];
    const m = machine(["codex"]);
    m.publish(native, RELEASE_LAUNCHER, FIXED);
    writeRuntime(join(m.hub, "runtime", `squeal--v${stable}`), stable, RELEASE_LAUNCHER);
    m.env.STUB_FAIL = "squeal codex-runtime update";
    const r = install(m);
    expect(r.status).toBe(1);
    expect(r.stderr).toContain(`installing Squeal runtime ${stable} for Codex failed`);
    expect(r.stderr).toContain(`Codex sessions use the runtime prepared before it, not ${stable}`);
    expect(r.stderr).not.toContain(native);
    expect(m.calls()).toContain(update(m, stable));
    expect(m.calls()).not.toContain(update(m, native));
    expect(currentOf(m)).toBe(FIXED.seed);
    delete m.env.STUB_FAIL;
    m.clearLog();
    const again = install(m);
    expect(again.stderr).toBe("");
    expect(again.status).toBe(0);
    expect(m.calls()).toEqual([ensure(m), update(m, stable)]);
    expect(currentOf(m)).toBe(stable);
    expect(squeal(m, "--version").ran).toMatchObject({ version: stable, harness: "codex-runtime" });
  });

  it("stops when the seed runtime cannot be prepared, before any update", () => {
    const m = fixedMachine();
    m.env.STUB_FAIL = "squeal codex-runtime ensure";
    const r = install(m);
    expect(r.status).toBe(1);
    expect(r.stderr).toContain(
      `Codex has squeal@hearsay ${FIXED.adapter}, but preparing its seed runtime failed`,
    );
    expect(m.calls()).not.toContain(update(m));
    expect(existsSync(launcherOf(m))).toBe(false);
  });

  it("checks the runtime on a second run and changes nothing", () => {
    const m = fixedMachine();
    expect(install(m).status).toBe(0);
    const before = snapshot(m.home);
    m.clearLog();
    const r = install(m);
    expect(r.status).toBe(0);
    expect(m.calls()).toEqual([ensure(m), update(m)]);
    expect(snapshot(m.home)).toEqual(before);
    expect(r.stdout).toContain(
      `Codex has squeal@hearsay ${FIXED.adapter}; squeal update updates it`,
    );
  });

  it("provisions under a Codex home whose path has spaces", () => {
    const m = fixedMachine();
    m.env.CODEX_HOME = join(m.root, "my codex home");
    const r = install(m);
    expect(r.stderr).toBe("");
    expect(r.status).toBe(0);
    expect(currentOf({ ...m, codexHome: m.env.CODEX_HOME })).toBe(RELEASE);
    expect(squeal(m).ran).toMatchObject({ version: RELEASE, harness: "codex-runtime" });
  });

  it("compares Claude Code's plugin with the Codex runtime, never with the adapter version", () => {
    const m = fixedMachine(["claude", "codex"]);
    const r = install(m);
    expect(r.status).toBe(0);
    const ran = squeal(m, "status");
    expect(ran.ran).toMatchObject({ version: RELEASE });
    expect(ran.stderr).toBe("");
  });

  it("provisions a fixed plugin that replaced a legacy one, which carried its own runtime", () => {
    const m = machine(["codex"]);
    m.publish("0.1.367");
    expect(install(m).status).toBe(0);
    expect(m.calls().some((c) => c.startsWith("squeal "))).toBe(false);
    m.publish(RELEASE, RELEASE_LAUNCHER, FIXED);
    expect(m.sh(["-c", "codex plugin marketplace upgrade hearsay"]).status).toBe(0);
    m.clearLog();
    const r = install(m);
    expect(r.stderr).toBe("");
    expect(r.status).toBe(0);
    expect(m.calls()).toEqual([ensure(m), update(m)]);
    expect(squeal(m).ran).toMatchObject({ version: RELEASE, harness: "codex-runtime" });
  });

  /*
   * The root launcher contract (coordinator, 2026-10-27): the `squeal update`
   * of a release before the fixed plugin runs `codex plugin marketplace
   * upgrade hearsay`, then copies a plugin root's `bin/squeal-launcher` of a
   * newer format over the terminal's launcher (`recopyLauncher` in
   * src/cli/update.ts at 11f8123b3). This test restates that copy; it runs no
   * released CLI.
   */
  it("moves a format-7 terminal launcher to the fixed plugin's root launcher, which runs the seed, then the current runtime", () => {
    const m = machine(["codex"]);
    m.publish("0.1.367", FORMAT_7);
    expect(install(m).status).toBe(0);
    expect(readFileSync(launcherOf(m), "utf8")).toBe(FORMAT_7);
    m.publish(RELEASE, RELEASE_LAUNCHER, FIXED);
    expect(m.sh(["-c", "codex plugin marketplace upgrade hearsay"]).status).toBe(0);
    // Format 7 finds no CLI in the fixed plugin.
    expect(squeal(m).stderr).toContain("no squeal@hearsay plugin is installed");
    const frozen = join(rootOf(m), "bin", "squeal-launcher");
    expect(formatOf(readFileSync(frozen, "utf8"))).toBeGreaterThan(formatOf(FORMAT_7));
    copyFileSync(frozen, launcherOf(m));
    const seedCli = join(rootOf(m), "seed", "dist", "cli", "squeal.mjs");
    expect(squeal(m, "status").ran).toMatchObject({ version: FIXED.seed, cli: seedCli });
    // The background updater, or the next squeal update, selects the release's runtime.
    const tag = `squeal--v${RELEASE}`;
    const script = 'node "$1" codex-runtime update --plugin-root "$2" --tag "$3"';
    expect(m.sh(["-c", script, "sh", seedCli, rootOf(m), tag]).status).toBe(0);
    expect(squeal(m, "status").ran).toMatchObject({
      version: RELEASE,
      cli: join(codexDataOf(m.codexHome), "versions", RELEASE, "dist", "cli", "squeal.mjs"),
    });
  });

  it("removes the plugin it installed on uninstall, and names the runtimes Codex sessions may still use", () => {
    const m = fixedMachine();
    expect(install(m).status).toBe(0);
    m.clearLog();
    const r = install(m, "--uninstall");
    expect(r.status).toBe(0);
    expect(m.calls()).toEqual(["codex plugin remove squeal@hearsay"]);
    expect(existsSync(launcherOf(m))).toBe(false);
    const data = codexDataOf(m.codexHome);
    expect(existsSync(join(data, "versions", RELEASE))).toBe(true);
    expect(r.stdout).toContain(`Squeal's Codex runtimes stay in ${data}`);
  });
});
