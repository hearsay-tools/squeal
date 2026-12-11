import { chmodSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { loadPolicy, POLICY_FILE, readPolicy } from "../../src/core/daemon/policy.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function rootWith(contents: string | null): string {
  const dir = mkdtempSync(join(tmpdir(), "squeal-policy-"));
  dirs.push(dir);
  if (contents !== null) writeFileSync(join(dir, POLICY_FILE), contents);
  return dir;
}

function problems(contents: string): readonly string[] {
  return loadPolicy(rootWith(contents)).problems;
}

describe("loadPolicy (spec 001 D11)", () => {
  it("is the defaults with no problems when squeal.config.json is absent", () => {
    expect(loadPolicy(rootWith(null))).toEqual({ policy: DEFAULT_POLICY, problems: [] });
  });

  it("is the defaults for an empty object", () => {
    expect(loadPolicy(rootWith("{}"))).toEqual({ policy: DEFAULT_POLICY, problems: [] });
  });

  it("starts lookup-only with no baseline key (row 011-159)", () => {
    for (const contents of [null, "{}", '{"baseline": {}}']) {
      expect(readPolicy(rootWith(contents)).baseline.onStart).toBe("lookup-only");
    }
  });

  it("applies every given key over the defaults and keeps the rest", () => {
    const { policy, problems } = loadPolicy(
      rootWith(
        JSON.stringify({
          interrupt: { onRegression: false },
          stop: { waitMs: 1500 },
          testCommand: { denyWhenCurrent: true },
          baseline: { onStart: "lookup-then-run-missing" },
          inputs: ["fixtures/**/*.json"],
          observe: { runtimeInputs: false },
          env: { allowlist: ["TZ"] },
          runner: {
            tierSize: 2,
            backlogTierSize: 50,
            timeoutMs: null,
            hostIdleMinutes: 0,
            nice: 15,
          },
          delivery: { uncoveredEdits: false },
          daemon: { idleExitMinutes: 0.5, unusedExitMinutes: 10 },
          store: { retentionDays: 3, maxSizeMb: 200 },
        }),
      ),
    );
    expect(problems).toEqual([]);
    expect(policy).toEqual({
      interrupt: { onRegression: false },
      stop: {
        blockOnKnownFailures: false,
        requireFullSuite: false,
        waitMs: 1500,
        requireSlowSuite: false,
        slowWaitMs: 120_000,
        maxHolds: 1,
      },
      checks: [],
      testCommand: { denyWhenCurrent: true },
      baseline: { onStart: "lookup-then-run-missing" },
      inputs: ["fixtures/**/*.json"],
      runtimeFiles: [],
      observe: { runtimeInputs: false },
      env: { allowlist: ["TZ"] },
      runner: {
        tierSize: 2,
        backlogTierSize: 50,
        timeoutMs: null,
        hostIdleMinutes: 0,
        nice: 15,
      },
      nodeTest: [],
      pytest: [],
      jest: [],
      // Spec 027 D4 (row 027-04); its own tests are test/daemon/policy-containers.test.ts.
      containers: DEFAULT_POLICY.containers,
      vitest: { excludeProjects: [], exclude: [] },
      slow: {
        include: [],
        maxWorkers: 2,
        maxLoadPerCpu: 1,
        maxDeferMs: 600_000,
        maxParallel: 4,
        rank: "tokens",
        trigger: "continuous",
        quietMs: 3_000,
      },
      delivery: { uncoveredEdits: false },
      // Spec 026 D2.2: which exit bounds the file sets.
      daemon: {
        idleExitMinutes: 0.5,
        unusedExitMinutes: 10,
        set: { idleExitMinutes: true, unusedExitMinutes: true },
      },
      store: { retentionDays: 3, maxSizeMb: 200 },
      // Spec 015 D1; its keys' own tests are test/code/policy.test.ts.
      complexity: DEFAULT_POLICY.complexity,
      coverage: DEFAULT_POLICY.coverage,
      crap: DEFAULT_POLICY.crap,
      // Spec 017 D1; its keys' own tests are test/lint/policy.test.ts.
      lint: DEFAULT_POLICY.lint,
      // Spec 020 D14; its key's own tests are test/code/gate/policy.test.ts.
      gate: DEFAULT_POLICY.gate,
      // Spec 018 D41; its key's own tests are test/ci/proof-policy.test.ts.
      ci: DEFAULT_POLICY.ci,
      // Spec 018 D14; its key's own tests are test/shared/policy.test.ts.
      shared: DEFAULT_POLICY.shared,
      // Spec 018 D18; its key's own tests are test/node-pin/policy.test.ts.
      node: DEFAULT_POLICY.node,
      // Spec 021 D9, D19 (rows 021-13, 021-23); the keys' own tests are test/runner-host/remote/policy.test.ts.
      requires: DEFAULT_POLICY.requires,
      remote: DEFAULT_POLICY.remote,
    });
  });

  it("names an unknown key with its full path", () => {
    expect(problems('{"runner": {"tierSiz": 2}}')).toEqual(['unknown key "runner.tierSiz"']);
    expect(problems('{"intterupt": {}}')).toEqual(['unknown key "intterupt"']);
  });

  it("names runner.maxConcurrentRuns as unknown, a key no code honoured (quality X1)", () => {
    expect(problems('{"runner": {"maxConcurrentRuns": 1}}')).toEqual([
      'unknown key "runner.maxConcurrentRuns"',
    ]);
  });

  it("names a value of the wrong type with what was expected and what was found", () => {
    expect(problems('{"runner": {"tierSize": "4"}}')).toEqual([
      '"runner.tierSize" must be a positive integer, got "4"',
    ]);
    expect(problems('{"testCommand": {"denyWhenCurrent": "yes"}}')).toEqual([
      '"testCommand.denyWhenCurrent" must be true or false, got "yes"',
    ]);
    expect(problems('{"interrupt": {"onRegression": 1}}')).toEqual([
      '"interrupt.onRegression" must be true or false, got 1',
    ]);
    expect(problems('{"baseline": {"onStart": "run"}}')).toEqual([
      '"baseline.onStart" must be one of "lookup-then-run-missing", "lookup-only", got "run"',
    ]);
    expect(problems('{"inputs": "fixtures/**"}')).toEqual([
      '"inputs" must be an array of strings, or an object from test-file glob to an array of strings, got "fixtures/**"',
    ]);
    expect(problems('{"stop": {"waitMs": -1}}')).toEqual([
      '"stop.waitMs" must be a number >= 0, got -1',
    ]);
    expect(problems('{"delivery": {"uncoveredEdits": "no"}}')).toEqual([
      '"delivery.uncoveredEdits" must be true or false, got "no"',
    ]);
    expect(problems('{"daemon": {"idleExitMinutes": 0}}')).toEqual([
      '"daemon.idleExitMinutes" must be a number > 0, got 0',
    ]);
    expect(problems('{"runner": 4}')).toEqual(['"runner" must be an object, got 4']);
  });

  /* Spec 004 D7 as amended 2026-10-18 (row 004-80): `slow.trigger` and `slow.quietMs`. */
  it("reads slow.trigger and slow.quietMs, and reports a wrong value of either", () => {
    const { policy, problems: none } = loadPolicy(
      rootWith('{"slow": {"trigger": "idle", "quietMs": 0}}'),
    );
    expect(none).toEqual([]);
    expect(policy.slow).toMatchObject({ trigger: "idle", quietMs: 0 });
    expect(problems('{"slow": {"trigger": "pause"}}')).toEqual([
      '"slow.trigger" must be one of "continuous", "idle", got "pause"',
    ]);
    expect(problems('{"slow": {"quietMs": -1}}')).toEqual([
      '"slow.quietMs" must be a number >= 0, got -1',
    ]);
  });

  it("accepts inputs as a map from test-file glob to input globs (D11 as amended)", () => {
    const inputs = {
      "test/harness/plugin.test.ts": ["plugins/claude-code/dist/**"],
      "**/*.e2e.ts": [],
    };
    expect(loadPolicy(rootWith(JSON.stringify({ inputs })))).toEqual({
      policy: { ...DEFAULT_POLICY, inputs },
      problems: [],
    });
    expect(DEFAULT_POLICY.inputs).toEqual([]);
  });

  it("names a map of inputs whose values are not arrays of strings", () => {
    const expected =
      "must be an array of strings, or an object from test-file glob to an array of strings";
    expect(problems('{"inputs": {"test/a.test.ts": "fixtures/**"}}')).toEqual([
      `"inputs" ${expected}, got {"test/a.test.ts":"fixtures/**"}`,
    ]);
    expect(problems('{"inputs": {"test/a.test.ts": [1]}}')).toEqual([
      `"inputs" ${expected}, got {"test/a.test.ts":[1]}`,
    ]);
  });

  it("names an input glob Squeal cannot use, in either shape", () => {
    expect(problems('{"inputs": ["!"]}')).toEqual([
      '"inputs" has a glob Squeal cannot use: squeal: negated input glob names no path: !',
    ]);
    expect(problems('{"inputs": {"test/*.test.ts": ["a/**", "!/abs/*"]}}')).toEqual([
      '"inputs" has a glob Squeal cannot use: squeal: input glob must be relative: /abs/*',
    ]);
    expect(problems('{"inputs": {"/abs/*.test.ts": ["fixtures/**"]}}')).toEqual([
      '"inputs" has a glob Squeal cannot use: squeal: input glob must be relative: /abs/*.test.ts',
    ]);
    expect(problems('{"inputs": {"test/*.test.ts": ["fixtures/[a"]}}')).toEqual([
      '"inputs" has a glob Squeal cannot use: squeal: unclosed [ in input glob: fixtures/[a',
    ]);
    expect(loadPolicy(rootWith('{"inputs": ["!"]}')).policy.inputs).toEqual([]);
  });

  // Spec 018 D35: ordered `!` globs in input glob lists, nowhere else.
  it("accepts ordered ! globs in input glob lists of either shape", () => {
    for (const inputs of [
      ["e2e/**/*.ts", "!e2e/*.e2e.ts", "e2e/keep.e2e.ts"],
      ["!fixtures/**"],
      { "e2e/*.e2e.ts": ["e2e/**/*.ts", "!e2e/*.e2e.ts"] },
    ]) {
      expect(loadPolicy(rootWith(JSON.stringify({ inputs })))).toEqual({
        policy: { ...DEFAULT_POLICY, inputs },
        problems: [],
      });
    }
  });

  it("refuses ! in an inputs map key and in glob fields outside inputs", () => {
    const refused = "has a glob Squeal cannot use: squeal: negated input glob is not supported";
    expect(problems('{"inputs": {"!e2e/*.e2e.ts": ["e2e/**"]}}')).toEqual([
      `"inputs" ${refused}: !e2e/*.e2e.ts`,
    ]);
    expect(problems('{"vitest": {"exclude": ["!e2e/**"]}}')).toEqual([
      `"vitest.exclude" ${refused}: !e2e/**`,
    ]);
    expect(problems('{"slow": {"include": ["!e2e/**"]}}').join("\n")).toContain(
      `${refused}: !e2e/**`,
    );
    expect(
      problems('{"nodeTest": [{"name": "unit", "include": ["!test/**"]}]}').join("\n"),
    ).toContain(`${refused}: !test/**`);
    expect(
      problems('{"pytest": [{"name": "app", "include": ["!tests/*.py"]}]}').join("\n"),
    ).toContain(`${refused}: !tests/*.py`);
  });

  it("applies the defaults for the bad keys only and keeps every good one (review S3)", () => {
    const loaded = loadPolicy(
      rootWith(
        JSON.stringify({
          stop: { waitMs: "500", blockOnKnownFailures: true },
          runner: { tierSzie: 2, timeoutMs: 1000 },
          interrupt: { onRegression: false },
        }),
      ),
    );
    expect(loaded.problems).toEqual([
      '"stop.waitMs" must be a number >= 0, got "500"',
      'unknown key "runner.tierSzie"',
    ]);
    expect(loaded.policy).toEqual({
      ...DEFAULT_POLICY,
      stop: { ...DEFAULT_POLICY.stop, blockOnKnownFailures: true },
      runner: { ...DEFAULT_POLICY.runner, timeoutMs: 1000 },
      interrupt: { onRegression: false },
    });
  });

  it("reports every problem at once", () => {
    expect(problems('{"runner": {"tierSize": 0, "x": 1}, "y": true}')).toEqual([
      '"runner.tierSize" must be a positive integer, got 0',
      'unknown key "runner.x"',
      'unknown key "y"',
    ]);
  });

  it.skipIf(process.getuid?.() === 0)(
    "never throws: bad JSON, a top level that is not an object, an unreadable file",
    () => {
      // Row 011-78: marked unparsed, so a reload keeps the projects (011 C10).
      expect(loadPolicy(rootWith("{ nope"))).toEqual({
        policy: DEFAULT_POLICY,
        problems: [expect.stringMatching(/^not valid JSON/)],
        unparsed: true,
      });
      expect(loadPolicy(rootWith("[]"))).toEqual({
        policy: DEFAULT_POLICY,
        problems: ["must be a JSON object, got an array"],
        unparsed: true,
      });
      // A file that parses applies as written, its bad keys as problems.
      expect(loadPolicy(rootWith('{"nodeTest": 1}'))).not.toHaveProperty("unparsed");
    },
  );

  // Root reads a file of mode 000.
  it.skipIf(process.getuid?.() === 0)("never throws on a file it cannot read", () => {
    const dir = rootWith("{}");
    chmodSync(join(dir, POLICY_FILE), 0o000);
    expect(loadPolicy(dir)).toEqual({
      policy: DEFAULT_POLICY,
      problems: [expect.stringMatching(/^could not be read: .*EACCES/)],
      unparsed: true,
    });
  });

  it("is what the hooks read: one loader for daemon and hooks (review S3)", () => {
    const root = rootWith('{"stop": {"waitMs": "500", "blockOnKnownFailures": true}, "x": 1}');
    expect(readPolicy(root)).toEqual(loadPolicy(root).policy);
    expect(readPolicy(root).stop).toEqual({
      ...DEFAULT_POLICY.stop,
      blockOnKnownFailures: true,
    });
  });
});

