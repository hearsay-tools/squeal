import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  type BlockedContainer,
  blockedContainerForPath,
  blockedContainerNote,
} from "../../src/cli/container-blocked.js";
import type { CliIo } from "../../src/cli/main.js";
import { namedPathLines, pathsText } from "../../src/cli/named-path-lines.js";
import { namedWaitCommand } from "../../src/cli/named-print.js";
import { selectNamedFiles } from "../../src/cli/named-selection.js";
import { notKeyed } from "../../src/cli/retry-unlisted.js";
import { blockedPaths, type NarrowAsked, narrowAnswer } from "../../src/cli/run-group-narrow.js";
import { namedSnapshotCommand } from "../../src/cli/status-paths.js";
import type { DaemonSync } from "../../src/cli/status-sync.js";
import { markScanned } from "../../src/core/daemon/bootstrapped.js";
import { readPolicy } from "../../src/core/daemon/policy.js";
import type { ResolvedGroup } from "../../src/core/types/check-groups.js";
import type { AbsolutePath, RevisionNumber } from "../../src/core/types/common.js";
import { RUNNER_KINDS } from "../../src/core/types/runner-kinds.js";
import { tempDir } from "../store/helpers.js";
import { NOW, repoWith } from "./status-wait-fixture.js";

/*
 * Row 005-156: a configured container project lists no file while its target
 * is not allowed or not listed yet (spec 027 D4.2). `status <path>`, `retry
 * <path>` and `run <group> <path>` name that project, its target and why for
 * one of its files, instead of calling it a file no runner lists. Every read
 * is a file read: the policy and `containers.json`.
 */

const PY = "workers/tests/test_sync.py";
const JS = "api/test/user.test.mjs";
const OTHER = "tests/test_plain.py";

const CONFIG = {
  containers: { workers: { image: "saas/workers" }, api: { image: "saas/api" } },
  pytest: [
    { name: "workers", cwd: "workers", include: ["tests/**/test_*.py"], container: "workers" },
    // A host project: its unlisted file keeps the generic wording.
    { name: "plain", include: ["tests/test_*.py"] },
  ],
  // The config key of node:test projects, from the runner table.
  [RUNNER_KINDS["node-test"].key]: [
    { name: "api", cwd: "api", include: ["test/**/*.test.mjs"], container: "api" },
  ],
};

function write(root: string, path: string, text = "") {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), text);
}

/** `HOME` holding `.config/squeal/containers.json`, which allows `targets` for `root`. */
function consent(root: string, targets: readonly string[] | null): NodeJS.ProcessEnv {
  const home = tempDir("squeal-home-");
  if (targets !== null) {
    write(
      home,
      ".config/squeal/containers.json",
      JSON.stringify({ allow: { [root]: { enabled: true, targets } } }),
    );
  }
  return { HOME: home };
}

/** A worktree the daemon listed, whose container projects' files it holds none of. */
function listedWorktree() {
  const { repo, store } = repoWith([], ["src/a.test.ts"]);
  write(repo.main, "squeal.config.json", JSON.stringify(CONFIG));
  for (const path of [PY, JS, OTHER, "src/a.test.ts"]) write(repo.main, path);
  markScanned(store, repo.mainId, Date.now() + 60_000);
  return { root: repo.main as AbsolutePath, id: repo.mainId, store };
}

const NOT_LISTED = "not a test file any runner here lists";

describe("blockedContainerForPath and its note", () => {
  it("names the container project of a file, its target and this machine's consent", () => {
    const { root } = listedWorktree();
    const policy = readPolicy(root);
    const env = consent(root, ["api"]);
    expect(blockedContainerForPath(root, PY, policy, env)).toEqual({
      runner: "pytest",
      project: "workers",
      target: "workers",
      allowed: false,
      settingsPath: "~/.config/squeal/containers.json",
    });
    expect(blockedContainerForPath(root, JS, policy, env)).toMatchObject({
      runner: "node-test",
      project: "api",
      allowed: true,
    });
    // A host project's file, and a file outside every project, are no container's.
    expect(blockedContainerForPath(root, OTHER, policy, env)).toBeNull();
    expect(blockedContainerForPath(root, "workers/src/sync.py", policy, env)).toBeNull();
  });

  it("says why: a target not allowed, or one allowed whose files are not listed yet", () => {
    const info: BlockedContainer = {
      runner: "pytest",
      project: "workers",
      target: "workers",
      allowed: false,
      settingsPath: "~/.config/squeal/containers.json",
    };
    expect(blockedContainerNote(info)).toBe(
      'belongs to pytest project "workers" in container target "workers" (not allowed in ~/.config/squeal/containers.json); its files stay unknown until `squeal setup --allow-container workers` allows it and its image exists locally',
    );
    expect(
      blockedContainerNote({ ...info, runner: "node-test", allowed: true }, "npx squeal"),
    ).toBe(
      'belongs to node:test project "workers" in container target "workers", whose test files are not listed yet (check `npx squeal status` or `npx squeal checks`)',
    );
  });
});

