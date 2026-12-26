// 032-876: the host's process list shows the processes in containers too. The
// installer ends a daemon's runner host in its container with that daemon,
// leaves another installation's process there alone, and refuses only for one
// that runs this installation's own files. Needs Docker with a local Node image.
import { type ChildProcess, spawn, spawnSync } from "node:child_process";
import { cpSync, mkdirSync, readlinkSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it, onTestFinished } from "vitest";
import { docker, NODE_IMAGE } from "../helpers/docker.js";
import { fixture, VERSION } from "./install-loaded-fixture.js";

const until = async (what: string, done: () => boolean) => {
  for (const end = Date.now() + 30_000; !done(); await sleep(100))
    if (Date.now() > end) throw Error(`never ${what}`);
};

describe.skipIf(process.platform !== "linux" || NODE_IMAGE === undefined)("containers", () => {
  /** A stable command in a container that Squeal did not start, with `files` at the plugin's path. */
  async function beside(f: ReturnType<typeof fixture>, files: string) {
    const [name, go] = [`sq-876-${process.pid}-${Date.now()}`, join(f.marks, "box.go")];
    const loaded = join(f.marks, "box.loaded");
    const box: ChildProcess = spawn(
      "docker",
      ["run", "--rm", "--pull=never", `--name=${name}`, `--user=${process.getuid?.()}`]
        .concat(["-v", `${files}:${f.plugin}:ro`, "-v", `${f.marks}:${f.marks}`])
        .concat(["-e", `LOADED=${loaded}`, "-e", `GO=${go}`, "--entrypoint=node"])
        .concat([NODE_IMAGE as string, join(f.plugin, "dist/cli/squeal.mjs")]),
      { stdio: "ignore" },
    );
    const exited = new Promise((done) => box.once("exit", done));
    onTestFinished(() => void docker("rm", "-f", name));
    await until("loaded", () => spawnSync("test", ["-e", loaded]).status === 0);
    const id = docker("inspect", "-f", "{{.Id}}", name).stdout.trim();
    const running = () => docker("ps", "-q", "--no-trunc", "--filter", `id=${id}`).stdout !== "";
    const release = () => {
      writeFileSync(go, "");
      return exited;
    };
    return { id, running, release };
  }

  it("leaves another installation at the same path alone", { timeout: 60_000 }, async () => {
    const f = fixture();
    const copy = join(f.home, "copy");
    cpSync(f.plugin, copy, { recursive: true });
    const box = await beside(f, copy);
    const done = f.install();
    expect(done.status, done.stderr).toBe(0);
    expect(done.seconds).toBeLessThan(4);
    expect(box.running()).toBe(true);
    await box.release();
  });

  it("names the container that runs this installation", { timeout: 60_000 }, async () => {
    const f = fixture();
    const before = f.state();
    const box = await beside(f, f.plugin);
    const refused = f.install();
    expect(refused.status, refused.stderr).toBe(1);
    expect(refused.stderr).toContain(`in container ${box.id.slice(0, 12)}`);
    expect(refused.stderr).toContain("Nothing changed.");
    expect(f.state()).toEqual(before);
    await box.release();
    expect(f.install().status).toBe(0);
  });

  it("ends a running daemon together with its container", { timeout: 120_000 }, async () => {
    const f = fixture();
    // The real stable CLI in place of the one that only holds.
    cpSync(resolve("plugins/claude-code/dist"), join(f.plugin, "dist"), { recursive: true });
    const root = join(f.home, "app");
    mkdirSync(root);
    const write = (path: string, value: unknown) =>
      writeFileSync(path, typeof value === "string" ? value : JSON.stringify(value));
    write(join(root, "squeal.config.json"), {
      nodeTest: [{ name: "app", include: ["*.test.mjs"], container: "box" }],
      containers: { box: { image: NODE_IMAGE, keyMode: "image-id" } },
      baseline: { onStart: "lookup-then-run-missing" },
      coverage: { enabled: false },
    });
    write(join(root, "a.test.mjs"), "import { it } from 'node:test'; it('a', () => {});\n");
    mkdirSync(join(f.env.XDG_CONFIG_HOME as string, "squeal"), { recursive: true });
    const allow = { [root]: { enabled: true, targets: "all" } };
    write(join(f.env.XDG_CONFIG_HOME as string, "squeal/containers.json"), { allow });
    const git = "git init -qb main && git add -A && git -c user.name=t -c user.email=t@example.org";
    const run = (command: string, args: string[]) => {
      const out = spawnSync(command, args, { cwd: root, env: f.env, encoding: "utf8" });
      expect(out.status, `${out.stdout}${out.stderr}`).toBe(0);
    };
    run("sh", ["-c", `${git} commit -qm x`]);
    run("node", [join(f.plugin, "dist/cli/squeal.mjs"), "start"]);
    const hosts = () => {
      const rows = spawnSync("ps", ["-ww", "-eo", "args="], { encoding: "utf8" }).stdout;
      const own = rows.split("\n").filter((row) => row.includes(f.plugin));
      return own.filter((row) => /^\S*node .* runner-host /.test(row));
    };
    const boxes = () => docker("ps", "-aq", "--filter", `volume=${root}`).stdout.trim();
    onTestFinished(() => {
      if (boxes() !== "") docker("rm", "-f", ...boxes().split("\n"));
    });
    await until("in its container", () => hosts().length === 1);
    const done = f.install();
    expect(done.status, done.stderr).toBe(0);
    expect(done.stderr).toContain("TS daemon");
    expect(readlinkSync(f.current)).toBe(`versions/${VERSION}`);
    expect([hosts(), boxes()]).toEqual([[], ""]);
  });
});