describe("loadPolicy pytest slots (spec 027 D2.3)", () => {
  const pytest = (slots: unknown) =>
    JSON.stringify({ pytest: [{ name: "app", include: ["tests/*.py"], slots }] });

  it("accepts slots.toxParallelEnv and slots.max as given, and no slots at all", () => {
    const { policy, problems } = loadPolicy(rootWith(pytest({ toxParallelEnv: true, max: 15 })));
    expect(problems).toEqual([]);
    expect(policy.pytest[0]?.slots).toEqual({ toxParallelEnv: true, max: 15 });
    expect(loadPolicy(rootWith(pytest({}))).policy.pytest[0]?.slots).toEqual({});
    const absent = '{"pytest": [{"name": "app", "include": ["tests/*.py"]}]}';
    expect(loadPolicy(rootWith(absent)).policy.pytest[0]).not.toHaveProperty("slots");
  });

  it.each([true, { max: 0 }, { max: 1.5 }, { toxParallelEnv: "yes" }, { enabled: false }])(
    "skips a project whose slots is %j",
    (slots) => {
      const { policy, problems } = loadPolicy(rootWith(pytest(slots)));
      expect(policy.pytest).toEqual([]);
      expect(problems).toEqual([
        `"pytest[0].slots" must be { toxParallelEnv?: true or false, max?: a positive integer }, got ${JSON.stringify(slots)}; project "app" is skipped`,
      ]);
    },
  );
});