describe("status <path> on a container project's file", () => {
  it("names the project in the selection, its lines and the verdict line", () => {
    const { root, id, store } = listedWorktree();
    const env = consent(root, ["api"]);
    const selection = selectNamedFiles(
      store,
      id,
      root,
      root,
      [PY, JS, OTHER],
      undefined,
      undefined,
      env,
    );
    const [py, js, other] = selection.paths;
    expect(py).toMatchObject({ path: PY, kind: "not-run", container: { allowed: false } });
    expect(js).toMatchObject({
      path: JS,
      kind: "not-run",
      container: { runner: "node-test", allowed: true },
    });
    // Not a container project's file: the shape as before, with no `container` key.
    expect(other).toEqual({ path: OTHER, kind: "not-run", selects: 0 });
    const text = pathsText(selection, "npx squeal");
    expect(text).toContain(
      `Squeal does not run ${PY}: belongs to pytest project "workers" in container target "workers" (not allowed in ~/.config/squeal/containers.json); its files stay unknown until \`npx squeal setup --allow-container workers\` allows it`,
    );
    expect(text).toContain(
      `Squeal does not run ${JS}: belongs to node:test project "api" in container target "api", whose test files are not listed yet (check \`npx squeal status\``,
    );
    expect(text).toContain(`Squeal does not run ${OTHER}, which is ${NOT_LISTED}`);
    expect(text).not.toContain(`${PY}, which is ${NOT_LISTED}`);
  });

  it("names the project beside the readers it selects", () => {
    const { root } = listedWorktree();
    const selection = {
      files: [],
      unmatched: [],
      unmatchedPaths: [],
      paths: [
        {
          path: PY,
          kind: "not-run" as const,
          selects: 2,
          container: {
            runner: "pytest" as const,
            project: "workers",
            target: "workers",
            allowed: false,
            settingsPath: join(root, "containers.json"),
          },
        },
        { path: OTHER, kind: "not-run" as const, selects: 1 },
      ],
    };
    expect(namedPathLines(selection)).toEqual([
      `Not run by Squeal: ${PY} belongs to pytest project "workers" in container target "workers" (not allowed in ${join(root, "containers.json")}); its files stay unknown until \`squeal setup --allow-container workers\` allows it and its image exists locally; it selects the 2 test files that read it, whose verdict is not its own`,
      `Not run by Squeal: ${OTHER} is ${NOT_LISTED}; it selects the 1 test file that reads it, whose verdict is not its own`,
    ]);
  });
});

describe("status <path> through its public commands", () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  /** `XDG_CONFIG_HOME` whose `squeal/containers.json` allows `targets` for `root`. */
  function xdgConsent(root: string, targets: readonly string[] | null): string {
    const xdg = tempDir("squeal-xdg-");
    if (targets !== null) {
      write(
        xdg,
        "squeal/containers.json",
        JSON.stringify({ allow: { [root]: { enabled: true, targets } } }),
      );
    }
    return xdg;
  }

  // Row 005-158 (review wave 42 B1): a Codex session's command, which every line names.
  const CODEX = "node --disable-warning=ExperimentalWarning /opt/codex-squeal/dist/cli/squeal.mjs";
  const unsupported = (): DaemonSync => ({
    current: () => ({ state: "unsupported" }),
    stop: () => {},
  });

  async function status(
    form: "snapshot" | "wait",
    json: boolean,
    root: AbsolutePath,
    env: NodeJS.ProcessEnv,
  ) {
    let stdout = "";
    let stderr = "";
    const io: CliIo = {
      cwd: root,
      env,
      now: () => NOW,
      stdout: (text) => {
        stdout += text;
      },
      stderr: (text) => {
        stderr += text;
      },
    };
    const how = { json };
    const code =
      form === "snapshot"
        ? await namedSnapshotCommand([PY], how, io, {
            now: () => NOW,
            settleMs: 20,
            pollMs: 5,
            sync: unsupported,
          })
        : await namedWaitCommand([PY], how, io, {
            timeoutMs: 60,
            pollMs: 5,
            settleMs: 20,
            now: () => NOW,
            sync: unsupported,
          });
    const verdict = (json ? stderr : stdout).trimEnd().split("\n").at(-1) ?? "";
    return { code, stdout, verdict };
  }

  const forms = [
    ["snapshot", false],
    ["snapshot", true],
    ["wait", false],
    ["wait", true],
  ] as const;

  it.each(forms)(
    "%s (json %s) reads consent from the invocation's environment, not the process's",
    async (form, json) => {
      const { root } = listedWorktree();
      // The process allows `workers`; the invocation's own config does not.
      vi.stubEnv("XDG_CONFIG_HOME", xdgConsent(root, ["workers"]));
      const xdg = xdgConsent(root, null);
      const env = { XDG_CONFIG_HOME: xdg, CODEX_SESSION_ID: "s", PLUGIN_ROOT: "/opt/codex-squeal" };
      const { stdout, verdict } = await status(form, json, root, env);
      const shown = join(xdg, "squeal/containers.json");
      if (json) {
        const payload = JSON.parse(stdout) as { selection: { paths: unknown[] } };
        expect(payload.selection.paths).toEqual([
          expect.objectContaining({
            path: PY,
            kind: "not-run",
            container: {
              runner: "pytest",
              project: "workers",
              target: "workers",
              allowed: false,
              settingsPath: shown,
            },
          }),
        ]);
      }
      expect(verdict).toContain(
        `Squeal does not run ${PY}: belongs to pytest project "workers" in container target "workers" (not allowed in ${shown}); its files stay unknown until \`${CODEX} setup --allow-container workers\` allows it`,
      );
      expect(verdict).not.toContain("`squeal ");
    },
  );

  it.each(forms)(
    "%s (json %s) says consented but unlisted when only the invocation allows the target",
    async (form, json) => {
      const { root } = listedWorktree();
      vi.stubEnv("XDG_CONFIG_HOME", xdgConsent(root, null));
      const xdg = xdgConsent(root, ["workers"]);
      const env = { XDG_CONFIG_HOME: xdg, CODEX_SESSION_ID: "s", PLUGIN_ROOT: "/opt/codex-squeal" };
      const { stdout, verdict } = await status(form, json, root, env);
      if (json) {
        const payload = JSON.parse(stdout) as { selection: { paths: unknown[] } };
        expect(payload.selection.paths).toEqual([
          expect.objectContaining({
            path: PY,
            container: expect.objectContaining({
              allowed: true,
              settingsPath: join(xdg, "squeal/containers.json"),
            }),
          }),
        ]);
      }
      expect(verdict).toContain(
        `Squeal does not run ${PY}: belongs to pytest project "workers" in container target "workers", whose test files are not listed yet (check \`${CODEX} status\` or \`${CODEX} checks\`)`,
      );
      expect(verdict).not.toContain("`squeal ");
    },
  );
});

