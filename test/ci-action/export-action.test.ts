import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { REPO } from "./checkout.js";
import {
  type ActionRun,
  type Artifacts,
  actionCheckout,
  DOWNLOAD,
  metadata,
  runAction,
  UPLOAD,
} from "./composite.js";
import type { Map as YamlMap } from "./recipes-kit.js";

/*
 * Spec 018 D47 (row 018-114): `hearsay-tools/squeal/export@v0` downloads this
 * run attempt's full-run parts into a fresh directory, runs `squeal ci export`
 * on them through this commit's `ci/bin/squeal`, and uploads only an export
 * this invocation wrote, as `squeal-results-<attempt>`. Its real
 * `export/action.yml` runs here step by step (composite.ts): `run:` steps in
 * bash as GitHub runs them, the two artifact actions over the run's
 * artifacts, and a stub in place of the bundled CLI.
 */

const { action, steps } = metadata("export");

/** A job whose checkout holds `ci/` and `export/`, with `cli` (default the stub) as the bundled CLI. */
function job(cli?: string | null) {
  const at = actionCheckout("export", cli === undefined ? {} : { cli });
  return {
    run: (
      options: {
        attempt?: number;
        artifacts?: Artifacts;
        downloadFails?: boolean;
        env?: Record<string, string>;
      } = {},
    ): ActionRun =>
      runAction("export", {
        at,
        event: { attempt: String(options.attempt ?? 1) },
        artifacts: { ...options.artifacts },
        ...(options.downloadFails ? { download: "fail" as const } : {}),
        ...(options.env ? { env: options.env } : {}),
      }),
  };
}

const parts = (...names: [string, string][]): Artifacts =>
  Object.fromEntries(names.map(([name, file]) => [name, { [file]: name }]));
const outcome = (run: ActionRun, step: string) => run.steps[step]?.outcome;

describe("export@v0's metadata (D45, D47)", () => {
  it("pins both artifact actions by SHA, scopes names by the run attempt and keeps one day", () => {
    const uses = steps.flatMap((s) => (typeof s.uses === "string" ? [s.uses] : []));
    expect(uses).toEqual([DOWNLOAD, UPLOAD]);
    const download = steps.find((s) => s.uses === DOWNLOAD)?.with as YamlMap;
    expect(download).toMatchObject({
      pattern: `squeal-parts-\${{ github.run_attempt }}-*`,
      "merge-multiple": "true",
    });
    const upload = steps.find((s) => s.uses === UPLOAD)?.with as YamlMap;
    expect(upload).toMatchObject({
      name: `squeal-results-\${{ github.run_attempt }}`,
      "retention-days": "1",
    });
  });

  it("takes no inputs, asks for no permission and passes values to scripts only through env", () => {
    expect(action.inputs).toBeUndefined();
    expect(action.runs).toMatchObject({ using: "composite" });
    for (const s of steps) if (typeof s.run === "string") expect(s.run).not.toContain("${{");
    const helper = readFileSync(join(REPO, "export/export.sh"), "utf8");
    expect(helper).toContain('sh "$squeal_ci_root/ci/setup.sh"');
    expect(helper).toContain('"$squeal_ci_root/ci/bin/squeal" ci export');
  });
});

describe("export@v0 (D47)", () => {
  it("exports this attempt's merged full-run parts from a fresh directory and uploads squeal-results.json.gz", () => {
    const at = job();
    const result = at.run({
      attempt: 2,
      artifacts: parts(
        ["squeal-parts-2-1", "a.part"],
        ["squeal-parts-2-2", "b.part"],
        ["squeal-parts-1-1", "stale.part"],
        ["squeal-parts-12-1", "other-attempt.part"],
        ["squeal-selected-2-1", "selected.part"],
      ),
    });
    expect(result.code).toBe(0);
    const dir = result.steps.prepare?.outputs.dir ?? "";
    expect(dir.startsWith(`${result.temp}/squeal-export.`)).toBe(true);
    expect(result.calls).toEqual([
      ["ci", "export", "--parts", `${dir}/parts`, "--out", `${dir}/out/squeal-results.json.gz`],
    ]);
    expect(readdirSync(join(dir, "parts")).sort()).toEqual(["a.part", "b.part"]);
    expect(result.uploads).toEqual([
      expect.objectContaining({
        name: "squeal-results-2",
        files: { "squeal-results.json.gz": "a.part,b.part" },
      }),
    ]);
    // A second invocation gets a directory of its own.
    expect(
      at.run({ attempt: 2, artifacts: parts(["squeal-parts-2-1", "a.part"]) }).steps.prepare
        ?.outputs.dir,
    ).not.toBe(dir);
  });

  it("uploads nothing and runs no export when the attempt has no parts", () => {
    const result = job().run({ attempt: 3, artifacts: parts(["squeal-parts-2-1", "a.part"]) });
    expect(result.code).toBe(0);
    expect(result.calls).toEqual([]);
    expect(result.uploads).toEqual([]);
    expect(result.stderr).toContain(
      "::warning title=Squeal::This run attempt has no squeal-parts-3-*",
    );
  });

  it("uploads nothing and runs no export when the download fails", () => {
    const result = job().run({
      artifacts: parts(["squeal-parts-1-1", "a.part"]),
      downloadFails: true,
    });
    expect(result.code).toBe(0);
    expect(outcome(result, "download")).toBe("failure");
    expect(result.calls).toEqual([]);
    expect(result.uploads).toEqual([]);
    expect(result.stderr).toContain("did not succeed (failure)");
  });

  it("warns and uploads nothing on a refusal, also when the refusal left a file", () => {
    const at = job();
    const good = at.run({ artifacts: parts(["squeal-parts-1-1", "a.part"]) });
    expect(good.uploads).toHaveLength(1);
    const refused = at.run({
      artifacts: parts(["squeal-parts-1-1", "a.part"]),
      env: { STUB_REFUSE: "1" },
    });
    expect(refused.code).toBe(0);
    expect(refused.calls).toHaveLength(1);
    expect(refused.steps.export?.outputs).toEqual({});
    expect(outcome(refused, "export")).toBe("success");
    expect(outcome(refused, "Keep the export")).toBe("skipped");
    expect(refused.uploads).toEqual([]);
    expect(refused.stderr).toContain("shard 2/2 left no part; wrote nothing");
    expect(refused.stderr).toContain(
      "squeal ci export wrote no export of this run. Nothing is uploaded.",
    );
  });

  it("warns and uploads nothing when Squeal cannot run", () => {
    const result = job(null).run({ artifacts: parts(["squeal-parts-1-1", "a.part"]) });
    expect(result.code).toBe(0);
    expect(result.uploads).toEqual([]);
    expect(result.stderr).toContain("Squeal cannot run here");
  });
});