describe("loadPolicy jest (spec 028 D1)", () => {
  const entry = (name: string) => ({ name, config: `${name}/jest.config.js` });

  it("loads a jest entry with its defaults", () => {
    const { policy, problems } = loadPolicy(rootWith(JSON.stringify({ jest: [entry("web")] })));
    expect(problems).toEqual([]);
    expect(policy.jest).toEqual([{ ...entry("web"), include: [], exclude: [], args: [], env: {} }]);
  });

  it("skips a jest entry whose name another project of any runner holds", () => {
    const { policy, problems } = loadPolicy(
      rootWith(
        JSON.stringify({
          nodeTest: [{ name: "tool", include: ["test/*.mjs"] }],
          pytest: [{ name: "api", include: ["tests/*.py"] }],
          jest: [entry("tool"), entry("api"), entry("web"), entry("web")],
        }),
      ),
    );
    expect(policy.jest.map((p) => p.name)).toEqual(["web"]);
    expect(policy.nodeTest.map((p) => p.name)).toEqual(["tool"]);
    expect(policy.pytest.map((p) => p.name)).toEqual(["api"]);
    expect(problems).toEqual([
      // The list's own rule (`projectEntries`) comes first.
      '"jest[3].name" repeats "web" of an earlier project; it is skipped',
      ...["tool", "api"].map(
        (name) =>
          `"jest" project "${name}" has the name of another project, and names are unique across runners; it is skipped`,
      ),
    ]);
  });

  it("skips a jest entry naming a container no target declares (spec 027 D4)", () => {
    const { policy, problems } = loadPolicy(
      rootWith(
        JSON.stringify({
          containers: { web: { image: "sb/web" } },
          jest: [
            { ...entry("in"), container: "web" },
            { ...entry("out"), container: "missing" },
          ],
        }),
      ),
    );
    expect(policy.jest.map((p) => [p.name, p.container])).toEqual([["in", "web"]]);
    expect(problems).toEqual([
      `"jest" project "out" names container "missing", which "containers" does not declare; it is skipped`,
    ]);
  });
});