describe("retry <path> on a container project's file", () => {
  it("names the project, and keeps the generic line for a file no container project selects", () => {
    const { root, id, store } = listedWorktree();
    const keys = store.testFileKeys.list(id);
    const env = consent(root, null);
    const answer = (rel: string) =>
      notKeyed(store, { root, worktreeId: id, rel, shown: rel, given: rel, env }, keys).text;
    expect(answer(PY)).toBe(
      `Not retried: ${PY} belongs to pytest project "workers" in container target "workers" (not allowed in ~/.config/squeal/containers.json); its files stay unknown until \`squeal setup --allow-container workers\` allows it and its image exists locally.`,
    );
    expect(answer(OTHER)).toBe(
      `Not retried: ${OTHER} is not a test file Squeal has keyed in this worktree.`,
    );
  });
});

describe("run <group> <path> on a container project's file", () => {
  const group = { name: "tests", at: "edit", after: [] } as unknown as ResolvedGroup;

  async function answer(root: AbsolutePath, unmatched: readonly string[], env: NodeJS.ProcessEnv) {
    const asked = {
      taken: {
        root,
        requested: { revision: 4 as RevisionNumber, queued: 0 },
        narrow: { selected: [], reached: 0, others: [], unmatched, current: 0, notRun: [] },
      },
    } as unknown as NarrowAsked;
    let stdout = "";
    const io: CliIo = {
      cwd: root,
      env,
      stdout: (text) => {
        stdout += text;
      },
      stderr: () => {},
    };
    const code = await narrowAnswer(asked, { group, waitMs: null, base: null }, io);
    return { code, stdout };
  }

  it("names the container project of a path apart from the paths that select nothing", async () => {
    const { root } = listedWorktree();
    const env = consent(root, null);
    const { code, stdout } = await answer(root, [OTHER, PY, "README.md"], env);
    expect(code).toBe(0);
    expect(stdout).toBe(
      [
        "Group tests at revision 4: these paths select no test file of it.",
        `${OTHER}, README.md select no test file of any group.`,
        `${PY} belongs to pytest project "workers" in container target "workers" (not allowed in ~/.config/squeal/containers.json); its files stay unknown until \`squeal setup --allow-container workers\` allows it and its image exists locally.`,
        "",
      ].join("\n"),
    );
  });

  it("keeps the line as before when no path is a container project's", async () => {
    const { root } = listedWorktree();
    const env = consent(root, null);
    expect(blockedPaths(root, [OTHER], env).size).toBe(0);
    const { stdout } = await answer(root, [OTHER], env);
    expect(stdout).toBe(
      `Group tests at revision 4: these paths select no test file of it.\n${OTHER} selects no test file of any group.\n`,
    );
  });
});
