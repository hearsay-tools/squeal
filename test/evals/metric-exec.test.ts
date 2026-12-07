import { describe, expect, it } from "vitest";

interface BaselineMetric {
  readonly classifyTest: (cmd: string) => {
    readonly runner: string;
    readonly scope: string;
    readonly files: readonly string[];
    readonly segment: string;
  } | null;
  readonly classifySqueal: (cmd: string) => { readonly verb: string } | null;
}

const { classifySqueal, classifyTest } = (await import(
  new URL(
    "../../docs/specifications/005-agent-adoption/research/probes/adoption-baseline/metric.mjs",
    import.meta.url,
  ).href
)) as BaselineMetric;

/*
 * Spec 030 D7.2 (review 0.1.778 B2): the baseline adoption metric unwraps
 * executable `squeal exec` / `squeal hold` invocations while preserving
 * comment and inert-command guards (`echo`, `printf`, `cat`, etc.).
 */

describe("adoption-baseline metric: squeal exec and hold unwrap (review 0.1.778 B2)", () => {
  it("does not invent manual runs from inert prefixes or comments", () => {
    expect(classifyTest("echo squeal exec -- vitest run")).toBeNull();
    expect(classifyTest("printf squeal hold -- npm test")).toBeNull();
    expect(classifyTest("cat squeal exec -- node --test foo.test.mjs")).toBeNull();
    expect(classifyTest("# squeal exec -- vitest run")).toBeNull();
    expect(classifyTest('echo "squeal exec -- vitest run"')).toBeNull();
    expect(classifyTest("squeal exec -- echo vitest run")).toBeNull();
    expect(classifyTest('"echo squeal" exec -- vitest run')).toBeNull();
    expect(classifyTest("'echo squeal' hold -- npm test")).toBeNull();
    expect(classifyTest("squeal status --wait 60000")).toBeNull();
  });

  it("unwraps real exec and hold invocations across separator, positional, --max and launcher forms", () => {
    expect(classifyTest("squeal exec -- vitest run a.test.ts")).toMatchObject({
      runner: "vitest",
      scope: "files",
      files: ["a.test.ts"],
    });
    expect(classifyTest("squeal exec --max 5m -- vitest run")).toMatchObject({
      runner: "vitest",
      scope: "full",
    });
    expect(classifyTest("squeal exec --max=5m vitest run")).toMatchObject({
      runner: "vitest",
      scope: "full",
    });
    expect(classifyTest("squeal hold -- npm test")).toMatchObject({
      runner: "npm-script",
      scope: "full",
    });
    expect(classifyTest("/opt/squeal/bin/squeal exec -- vitest run a.test.ts")).toMatchObject({
      runner: "vitest",
      scope: "files",
      files: ["a.test.ts"],
    });
    expect(
      classifyTest(
        'node --disable-warning=ExperimentalWarning "/pin/squeal.mjs" exec -- node --test foo.test.mjs',
      ),
    ).toMatchObject({
      runner: "node:test",
      scope: "files",
      files: ["foo.test.mjs"],
    });
    expect(classifyTest('"/my dir/bin/squeal" exec -- vitest run a.test.ts')).toMatchObject({
      runner: "vitest",
      scope: "files",
      files: ["a.test.ts"],
    });
    expect(classifyTest('CI=1 squeal hold -- vitest run -t "flake"')).toMatchObject({
      runner: "vitest",
      scope: "pattern",
    });
  });

  it("recognizes exec and hold in classifySqueal", () => {
    expect(classifySqueal("squeal exec -- vitest run")).toEqual({ verb: "exec" });
    expect(classifySqueal("squeal hold -- npm test")).toEqual({ verb: "hold" });
  });
});