describe("loadPolicy watcher.legacy (spec 025 Wave 9)", () => {
  it("defaults to absent/false and is not written into DEFAULT_POLICY for squeal init", () => {
    expect(Object.hasOwn(DEFAULT_POLICY, "watcher")).toBe(false);
    expect(loadPolicy(rootWith(null)).policy.watcher?.legacy).toBeUndefined();
    expect(loadPolicy(rootWith("{}")).policy.watcher?.legacy).toBeUndefined();
    expect(loadPolicy(rootWith('{"watcher": {}}'))).toEqual({
      policy: { ...DEFAULT_POLICY, watcher: {} },
      problems: [],
    });
  });

  it("reads boolean watcher.legacy with no problems", () => {
    expect(loadPolicy(rootWith('{"watcher": {"legacy": true}}'))).toEqual({
      policy: { ...DEFAULT_POLICY, watcher: { legacy: true } },
      problems: [],
    });
    expect(loadPolicy(rootWith('{"watcher": {"legacy": false}}'))).toEqual({
      policy: { ...DEFAULT_POLICY, watcher: { legacy: false } },
      problems: [],
    });
  });

  it("reports a non-boolean watcher.legacy, a non-object watcher, or an unknown watcher key", () => {
    const bad = loadPolicy(rootWith('{"watcher": {"legacy": "yes"}}'));
    expect(bad.problems).toEqual(['"watcher.legacy" must be true or false, got "yes"']);
    expect(bad.policy.watcher?.legacy).toBeUndefined();

    expect(problems('{"watcher": true}')).toEqual(['"watcher" must be an object, got true']);
    expect(problems('{"watcher": {"unknown": true}}')).toEqual(['unknown key "watcher.unknown"']);
  });
});
