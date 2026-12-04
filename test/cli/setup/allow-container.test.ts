import { chmodSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { setupCommand } from "../../../src/cli/setup/command.js";
import { CONTAINER_RISK } from "../../../src/cli/setup/containers.js";
import { consentFor } from "../../../src/core/daemon/container-guard.js";
import { capture, cleanupFixtures, harnessEnv, json, squealShaped } from "./fixture.js";

/*
 * Row 027-08 (spec 027 D4, the human's option A, 2026-12-04): `squeal setup
 * --allow-container <target>` writes this repository's consent to the
 * user's containers.json, keeps every other entry, and states the risk.
 */

afterEach(cleanupFixtures);

const CONFIG = json({
  containers: {
    backend: { image: "sb/backend" },
    workers: { image: "{composeProject}-workers", network: "{composeProject}_default" },
  },
});

function fixture() {
  const root = squealShaped({ "squeal.config.json": CONFIG });
  const env = harnessEnv();
  const file = join(env.HOME as string, ".config", "squeal", "containers.json");
  const run = async (...args: string[]) => {
    const { io, out } = capture(root, env);
    return { code: await setupCommand(args, io), ...out };
  };
  const read = () => JSON.parse(readFileSync(file, "utf8"));
  return { root, env, file, run, read };
}

describe("squeal setup --allow-container (027-08)", () => {
  it("writes an enabled entry the daemon reads, and states the risk", async () => {
    const f = fixture();
    const out = await f.run("--allow-container", "backend");
    expect(out.code).toBe(0);
    expect(out.stdout).toContain(CONTAINER_RISK);
    expect(out.stdout).toContain(`allowed container target backend for ${f.root} in ${f.file}`);
    expect(f.read()).toEqual({ allow: { [f.root]: { enabled: true, targets: ["backend"] } } });
    expect(consentFor(f.root, "backend", f.env)).not.toBeNull();
    expect(consentFor(f.root, "workers", f.env)).toBeNull();
  });

  it("keeps other repositories' entries and adds to this one's", async () => {
    const f = fixture();
    const other = { enabled: false, targets: "all" };
    mkdirSync(join(f.file, ".."), { recursive: true });
    writeFileSync(f.file, json({ note: "kept", allow: { "/other": other } }));
    expect((await f.run("--allow-container", "backend")).code).toBe(0);
    expect((await f.run("--allow-container=workers", "--compose-project", "sb-dev")).code).toBe(0);
    expect(f.read()).toEqual({
      note: "kept",
      allow: {
        "/other": other,
        [f.root]: { enabled: true, targets: ["backend", "workers"], composeProject: "sb-dev" },
      },
    });
  });

  it("refuses a target squeal.config.json does not declare, writing nothing", async () => {
    const f = fixture();
    const out = await f.run("--allow-container", "frontend");
    expect(out.code).toBe(2);
    expect(out.stderr).toContain(
      'squeal.config.json declares no container target "frontend" (it declares backend, workers); nothing changed',
    );
    expect(() => readFileSync(f.file)).toThrow();
  });

  // Review wave-45 B2: a name an object inherits is no declared target either.
  it.each(["constructor", "toString", "__proto__"])(
    "refuses the inherited name %s",
    async (name) => {
      const f = fixture();
      const out = await f.run("--allow-container", name);
      expect(out.code).toBe(2);
      expect(out.stderr).toContain(
        `squeal.config.json declares no container target "${name}" (it declares backend, workers); nothing changed`,
      );
      expect(() => readFileSync(f.file)).toThrow();
    },
  );

  it("asks for --compose-project when the target's image or network names it", async () => {
    const f = fixture();
    const out = await f.run("--allow-container", "workers");
    expect(out.code).toBe(2);
    expect(out.stderr).toContain("add --compose-project <name>");
    expect(() => readFileSync(f.file)).toThrow();
  });

  it("never overwrites a containers.json it cannot read", async () => {
    const f = fixture();
    mkdirSync(join(f.file, ".."), { recursive: true });
    for (const text of ["not json", "[]"]) {
      writeFileSync(f.file, text);
      const out = await f.run("--allow-container", "backend");
      expect(out.code).toBe(1);
      expect(out.stderr).toContain(`cannot read ${f.file}`);
      expect(readFileSync(f.file, "utf8")).toBe(text);
    }
    // Root reads a mode-000 file, so the unreadable case holds only for other users.
    if (process.getuid?.() === 0) return;
    writeFileSync(f.file, "{}");
    chmodSync(f.file, 0o000);
    const unreadable = await f.run("--allow-container", "backend");
    chmodSync(f.file, 0o600);
    expect(unreadable.code).toBe(1);
    expect(readFileSync(f.file, "utf8")).toBe("{}");
  });

  it("goes alone", async () => {
    const f = fixture();
    for (const args of [
      ["--allow-container", "backend", "--yes"],
      ["--compose-project", "sb"],
      ["--allow-container"],
    ]) {
      const out = await f.run(...args);
      expect(out.code).toBe(2);
      expect(out.stderr).toContain("--allow-container <target>");
    }
  });
});
