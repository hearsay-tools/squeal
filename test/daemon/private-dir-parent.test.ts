import { spawnSync } from "node:child_process";
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  realpathSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it } from "vitest";
import {
  currentGid,
  currentUid,
  preparePrivateDir,
  repairablePrivateDir,
} from "../../src/core/daemon/paths.js";

/*
 * A hook run with no XDG_RUNTIME_DIR keeps its session roots in
 * `/tmp/squeal-<uid>/squeal-sessions`. `preparePrivateDir` made the missing
 * `/tmp/squeal-<uid>` with the umask's mode, 0775 under Ubuntu's 002, and the
 * daemon refused it for its temp directory and its socket until `/tmp` was
 * cleared: on remote test machines whose `/tmp` is emptied at every boot,
 * daemon tests failed after any hook test ran first. Parents are now 0700,
 * and a directory of the user's own whose mode alone is wrong is repaired.
 */

const register = fileURLToPath(new URL("../store/child/register-ts.mjs", import.meta.url));
const pathsModule = fileURLToPath(new URL("../../src/core/daemon/paths.ts", import.meta.url));

const uid = currentUid();
const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0).reverse()) cleanup();
});

function scratch(): string {
  const dir = realpathSync(mkdtempSync("/tmp/sq-private-"));
  cleanups.push(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
}

const modeOf = (path: string) => (statSync(path).mode & 0o777).toString(8);

/** Runs `script` (an ES module) in a plain Node child under `umask`, with only `env`. */
function inChild(script: string, umask: number, env: NodeJS.ProcessEnv, preload: string[] = []) {
  const ran = spawnSync(
    process.execPath,
    [
      "--disable-warning=ExperimentalWarning",
      "--import",
      register,
      ...preload.flatMap((file) => ["--import", file]),
      "--input-type=module",
      "--eval",
      `process.umask(${umask});\n${script}`,
    ],
    { encoding: "utf8", env: { PATH: process.env.PATH ?? "", ...env }, timeout: 30_000 },
  );
  expect(ran.stderr).toBe("");
  expect(ran.status).toBe(0);
  return ran.stdout;
}

describe.runIf(process.platform !== "win32")("a private directory's missing parent", () => {
  it.each([0o002, 0o022])("is made 0700 under umask %o, as the directory is", (umask) => {
    const root = scratch();
    const dir = join(root, "squeal-user", "squeal-sessions");
    inChild(
      `const { preparePrivateDir } = await import(${JSON.stringify(pathsModule)});
       preparePrivateDir(${JSON.stringify(dir)}, undefined, "session root directory");`,
      umask,
      {},
    );
    expect(modeOf(join(root, "squeal-user"))).toBe("700");
    expect(modeOf(dir)).toBe("700");
  });

  it("is made 0700 where a hook keeps its session roots with no XDG_RUNTIME_DIR, under umask 002", () => {
    // `sessionRootFiles` (src/harness/shared/session-root.ts) prepares
    // `<runtimeDir(env)>/squeal-sessions` as below; its own module graph holds
    // TypeScript a plain Node child cannot strip. Another user is played by a
    // uid the test does not have (as scratch-refused does), so the
    // `/tmp/squeal-<uid>` made is never the real user's, and the owner check
    // after it fails, as the hook's best-effort write swallows.
    const fake = 3_000_000_000 + Math.floor(Math.random() * 1_000_000);
    const userDir = `/tmp/squeal-${fake}`;
    cleanups.push(() => {
      for (const name of readdirSync("/tmp").filter((n) => n.startsWith(`squeal-${fake}`))) {
        rmSync(join("/tmp", name), { recursive: true, force: true });
      }
    });
    const preload = join(scratch(), "uid.mjs");
    writeFileSync(preload, `process.getuid = () => ${fake};\n`);
    const out = inChild(
      `import { join } from "node:path";
       const { currentUid, preparePrivateDir, runtimeDir } = await import(${JSON.stringify(pathsModule)});
       const dir = join(runtimeDir({}), "squeal-sessions");
       try { preparePrivateDir(dir, currentUid(), "session root directory"); } catch (error) {
         console.log(error.message);
       }`,
      0o002,
      {},
      [preload],
    );
    expect(out).toContain(`session root directory ${userDir}/squeal-sessions is owned by uid`);
    expect(modeOf(userDir)).toBe("700");
    expect(modeOf(join(userDir, "squeal-sessions"))).toBe("700");
  });
});

describe.runIf(process.platform !== "win32")(
  "a private directory too open by its mode alone",
  () => {
    it.each([0o755, 0o750, 0o711, 0o775])(
      "is set back to 0700 when it is the user's own (%o)",
      (mode) => {
        const dir = join(scratch(), "squeal-user");
        mkdirSync(dir);
        chmodSync(dir, mode);
        preparePrivateDir(dir, uid, "temp directory");
        expect(modeOf(dir)).toBe("700");
      },
    );

    it("is refused when anyone could have written in it", () => {
      const dir = join(scratch(), "squeal-user");
      mkdirSync(dir);
      chmodSync(dir, 0o777);
      expect(() => preparePrivateDir(dir, uid, "temp directory")).toThrow(
        `temp directory ${dir} has mode 777, not 700; refusing to use it`,
      );
      expect(modeOf(dir)).toBe("777");
    });

    it("is refused when another user owns it, and left as it is", () => {
      const dir = join(scratch(), "squeal-user");
      mkdirSync(dir);
      chmodSync(dir, 0o755);
      expect(() => preparePrivateDir(dir, uid + 1, "temp directory")).toThrow(/is owned by uid/);
      expect(modeOf(dir)).toBe("755");
    });

    it("is refused when it is a symlink, and its target is left as it is", () => {
      const root = scratch();
      const target = join(root, "elsewhere");
      mkdirSync(target);
      chmodSync(target, 0o755);
      const dir = join(root, "squeal-user");
      symlinkSync(target, dir);
      expect(() => preparePrivateDir(dir, uid, "temp directory")).toThrow(/is not a directory/);
      expect(modeOf(target)).toBe("755");
      expect(existsSync(dir)).toBe(true);
    });

    it("is repaired group-writable only when the group is the user's own primary group", () => {
      const gid = currentGid();
      const stat = (mode: number, owner = uid, group = gid) => ({
        isDirectory: () => true,
        uid: owner,
        gid: group,
        mode: 0o40000 | mode,
      });
      expect(repairablePrivateDir(stat(0o775), uid, gid)).toBe(true);
      expect(repairablePrivateDir(stat(0o775, uid, gid + 1), uid, gid)).toBe(false);
      expect(repairablePrivateDir(stat(0o755, uid, gid + 1), uid, gid)).toBe(true);
      expect(repairablePrivateDir(stat(0o757), uid, gid)).toBe(false);
      expect(repairablePrivateDir(stat(0o700), uid, gid)).toBe(false);
      expect(repairablePrivateDir(stat(0o755, uid + 1), uid, gid)).toBe(false);
      expect(repairablePrivateDir({ ...stat(0o755), isDirectory: () => false }, uid, gid)).toBe(
        false,
      );
    });
  },
);
